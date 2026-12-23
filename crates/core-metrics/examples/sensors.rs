// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Prints the frame rate and CPU sensors once a second, to check a machine
//! without starting the app: `cargo run -p core-metrics --example sensors`.

fn main() {
    let mut sampler = core_metrics::Sampler::new();
    sampler.set_frame_counting(true);
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let snapshot = sampler.sample();
        println!(
            "fps {:?} | cpu {:?} C, {:?} W",
            snapshot.frame_rate, snapshot.cpu.temperature_c, snapshot.cpu.package_watts
        );
    }
}
