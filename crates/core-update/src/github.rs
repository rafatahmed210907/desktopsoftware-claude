// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! GitHub Releases API source and staged, verified download.
//!
//! The REST API allows 60 unauthenticated requests an hour per IP address,
//! which a shared or busy connection can use up. When it answers 403 or 429,
//! the source falls back to github.com's ordinary pages: `releases/latest`
//! redirects to the newest tag and `releases/expanded_assets/<tag>` lists its
//! files. Downloads already use github.com URLs, and every file is still
//! checked against the signed SHA256SUMS, so the fallback trusts nothing new.

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{
    MAX_ASSET_BYTES, Release, ReleaseSource, UpdateError, UpdateInfo, VerifyingKey, check_size,
    verify_release,
};

/// Repository slug for release lookups.
pub const REPO: &str = "rafatahmed210907/desktopsoftware-claude";

const API_URL: &str =
    "https://api.github.com/repos/rafatahmed210907/desktopsoftware-claude/releases?per_page=10";

/// The repository's web address (not rate limited like the API).
const WEB_URL: &str = "https://github.com/rafatahmed210907/desktopsoftware-claude";

/// HTTP release source. No network access happens until `latest()` is called.
pub struct GithubSource {
    client: reqwest::blocking::Client,
}

impl GithubSource {
    pub fn new() -> Result<Self, UpdateError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .user_agent(concat!(
                "windows-all-in-one-utility/",
                env!("CARGO_PKG_VERSION")
            ))
            .build()
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        Ok(Self { client })
    }

    fn fetch(&self, url: &str) -> Result<Vec<u8>, UpdateError> {
        let response = self
            .client
            .get(url)
            .send()
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        if !response.status().is_success() {
            return Err(UpdateError::Source(format!(
                "download failed: {}",
                response.status()
            )));
        }
        response
            .bytes()
            .map(|bytes| bytes.to_vec())
            .map_err(|e| UpdateError::Source(e.to_string()))
    }

    /// Downloads the release's portable archive with its signed checksums
    /// and verifies both layers. Fails closed when the release has no
    /// checksum/signature assets or no signing key is configured.
    pub fn stage(
        &self,
        info: &UpdateInfo,
        key_hex: Option<&str>,
        dir: &Path,
    ) -> Result<PathBuf, UpdateError> {
        self.stage_asset(info, &info.asset_name, &info.asset_url, key_hex, dir)
    }

    /// Same as [`GithubSource::stage`] for any named asset of the release
    /// (e.g. the setup wizard); it must be listed in the signed checksums.
    pub fn stage_asset(
        &self,
        info: &UpdateInfo,
        name: &str,
        url: &str,
        key_hex: Option<&str>,
        dir: &Path,
    ) -> Result<PathBuf, UpdateError> {
        self.stage_asset_with_progress(info, name, url, key_hex, dir, &mut |_, _| {})
    }

    /// Same as [`GithubSource::stage_asset`], reporting `(downloaded, total)`
    /// bytes while the asset downloads (`total` is 0 when unknown).
    pub fn stage_asset_with_progress(
        &self,
        info: &UpdateInfo,
        name: &str,
        url: &str,
        key_hex: Option<&str>,
        dir: &Path,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PathBuf, UpdateError> {
        let checksums_url = info
            .checksums_url
            .as_deref()
            .ok_or_else(|| UpdateError::Checksum("the release has no SHA256SUMS asset".into()))?;
        let signature_url = info.signature_url.as_deref().ok_or_else(|| {
            UpdateError::Signature("the release has no SHA256SUMS.sig asset".into())
        })?;
        let checksums = self.fetch(checksums_url)?;
        let signature = String::from_utf8(self.fetch(signature_url)?)
            .map_err(|e| UpdateError::Signature(e.to_string()))?;
        download_verified_with_progress(
            &self.client,
            url,
            name,
            &checksums,
            signature.trim(),
            key_hex,
            dir,
            progress,
        )
    }
}

/// The app's own file; the archive holds the updater and the widgets as well.
const APP_EXE: &str = "windows-all-in-one-utility.exe";

/// Extracts the application executable from a portable update archive.
pub fn extract_executable(archive: &Path, destination: &Path) -> Result<(), UpdateError> {
    let file = std::fs::File::open(archive).map_err(|e| UpdateError::Source(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| UpdateError::Source(e.to_string()))?;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        let name = name.replace('\\', "/").to_ascii_lowercase();
        if name.rsplit('/').next() == Some(APP_EXE) {
            // Under its own name only once it is complete.
            let part = destination.with_extension("part");
            let mut unpack = || -> std::io::Result<()> {
                let mut out = std::fs::File::create(&part)?;
                std::io::copy(&mut entry, &mut out)?;
                out.sync_all()?;
                drop(out);
                std::fs::rename(&part, destination)
            };
            return unpack().map_err(|e| {
                let _ = std::fs::remove_file(&part);
                UpdateError::Source(e.to_string())
            });
        }
    }
    Err(UpdateError::Source(
        "the update archive doesn't contain the app".into(),
    ))
}

