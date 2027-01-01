// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Update checking with signed, fail-closed verification.
//!
//! Network I/O lives in an injected `ReleaseSource`; the safety-critical part —
//! verifying that `SHA256SUMS` is signed by the project key and that the asset
//! hash matches — is pure and unit-tested, including tampered-input cases.

pub use core_model::UpdateChannel;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub mod github;
pub mod small;

/// The project's Ed25519 update **public** key (hex). Public keys can only
/// check signatures, so it is safe to publish. CI builds may override it
/// with the `UPDATE_PUBLIC_KEY_HEX` secret; local builds use this one, so
/// every build can verify releases.
pub const PROJECT_PUBLIC_KEY_HEX: &str =
    "96f1e0fe2494c71461d611407d00f38f1a3b62292e67f5040b3cabe3b74255ae";

/// The key builds use to verify updates.
pub fn signing_key_hex() -> &'static str {
    option_env!("UPDATE_PUBLIC_KEY_HEX")
        .filter(|key| !key.trim().is_empty())
        .unwrap_or(PROJECT_PUBLIC_KEY_HEX)
}

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("release source failed: {0}")]
    Source(String),
    #[error("invalid version: {0}")]
    Version(#[from] semver::Error),
    #[error("checksum format: {0}")]
    Checksum(String),
    #[error("signature verification failed: {0}")]
    Signature(String),
    #[error("download exceeds size cap of {0} bytes")]
    TooLarge(u64),
    #[error("asset hash mismatch: expected {expected}, got {actual}")]
    HashMismatch { expected: String, actual: String },
}

/// A release candidate offered to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub channel: UpdateChannel,
    pub notes: String,
    pub published_at: String,
    pub asset_name: String,
    pub asset_size: u64,
    pub asset_url: String,
    /// URL of the release's `SHA256SUMS` asset, when published.
    pub checksums_url: Option<String>,
    /// URL of the release's `SHA256SUMS.sig` asset, when published.
    pub signature_url: Option<String>,
    /// The release's setup wizard, used to update installed copies so
    /// Windows' Apps list stays correct. Covered by the same checksums.
    #[serde(default)]
    pub installer: Option<UpdateAsset>,
    /// Only what has changed since the version that is installed, when the
    /// release has that. Covered by the same checksums. See [`small`].
    #[serde(default)]
    pub small: Option<UpdateAsset>,
}

/// One downloadable release file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAsset {
    pub name: String,
    pub size: u64,
    pub url: String,
}

/// Progress phase reported while an update is downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdatePhase {
    Checking,
    Downloading,
    Verifying,
    Ready,
    Idle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub phase: UpdatePhase,
    pub detail: String,
    pub available: Option<UpdateInfo>,
}

impl Default for UpdateStatus {
    fn default() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            detail: String::new(),
            available: None,
        }
    }
}

/// Abstraction over the GitHub Releases API so tests never need the network.
pub trait ReleaseSource {
    fn latest(&self) -> Result<Vec<Release>, UpdateError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub published_at: String,
    pub prerelease: bool,
    pub draft: bool,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
}

/// How the files of a release for this kind of processor end: the setup and the
/// zip. The other kinds have no "portable" and no "-setup.exe" at the end,
/// because versions up to 1.6.1 take the first file that has them.
const ENDINGS: (&str, &str) = endings(std::env::consts::ARCH);

const fn endings(arch: &str) -> (&'static str, &'static str) {
    match arch.as_bytes() {
        b"x86" => ("-setup-x86.exe", "-x86.zip"),
        b"aarch64" => ("-setup-arm64.exe", "-arm64.zip"),
        _ => ("-setup.exe", "-portable.zip"),
    }
}

