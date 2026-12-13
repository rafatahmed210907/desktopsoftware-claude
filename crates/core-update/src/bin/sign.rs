// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Release-signing CLI: signs SHA256SUMS with an Ed25519 seed supplied via
//! `MINISIGN_SECRET_KEY` (64 hex chars) and writes base64 to SHA256SUMS.sig.
//! It prints the matching public key, which is embedded into release builds as
//! `UPDATE_PUBLIC_KEY_HEX`.

use std::io::Write;

use ed25519_dalek::{Signer, SigningKey};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "SHA256SUMS".into());
    let document = std::fs::read(&path)?;
    let hex = std::env::var("MINISIGN_SECRET_KEY")
        .map_err(|_| "MINISIGN_SECRET_KEY is not set".to_owned())?;
    let hex: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() != 64 {
        return Err("MINISIGN_SECRET_KEY must be a 32-byte hex seed".into());
    }
    let seed: [u8; 32] = hex::decode(&hex)?
        .try_into()
        .map_err(|_| "bad seed length".to_owned())?;
    let signing = SigningKey::from_bytes(&seed);
    let signature = signing.sign(&document).to_bytes();
    let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, signature);
    let output = format!("{path}.sig");
    let mut file = std::fs::File::create(&output)?;
    writeln!(file, "{encoded}")?;

    let public = signing.verifying_key().to_bytes();
    eprintln!(
        "Public key (embed as UPDATE_PUBLIC_KEY_HEX): {}",
        hex::encode(public)
    );
    eprintln!("Signed {path} -> {output}");
    Ok(())
}
