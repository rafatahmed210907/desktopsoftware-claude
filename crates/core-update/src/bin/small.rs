// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Makes a small update out of the portable zips of two versions:
//! `small <old version> <old.zip> <new version> <new.zip> <setup without programs> <out.update>`
//! scripts/package-release.ps1 runs it for each of the last versions.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, old, to, new, setup, out] = args.as_slice() else {
        eprintln!("small <old version> <old.zip> <new version> <new.zip> <setup> <out.update>");
        return ExitCode::from(2);
    };
    let out = Path::new(out);
    let made = core_update::small::make(
        (from, Path::new(old)),
        (to, Path::new(new)),
        Path::new(setup),
        out,
    );
    match made {
        Ok(()) => {
            let size = std::fs::metadata(out).map_or(0, |m| m.len());
            println!("{from} -> {to}: {:.2} MB", size as f64 / 1e6);
            ExitCode::SUCCESS
        }
        Err(error) => {
            let _ = std::fs::remove_file(out);
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