/// Picks the newest release allowed by the channel and current version.
pub fn check(
    source: &dyn ReleaseSource,
    current: &str,
    channel: UpdateChannel,
) -> Result<Option<UpdateInfo>, UpdateError> {
    let small = small::ending(current);
    let current = semver::Version::parse(current)?;
    let mut best: Option<(semver::Version, UpdateInfo)> = None;

    for release in source.latest()? {
        // Stable sees stable releases; Beta sees both stable and prereleases.
        if release.draft || (release.prerelease && channel != UpdateChannel::Beta) {
            continue;
        }
        let version = semver::Version::parse(release.tag_name.trim_start_matches('v'))?;
        if version <= current {
            continue;
        }
        // Never one for another processor.
        let Some(asset) = release.assets.iter().find(|a| a.name.ends_with(ENDINGS.1)) else {
            continue;
        };
        let asset_url = asset.browser_download_url.clone();
        let asset_name = asset.name.clone();
        let asset_size = asset.size;
        let checksums_url = release
            .assets
            .iter()
            .find(|a| a.name == "SHA256SUMS")
            .map(|a| a.browser_download_url.clone());
        let signature_url = release
            .assets
            .iter()
            .find(|a| a.name == "SHA256SUMS.sig")
            .map(|a| a.browser_download_url.clone());
        let named = |wanted: &dyn Fn(&str) -> bool| {
            release
                .assets
                .iter()
                .find(|a| wanted(&a.name))
                .map(|a| UpdateAsset {
                    name: a.name.clone(),
                    size: a.size,
                    url: a.browser_download_url.clone(),
                })
        };
        let info = UpdateInfo {
            installer: named(&|name| name.to_ascii_lowercase().ends_with(ENDINGS.0)),
            small: named(&|name| name.ends_with(&small)),
            version: version.to_string(),
            channel,
            notes: release.body,
            published_at: release.published_at,
            asset_name,
            asset_size,
            asset_url,
            checksums_url,
            signature_url,
        };
        if best.as_ref().is_none_or(|(v, _)| version > *v) {
            best = Some((version, info));
        }
    }
    Ok(best.map(|(_, info)| info))
}

/// Maximum accepted download size: 200 MiB. Larger archives are rejected
/// before any bytes are written to disk.
pub const MAX_ASSET_BYTES: u64 = 200 * 1024 * 1024;

pub fn check_size(size: u64) -> Result<(), UpdateError> {
    if size > MAX_ASSET_BYTES {
        Err(UpdateError::TooLarge(size))
    } else {
        Ok(())
    }
}

/// Parses a `SHA256SUMS` document into a name → lowercase hex map.
pub fn parse_checksums(
    text: &str,
) -> Result<std::collections::HashMap<String, String>, UpdateError> {
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (hash, name) = line
            .split_once(char::is_whitespace)
            .ok_or_else(|| UpdateError::Checksum(format!("malformed line: {line}")))?;
        let hash = hash.trim().to_ascii_lowercase();
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(UpdateError::Checksum(format!("bad hash: {hash}")));
        }
        map.insert(name.trim().trim_start_matches('*').to_owned(), hash);
    }
    Ok(map)
}

/// Verifies an asset against a checksum entry. Never succeeds on a missing entry.
pub fn verify_asset(bytes: &[u8], name: &str, checksums: &str) -> Result<(), UpdateError> {
    let expected = parse_checksums(checksums)?
        .remove(name)
        .ok_or_else(|| UpdateError::Checksum(format!("no checksum for {name}")))?;
    let actual = hex::encode(Sha256::digest(bytes));
    if actual != expected {
        return Err(UpdateError::HashMismatch { expected, actual });
    }
    Ok(())
}

/// Verifying key for signed checksum files.
pub struct VerifyingKey {
    key: ed25519_dalek::VerifyingKey,
}

impl VerifyingKey {
    /// Parses a 32-byte hex-encoded Ed25519 public key.
    pub fn from_hex(text: &str) -> Result<Self, UpdateError> {
        let bytes = hex::decode(text.trim()).map_err(|e| UpdateError::Signature(e.to_string()))?;
        let bytes: [u8; 32] = bytes
            .try_into()
            .map_err(|_| UpdateError::Signature("public key must be 32 bytes".into()))?;
        let key = ed25519_dalek::VerifyingKey::from_bytes(&bytes)
            .map_err(|e| UpdateError::Signature(e.to_string()))?;
        Ok(Self { key })
    }
}

