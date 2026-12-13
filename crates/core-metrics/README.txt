core-metrics — telemetry sampling and hardware providers.

- src/lib.rs: 1 Hz sampler producing SystemSnapshot; rate calculations.
- src/providers/gpu.rs: NVML (NVIDIA) GPU metrics; best-effort.
- src/providers/thermal.rs: ACPI thermal-zone temperature, explicitly
  labelled as a system zone, never assumed to be a CPU-package sensor.
- src/providers/smart.rs: WMI predictive-failure disk health; unavailable
  when the driver exposes no reading.
- tests/: capability probes that never assert specific hardware exists.

Every metric is Metric<T>: Available { value } or Unavailable { reason }.
Missing sensors never render as fake zeros.