impl GithubSource {
    /// The newest stable release, read from github.com's web pages.
    fn latest_from_web(&self) -> Result<Vec<Release>, UpdateError> {
        let response = self
            .client
            .get(format!("{WEB_URL}/releases/latest"))
            .send()
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        if !response.status().is_success() {
            return Err(UpdateError::Source(format!(
                "github.com returned {}",
                response.status()
            )));
        }
        // The redirect lands on .../releases/tag/v1.2.3.
        let tag = tag_from_release_url(response.url().as_str())
            .ok_or_else(|| UpdateError::Source("github.com didn't name a latest release".into()))?;
        let html = self
            .client
            .get(format!("{WEB_URL}/releases/expanded_assets/{tag}"))
            .send()
            .and_then(reqwest::blocking::Response::text)
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        let names = asset_names(&html, &tag);
        if names.is_empty() {
            return Err(UpdateError::Source(format!("release {tag} lists no files")));
        }
        let assets = names
            .into_iter()
            .map(|name| {
                let url = format!("{WEB_URL}/releases/download/{tag}/{name}");
                // Sizes only matter for what the user downloads.
                let size = if [".zip", ".exe", ".update"]
                    .iter()
                    .any(|end| name.ends_with(end))
                {
                    self.remote_size(&url).unwrap_or(0)
                } else {
                    0
                };
                crate::ReleaseAsset {
                    name,
                    size,
                    browser_download_url: url,
                }
            })
            .collect();
        Ok(vec![Release {
            tag_name: tag.clone(),
            name: tag,
            body: "Release notes are on the GitHub release page.".to_owned(),
            published_at: String::new(),
            // releases/latest never points at a prerelease or a draft.
            prerelease: false,
            draft: false,
            assets,
        }])
    }

    /// Content-Length of a download, following GitHub's CDN redirect.
    fn remote_size(&self, url: &str) -> Option<u64> {
        let response = self.client.head(url).send().ok()?;
        response
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)?
            .to_str()
            .ok()?
            .parse()
            .ok()
    }
}

impl ReleaseSource for GithubSource {
    fn latest(&self) -> Result<Vec<Release>, UpdateError> {
        let response = self
            .client
            .get(API_URL)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        let status = response.status();
        if status.is_success() {
            return response
                .json::<Vec<Release>>()
                .map_err(|e| UpdateError::Source(e.to_string()));
        }
        let api_error = if status.as_u16() == 403 || status.as_u16() == 429 {
            rate_limit_message(response.headers())
        } else {
            format!("GitHub returned {status}")
        };
        // Any API failure: try the web pages before giving up.
        self.latest_from_web().map_err(|web| {
            UpdateError::Source(format!("{api_error} (the fallback failed too: {web})"))
        })
    }
}

/// "Try again after 21:40" style advice from GitHub's rate-limit headers.
fn rate_limit_message(headers: &reqwest::header::HeaderMap) -> String {
    let reset = headers
        .get("x-ratelimit-reset")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    match reset {
        Some(reset) if reset > now => format!(
            "GitHub's limit of 60 update checks an hour for your network was reached; it resets in {} min",
            (reset - now).div_ceil(60)
        ),
        _ => "GitHub's limit of 60 update checks an hour for your network was reached".to_owned(),
    }
}

/// The tag in `https://github.com/o/r/releases/tag/v1.2.3`.
fn tag_from_release_url(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("/releases/tag/")?;
    let tag = rest.split(['?', '#', '/']).next()?;
    let valid = !tag.is_empty()
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'));
    valid.then(|| tag.to_owned())
}

