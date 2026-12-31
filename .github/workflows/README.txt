.github/workflows/
==================

GitHub Actions pipelines.

Files
-----
pr.yml       Pull-request checks: frontend, Rust (fmt/clippy/test), docs.
release.yml  Release build, packaging and upload, for a tag v* on main. It refuses
             a tag on any other branch.
