crates/core-model/
===================

Shared data transfer objects between the Rust backend and the UI.

Layout
------
src/lib.rs  Metric<T> (Available | Unavailable(reason)), SystemSnapshot and the
            other DTOs every layer passes around. No I/O, no Windows APIs.