/// File names linked as `.../releases/download/<tag>/<name>` in the page.
fn asset_names(html: &str, tag: &str) -> Vec<String> {
    let marker = format!("/releases/download/{tag}/");
    let mut names = Vec::new();
    for (index, _) in html.match_indices(&marker) {
        let rest = &html[index + marker.len()..];
        let name: String = rest
            .chars()
            .take_while(|c| !matches!(c, '"' | '\'' | '<' | '>' | '?' | '#' | ' '))
            .collect();
        let safe = !name.is_empty() && !name.contains('/') && !name.contains("..");
        if safe && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// Downloads and verifies a release asset into `dir`. The file is written to a
/// `.part` path and only renamed after both signature and hash checks pass.
///
/// `checksums` and `signature` are downloaded from the same release as the
/// asset; `key_hex` is the project's embedded Ed25519 public key. If it is not
/// configured, verification fails closed — no unsigned update is ever installed.
pub fn download_verified(
    client: &reqwest::blocking::Client,
    url: &str,
    asset_name: &str,
    checksums: &[u8],
    signature_base64: &str,
    key_hex: Option<&str>,
    dir: &Path,
) -> Result<PathBuf, UpdateError> {
    download_verified_with_progress(
        client,
        url,
        asset_name,
        checksums,
        signature_base64,
        key_hex,
        dir,
        &mut |_, _| {},
    )
}

/// [`download_verified`] with a `(downloaded, total)` progress callback.
#[allow(clippy::too_many_arguments)]
pub fn download_verified_with_progress(
    client: &reqwest::blocking::Client,
    url: &str,
    asset_name: &str,
    checksums: &[u8],
    signature_base64: &str,
    key_hex: Option<&str>,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf, UpdateError> {
    let key_hex = key_hex.ok_or_else(|| {
        UpdateError::Signature("no update signing key configured; updates disabled".into())
    })?;
    let key = VerifyingKey::from_hex(key_hex)?;

    let response = client
        .get(url)
        .send()
        .map_err(|e| UpdateError::Source(e.to_string()))?;
    let size = response.content_length().unwrap_or(0);
    check_size(size)?;

    let mut bytes = Vec::with_capacity(size as usize);
    // The cap is enforced on what is read, even if Content-Length lies.
    let mut reader = response.take(MAX_ASSET_BYTES + 1);
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut chunk)
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
        progress(bytes.len() as u64, size);
    }
    check_size(bytes.len() as u64)?;

    verify_release(&bytes, asset_name, checksums, signature_base64, &key)?;

    std::fs::create_dir_all(dir).map_err(|e| UpdateError::Source(e.to_string()))?;
    let final_path = dir.join(asset_name);
    let partial = dir.join(format!("{asset_name}.part"));
    std::fs::write(&partial, &bytes).map_err(|e| UpdateError::Source(e.to_string()))?;
    std::fs::rename(&partial, &final_path).map_err(|e| UpdateError::Source(e.to_string()))?;
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_web_fallback_pages() {
        assert_eq!(
            tag_from_release_url("https://github.com/o/r/releases/tag/v1.2.3"),
            Some("v1.2.3".to_owned())
        );
        assert_eq!(
            tag_from_release_url("https://github.com/o/r/releases"),
            None
        );
        assert_eq!(
            tag_from_release_url("https://github.com/o/r/releases/tag/v1\"x"),
            None
        );
        let html = r#"<a href="/o/r/releases/download/v1.2.3/SHA256SUMS" rel="nofollow">
            <a href="/o/r/releases/download/v1.2.3/app-1.2.3-portable.zip">
            <a href="/o/r/releases/download/v1.2.3/app-1.2.3-portable.zip">
            <a href="/o/r/releases/download/v1.2.3/../evil">"#;
        assert_eq!(
            asset_names(html, "v1.2.3"),
            vec!["SHA256SUMS".to_owned(), "app-1.2.3-portable.zip".to_owned()]
        );
    }

    #[test]
    fn unpacks_the_app_and_not_a_program_beside_it() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("update-unpack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive = |name: &str, files: &[&str]| {
            let path = dir.join(name);
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for file in files {
                zip.start_file(*file, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(file.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            path
        };
        let to = dir.join("new.exe");
        let full = archive(
            "full.zip",
            &[
                "utility-updater.exe",
                "utility-widgets.exe",
                "app/Windows-All-in-One-Utility.exe",
            ],
        );
        extract_executable(&full, &to).unwrap();
        assert_eq!(
            std::fs::read(&to).unwrap(),
            b"app/Windows-All-in-One-Utility.exe"
        );
        std::fs::remove_file(&to).unwrap();
        let without = archive("without.zip", &["utility-updater.exe"]);
        assert!(extract_executable(&without, &to).is_err());
        assert!(!to.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_key_fails_closed_before_any_download() {
        let result = download_verified(
            &reqwest::blocking::Client::new(),
            "https://example.invalid/never-called",
            "asset.zip",
            b"sums",
            "sig",
            None,
            Path::new("target"),
        );
        assert!(matches!(result, Err(UpdateError::Signature(_))));
    }
}
