crates/core-metrics/src/providers/
================================

Hardware providers. Every reading is a Metric<T>: a missing sensor is reported
as Unavailable with a reason, never as 0.

disk.rs   WMI disk inventory and free space.
smart.rs  SMART health (Good/Warning/Critical/Unknown): WMI verdicts and
          counters joined to volumes, merged with smart_native.
smart_native.rs  Raw SMART from the drive, like CrystalDiskInfo: the NVMe
          health log and ATA attributes/thresholds, with the health
          percentage (NVMe: 100 - Percentage Used; SATA SSD: vendor life
          attribute; HDD: none, status from attributes only).
gpu.rs    NVML for NVIDIA (others report why they are unsupported).
frames.rs Frame rate of the app in front, counted from Windows' present events
          (ETW). Needs administrator rights; never touches the game.
afterburner.rs  CPU temperature and power shared by MSI Afterburner.
thermal.rs Best-effort ACPI thermal zone (a system zone, not CPU package).
