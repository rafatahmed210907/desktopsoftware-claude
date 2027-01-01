Driver Updater pages (Scan, Game components, Backup & restore, Fix tools,
History) and their shared pieces: ScanRing, DriverRow, HardwareOverview,
meta.ts (categories, vendors, grouping) and hooks.ts (elevation, job progress).
DeviceBento lays All devices out as one tile per category (packTiles keeps
the rows gap-free); Game components uses a fixed bento (Visual C++ tall).
RepairWindowsCard runs DISM and SFC; NetworkFixDialog asks what else to reset.
Not in the Microsoft Store version (docs/microsoft-store.md).
