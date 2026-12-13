Updater integration tests.
signing_e2e.rs runs the real sign CLI and verifies its output with the app's
verifier, including a tampered-document rejection.