/// Verifies a minisign-style `trust.txt` signature: Ed25519 signature over the
/// checksum bytes, base64-encoded on one line. Any malformed input fails closed.
pub fn verify_signature(
    checksums: &[u8],
    signature_base64: &str,
    key: &VerifyingKey,
) -> Result<(), UpdateError> {
    use base64::Engine;
    use ed25519_dalek::Verifier;

    let raw = base64::engine::general_purpose::STANDARD
        .decode(signature_base64.trim())
        .map_err(|e| UpdateError::Signature(e.to_string()))?;
    let bytes: [u8; 64] = raw
        .try_into()
        .map_err(|_| UpdateError::Signature("signature must be 64 bytes".into()))?;
    let signature = ed25519_dalek::Signature::from_bytes(&bytes);
    key.key
        .verify(checksums, &signature)
        .map_err(|e| UpdateError::Signature(e.to_string()))
}

/// Verifies both layers: the checksum file's signature and the asset's hash.
/// Callers must never install an asset unless this returns Ok.
pub fn verify_release(
    asset: &[u8],
    asset_name: &str,
    checksums: &[u8],
    signature_base64: &str,
    key: &VerifyingKey,
) -> Result<(), UpdateError> {
    verify_signature(checksums, signature_base64, key)?;
    let text = std::str::from_utf8(checksums).map_err(|e| UpdateError::Checksum(e.to_string()))?;
    verify_asset(asset, asset_name, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StaticSource(Vec<Release>);
    impl ReleaseSource for StaticSource {
        fn latest(&self) -> Result<Vec<Release>, UpdateError> {
            Ok(self.0.clone())
        }
    }

    fn release(tag: &str, prerelease: bool) -> Release {
        Release {
            tag_name: tag.into(),
            name: tag.into(),
            body: "notes".into(),
            published_at: "2026-01-01".into(),
            prerelease,
            draft: false,
            assets: vec![ReleaseAsset {
                name: "windows-all-in-one-utility-1.0.0-portable.zip".into(),
                size: 123,
                browser_download_url: "https://example.invalid/asset.zip".into(),
            }],
        }
    }

    #[test]
    fn stable_channel_ignores_prereleases_and_older_versions() {
        let source = StaticSource(vec![
            release("v0.9.0", false),
            release("v0.1.1", false),
            release("v9.0.0-beta", true),
        ]);
        let found = check(&source, "0.1.0", UpdateChannel::Stable)
            .unwrap()
            .unwrap();
        assert_eq!(found.version, "0.9.0");
        assert_eq!(found.asset_size, 123);
    }

    #[test]
    fn beta_channel_sees_prereleases() {
        let source = StaticSource(vec![release("v0.2.0-beta", true)]);
        assert_eq!(
            check(&source, "0.1.0", UpdateChannel::Beta)
                .unwrap()
                .unwrap()
                .version,
            "0.2.0-beta"
        );
    }

    #[test]
    fn a_beta_goes_only_to_those_who_chose_it_and_ends_with_the_release() {
        let beta = StaticSource(vec![release("v1.6.2-beta.1", true)]);
        assert!(
            check(&beta, "1.6.1", UpdateChannel::Stable)
                .unwrap()
                .is_none()
        );
        assert!(
            check(&beta, "1.6.1", UpdateChannel::Beta)
                .unwrap()
                .is_some()
        );

        let done = StaticSource(vec![
            release("v1.6.2", false),
            release("v1.6.2-beta.2", true),
        ]);
        for channel in [UpdateChannel::Stable, UpdateChannel::Beta] {
            let found = check(&done, "1.6.2-beta.1", channel).unwrap().unwrap();
            assert_eq!(found.version, "1.6.2");
        }
    }

    #[test]
    fn beta_channel_also_sees_newer_stable_releases() {
        let source = StaticSource(vec![release("v0.2.0-beta", true), release("v0.3.0", false)]);
        assert_eq!(
            check(&source, "0.1.0", UpdateChannel::Beta)
                .unwrap()
                .unwrap()
                .version,
            "0.3.0"
        );
    }

    #[test]
    fn installer_asset_is_picked_up() {
        let mut with_setup = release("v0.4.0", false);
        with_setup.assets.push(ReleaseAsset {
            name: "windows-all-in-one-utility-0.4.0-setup.exe".into(),
            size: 9,
            browser_download_url: "https://example.invalid/setup.exe".into(),
        });
        let found = check(
            &StaticSource(vec![with_setup]),
            "0.1.0",
            UpdateChannel::Stable,
        )
        .unwrap()
        .unwrap();
        assert_eq!(found.installer.unwrap().size, 9);
    }

    #[test]
    fn a_small_update_is_for_one_version_and_one_processor() {
        let mut new = release("v1.6.6", false);
        let mine = small::ending("1.6.5");
        let arm = if mine.contains("arm64") {
            "x64"
        } else {
            "arm64"
        };
        for (size, end) in [
            (1, small::ending("1.6.4")),
            (2, format!("-{arm}-from-1.6.5.update")),
            (3, mine),
        ] {
            new.assets.push(ReleaseAsset {
                name: format!("windows-all-in-one-utility-1.6.6{end}"),
                size,
                browser_download_url: "https://example.invalid/small".into(),
            });
        }
        let source = StaticSource(vec![new]);
        let small = |current| {
            check(&source, current, UpdateChannel::Stable)
                .unwrap()
                .unwrap()
                .small
                .map(|a| a.size)
        };
        assert_eq!(small("1.6.5"), Some(3));
        assert_eq!(small("1.6.4"), Some(1));
        assert_eq!(small("1.6.3"), None);
    }

    #[test]
    fn every_processor_gets_its_own_files() {
        let names = [
            "app-1.6.2-arm64.zip",
            "app-1.6.2-portable.zip",
            "app-1.6.2-setup-arm64.exe",
            "app-1.6.2-setup-x86.exe",
            "app-1.6.2-setup.exe",
            "app-1.6.2-x86.zip",
        ];
        for arch in ["x86_64", "x86", "aarch64"] {
            let (setup, zip) = endings(arch);
            for ending in [setup, zip] {
                assert_eq!(
                    names.iter().filter(|name| name.ends_with(ending)).count(),
                    1
                );
            }
        }
        // What 1.6.1 and older look for finds only those for x64.
        let old = |name: &&&str| name.contains("portable") || name.ends_with("-setup.exe");
        assert_eq!(names.iter().filter(old).count(), 2);
    }

    #[test]
    fn up_to_date_returns_none() {
        let source = StaticSource(vec![release("v0.1.0", false)]);
        assert!(
            check(&source, "0.1.0", UpdateChannel::Stable)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn checksums_reject_tampered_assets_and_missing_entries() {
        let bytes = b"release archive bytes";
        let mut sums = format!(
            "{}  utility-portable-v1.zip\n",
            hex::encode(Sha256::digest(bytes))
        );
        assert!(verify_asset(bytes, "utility-portable-v1.zip", &sums).is_ok());
        assert!(verify_asset(b"evil", "utility-portable-v1.zip", &sums).is_err());
        assert!(verify_asset(bytes, "other.zip", &sums).is_err());
        sums.push_str("zzzz  broken.zip\n");
        assert!(parse_checksums(&sums).is_err());
    }

    #[test]
    fn signed_checksums_verify_and_tampering_fails_closed() {
        use base64::Engine;
        use ed25519_dalek::{Signer, SigningKey};

        let checksums = b"abc123  utility-portable-v1.zip\n";
        let signing = SigningKey::from_bytes(&[9u8; 32]);
        let signature = signing.sign(checksums).to_bytes();
        let encoded = base64::engine::general_purpose::STANDARD.encode(signature);
        let public = hex::encode(signing.verifying_key().to_bytes());
        let key = VerifyingKey::from_hex(&public).unwrap();

        assert!(verify_signature(checksums, &encoded, &key).is_ok());
        // Flipping one byte of the signed document must fail.
        let mut tampered = checksums.to_vec();
        tampered[0] = b'X';
        assert!(verify_signature(&tampered, &encoded, &key).is_err());
        // Bad base64, short signature and a wrong key must all fail closed.
        assert!(verify_signature(checksums, "!!!", &key).is_err());
        assert!(verify_signature(checksums, "AAAA", &key).is_err());
        let wrong = VerifyingKey::from_hex(&"11".repeat(32)).unwrap();
        assert!(verify_signature(checksums, &encoded, &wrong).is_err());
    }

    #[test]
    fn size_cap_rejects_huge_assets() {
        assert!(check_size(MAX_ASSET_BYTES).is_ok());
        assert!(check_size(MAX_ASSET_BYTES + 1).is_err());
    }
}
