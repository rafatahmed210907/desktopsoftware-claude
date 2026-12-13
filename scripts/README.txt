Maintenance and release scripts.
check-readmes.ps1 / check-docs.ps1 enforce per-folder docs and valid links.
package-release.ps1 builds the portable zip and NSIS installer and writes
SHA256SUMS. Signing is done by the core-update `sign` binary in CI.
