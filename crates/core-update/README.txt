core-update — signed update checks.
Fetches GitHub Releases, filters by channel/semver, enforces a 200 MiB cap,
verifies an Ed25519 signature over SHA256SUMS and then the asset hash. Anything
missing or malformed fails closed. The `sign` binary creates signatures for
releases. Network I/O is injectable for offline tests.
Not in the Microsoft Store version (docs/microsoft-store.md).
