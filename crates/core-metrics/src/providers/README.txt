crates/core-metrics/src/providers/
================================

Hardware providers. Every reading is a Metric<T>: a missing sensor is reported
as Unavailable with a reason, never as 0.

disk.rs   WMI disk inventory and free space.
smart.rs  SMART health (Good/Warning/Critical/Unknown).
gpu.rs    NVML for NVIDIA (others report why they are unsupported).
thermal.rs Best-effort ACPI thermal zone (a system zone, not CPU package).
