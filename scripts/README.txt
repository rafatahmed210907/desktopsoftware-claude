Maintenance and release scripts.
check-readmes.ps1 / check-docs.ps1 enforce per-folder docs and valid links.
package-release.ps1 builds the portable zip and NSIS installer and writes
SHA256SUMS. Signing is done by the core-update `sign` binary in CI.

test-elevated-start.ps1  CI only: installs the app with the widgets, updates it
                         while they run, checks its administrator
                         sign-in task, uninstalls and checks it is gone.

test-widgets.ps1         Runs the tests of the widgets program in the workflows,
                         gives a failure a second chance and reports the reason.

build-icloud.ps1         Makes dist/icloud: the iCloud helper of the widgets with a
                         Python of its own, for the folder next to the app.

build-msix.ps1           Builds the edition for the Microsoft Store (docs/microsoft-store.md).
