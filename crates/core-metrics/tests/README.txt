Live capability probes for hardware providers. These tests run on the
build machine but assert only that readings are honest (plausible range or
a non-empty "unavailable" reason), never that specific hardware is present.

frames_live.rs draws DirectX frames at a known pace and checks the counted
rate. It needs administrator rights: skipped without them, required on CI.
