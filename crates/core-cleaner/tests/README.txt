Integration tests for core-cleaner.
e2e.rs verifies plan -> quarantine -> restore against real files, and checks that
a directory junction cannot cause a file outside the allowlist to be cleaned.
