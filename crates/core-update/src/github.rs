// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! GitHub Releases API source and staged, verified download.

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

/// Extracts the application executable from a portable update archive.
pub fn extract_executable(archive: &Path, destination: &Path) -> Result<(), UpdateError> {
    let file = std::fs::File::open(archive).map_err(|e| UpdateError::Source(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| UpdateError::Source(e.to_string()))?;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        if entry.name().to_ascii_lowercase().ends_with(".exe") {
            let mut out = std::fs::File::create(destination)
                .map_err(|e| UpdateError::Source(e.to_string()))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| UpdateError::Source(e.to_string()))?;
            return Ok(());
        }
    }
    Err(UpdateError::Source(
        "the update archive contains no executable".into(),
    ))
}

impl ReleaseSource for GithubSource {
    fn latest(&self) -> Result<Vec<Release>, UpdateError> {
        let response = self
            .client
            .get(API_URL)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|e| UpdateError::Source(e.to_string()))?;
        if !response.status().is_success() {
            return Err(UpdateError::Source(format!(
                "GitHub returned {}",
                response.status()
            )));
        }
        response
            .json::<Vec<Release>>()
            .map_err(|e| UpdateError::Source(e.to_string()))
    }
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
