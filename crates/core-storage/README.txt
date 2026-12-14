crates/core-storage/
====================

SQLite-backed telemetry history (WAL): raw samples, hourly/daily/monthly/yearly
rollups and the audit store.

Layout
------
src/lib.rs    Schema, writer and rollup queries.
src/audit.rs  Persistent audit entries.
