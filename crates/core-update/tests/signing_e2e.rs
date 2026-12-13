// End-to-end check: the release signer's output verifies with the library.
use std::process::Command;

use core_update::{VerifyingKey, verify_signature};
use ed25519_dalek::SigningKey;

#[test]
fn cli_signature_verifies_with_embedded_key() {
    let dir = std::env::temp_dir().join(format!("sign-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sums = dir.join("SHA256SUMS");
    std::fs::write(&sums, "abc  portable.zip\n").unwrap();

    let signing = SigningKey::from_bytes(&[3u8; 32]);
    let key_hex = hex::encode(signing.verifying_key().to_bytes());
    let status = Command::new(env!("CARGO_BIN_EXE_sign"))
        .arg(&sums)
        .env("MINISIGN_SECRET_KEY", hex::encode([3u8; 32]))
        .status()
        .unwrap();
    assert!(status.success());

    let signature = std::fs::read_to_string(dir.join("SHA256SUMS.sig")).unwrap();
    let key = VerifyingKey::from_hex(&key_hex).unwrap();
    assert!(verify_signature(b"abc  portable.zip\n", &signature, &key).is_ok());
    // A tampered document must not verify.
    assert!(verify_signature(b"XYZ  portable.zip\n", &signature, &key).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn valid_signature_with_wrong_asset_hash_is_rejected() {
    use core_update::verify_release;
    use ed25519_dalek::{Signer, SigningKey};

    let signing = SigningKey::from_bytes(&[4u8; 32]);
    let key = core_update::VerifyingKey::from_hex(&hex::encode(signing.verifying_key().to_bytes()))
        .unwrap();
    // The checksum file is correctly signed, but lists the hash of a different file.
    let checksums =
        b"0000000000000000000000000000000000000000000000000000000000000000  portable.zip\n";
    let signature = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        signing.sign(checksums).to_bytes(),
    );
    let result = verify_release(b"actual bytes", "portable.zip", checksums, &signature, &key);
    assert!(matches!(
        result,
        Err(core_update::UpdateError::HashMismatch { .. })
    ));
}
