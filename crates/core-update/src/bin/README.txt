Signing CLI source.
`cargo run -p core-update --bin sign -- dist/SHA256SUMS` with
MINISIGN_SECRET_KEY set signs the checksum file and prints the public key to
embed as UPDATE_PUBLIC_KEY_HEX in release builds.
