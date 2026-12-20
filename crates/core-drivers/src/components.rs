// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Game components: the runtimes games need (DirectX, Visual C++,
//! .NET, XNA, OpenAL, PhysX, Vulkan). Detected locally, installed through
//! winget from the official packages.

use serde::{Deserialize, Serialize};

use crate::run_hidden;

/// How a component is detected.
enum Detect {
    /// Any of these files exists under `%SystemRoot%`.
    AnyFile(&'static [&'static str]),
    /// An uninstall entry whose display name contains every `all` term,
    /// at least one `any` term (when given) and no `none` term.
    Uninstall {
        all: &'static [&'static str],
        any: &'static [&'static str],
        none: &'static [&'static str],
    },
    /// A .NET Windows Desktop runtime with this major version prefix.
    DotnetDesktop(&'static str),
}

struct Entry {
    id: &'static str,
    name: &'static str,
    group: &'static str,
    description: &'static str,
    winget_id: &'static str,
    detect: Detect,
}

const VC_ANY_2015: &[&str] = &["2015", "2017", "2019", "2022", "v14"];

const CATALOG: &[Entry] = &[
    Entry {
        id: "directx",
        name: "DirectX End-User Runtime",
        group: "DirectX",
        description: "Legacy DirectX 9-11 libraries (D3DX, XAudio, XInput) many older games still load.",
        winget_id: "Microsoft.DirectX",
        detect: Detect::AnyFile(&["System32\\d3dx9_43.dll", "SysWOW64\\d3dx9_43.dll"]),
    },
    Entry {
        id: "vc2015-x64",
        name: "Visual C++ 2015-2022 (x64)",
        group: "Visual C++",
        description: "Runtime for most modern 64-bit games and apps.",
        winget_id: "Microsoft.VCRedist.2015+.x64",
        detect: Detect::Uninstall {
            all: &["visual c++", "redistributable", "x64"],
            any: VC_ANY_2015,
            none: &[],
        },
    },
    Entry {
        id: "vc2015-x86",
        name: "Visual C++ 2015-2022 (x86)",
        group: "Visual C++",
        description: "Runtime for modern 32-bit games, launchers and anti-cheat.",
        winget_id: "Microsoft.VCRedist.2015+.x86",
        detect: Detect::Uninstall {
            all: &["visual c++", "redistributable", "x86"],
            any: VC_ANY_2015,
            none: &[],
        },
    },
    Entry {
        id: "vc2013-x64",
        name: "Visual C++ 2013 (x64)",
        group: "Visual C++",
        description: "Needed by games built with Visual Studio 2013.",
        winget_id: "Microsoft.VCRedist.2013.x64",
        detect: Detect::Uninstall {
            all: &["visual c++ 2013", "x64"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2013-x86",
        name: "Visual C++ 2013 (x86)",
        group: "Visual C++",
        description: "32-bit runtime for Visual Studio 2013 games.",
        winget_id: "Microsoft.VCRedist.2013.x86",
        detect: Detect::Uninstall {
            all: &["visual c++ 2013", "x86"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2012-x64",
        name: "Visual C++ 2012 (x64)",
        group: "Visual C++",
        description: "Needed by games built with Visual Studio 2012.",
        winget_id: "Microsoft.VCRedist.2012.x64",
        detect: Detect::Uninstall {
            all: &["visual c++ 2012", "x64"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2012-x86",
        name: "Visual C++ 2012 (x86)",
        group: "Visual C++",
        description: "32-bit runtime for Visual Studio 2012 games.",
        winget_id: "Microsoft.VCRedist.2012.x86",
        detect: Detect::Uninstall {
            all: &["visual c++ 2012", "x86"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2010-x64",
        name: "Visual C++ 2010 (x64)",
        group: "Visual C++",
        description: "Common in games from 2010 to 2014.",
        winget_id: "Microsoft.VCRedist.2010.x64",
        detect: Detect::Uninstall {
            all: &["visual c++ 2010", "x64"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2010-x86",
        name: "Visual C++ 2010 (x86)",
        group: "Visual C++",
        description: "32-bit runtime common in games from 2010 to 2014.",
        winget_id: "Microsoft.VCRedist.2010.x86",
        detect: Detect::Uninstall {
            all: &["visual c++ 2010", "x86"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2008-x64",
        name: "Visual C++ 2008 (x64)",
        group: "Visual C++",
        description: "Older games and tools.",
        winget_id: "Microsoft.VCRedist.2008.x64",
        detect: Detect::Uninstall {
            all: &["visual c++ 2008", "x64"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2008-x86",
        name: "Visual C++ 2008 (x86)",
        group: "Visual C++",
        description: "Older 32-bit games and tools.",
        winget_id: "Microsoft.VCRedist.2008.x86",
        detect: Detect::Uninstall {
            all: &["visual c++ 2008", "x86"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2005-x64",
        name: "Visual C++ 2005 (x64)",
        group: "Visual C++",
        description: "Classic games from the mid-2000s.",
        winget_id: "Microsoft.VCRedist.2005.x64",
        detect: Detect::Uninstall {
            all: &["visual c++ 2005", "x64"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vc2005-x86",
        name: "Visual C++ 2005 (x86)",
        group: "Visual C++",
        description: "Classic 32-bit games from the mid-2000s.",
        winget_id: "Microsoft.VCRedist.2005.x86",
        detect: Detect::Uninstall {
            all: &["visual c++ 2005"],
            any: &[],
            none: &["x64"],
        },
    },
    Entry {
        id: "dotnet-desktop-8",
        name: ".NET Desktop Runtime 8",
        group: ".NET",
        description: "Runtime for launchers, mod managers and tools built on .NET 8.",
        winget_id: "Microsoft.DotNet.DesktopRuntime.8",
        detect: Detect::DotnetDesktop("8."),
    },
    Entry {
        id: "dotnet-desktop-9",
        name: ".NET Desktop Runtime 9",
        group: ".NET",
        description: "Runtime for apps built on .NET 9.",
        winget_id: "Microsoft.DotNet.DesktopRuntime.9",
        detect: Detect::DotnetDesktop("9."),
    },
    Entry {
        id: "xna",
        name: "XNA Framework 4.0",
        group: "Runtimes",
        description: "Required by XNA games such as Terraria and Stardew Valley's older builds.",
        winget_id: "Microsoft.XNARedist",
        detect: Detect::Uninstall {
            all: &["xna framework redistributable"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "openal",
        name: "OpenAL",
        group: "Runtimes",
        description: "3D audio library used by many games.",
        winget_id: "CreativeTechnology.OpenAL",
        detect: Detect::AnyFile(&["System32\\OpenAL32.dll", "SysWOW64\\OpenAL32.dll"]),
    },
    Entry {
        id: "physx",
        name: "NVIDIA PhysX",
        group: "Runtimes",
        description: "Physics engine runtime for PhysX games.",
        winget_id: "Nvidia.PhysX",
        detect: Detect::Uninstall {
            all: &["physx"],
            any: &[],
            none: &[],
        },
    },
    Entry {
        id: "vulkan",
        name: "Vulkan Runtime",
        group: "Runtimes",
        description: "Loader for Vulkan games (usually installed with GPU drivers).",
        winget_id: "KhronosGroup.VulkanRT",
        detect: Detect::AnyFile(&["System32\\vulkan-1.dll"]),
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameComponent {
    pub id: String,
    pub name: String,
    pub group: String,
    pub description: String,
    pub winget_id: String,
    pub installed: bool,
    pub version: Option<String>,
}

/// Uninstall entries: (lowercased display name, version).
#[cfg(windows)]
fn uninstall_entries() -> Vec<(String, Option<String>)> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

    const PATHS: &[&str] = &[
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ];
    let mut entries = Vec::new();
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let root = RegKey::predef(hive);
        for path in PATHS {
            let Ok(key) = root.open_subkey_with_flags(path, KEY_READ) else {
                continue;
            };
            for name in key.enum_keys().flatten() {
                let Ok(app) = key.open_subkey_with_flags(&name, KEY_READ) else {
                    continue;
                };
                if let Ok(display) = app.get_value::<String, _>("DisplayName") {
                    entries.push((
                        display.to_lowercase(),
                        app.get_value::<String, _>("DisplayVersion").ok(),
                    ));
                }
            }
        }
    }
    entries
}

#[cfg(not(windows))]
fn uninstall_entries() -> Vec<(String, Option<String>)> {
    Vec::new()
}

fn matches_name(name: &str, all: &[&str], any: &[&str], none: &[&str]) -> bool {
    all.iter().all(|term| name.contains(term))
        && (any.is_empty() || any.iter().any(|term| name.contains(term)))
        && !none.iter().any(|term| name.contains(term))
}

fn dotnet_desktop(prefix: &str) -> Option<String> {
    let base = std::env::var("ProgramW6432")
        .or_else(|_| std::env::var("ProgramFiles"))
        .ok()?;
    let dir = std::path::Path::new(&base).join("dotnet\\shared\\Microsoft.WindowsDesktop.App");
    let mut versions: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(prefix))
        .collect();
    versions.sort();
    versions.pop()
}

/// Detects every component in the catalog.
pub fn detect_all() -> Vec<GameComponent> {
    let uninstall = uninstall_entries();
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    CATALOG
        .iter()
        .map(|entry| {
            let (installed, version) = match &entry.detect {
                Detect::AnyFile(files) => (
                    files
                        .iter()
                        .any(|file| std::path::Path::new(&system_root).join(file).exists()),
                    None,
                ),
                Detect::Uninstall { all, any, none } => uninstall
                    .iter()
                    .find(|(name, _)| matches_name(name, all, any, none))
                    .map_or((false, None), |(_, version)| (true, version.clone())),
                Detect::DotnetDesktop(prefix) => {
                    let version = dotnet_desktop(prefix);
                    (version.is_some(), version)
                }
            };
            GameComponent {
                id: entry.id.into(),
                name: entry.name.into(),
                group: entry.group.into(),
                description: entry.description.into(),
                winget_id: entry.winget_id.into(),
                installed,
                version,
            }
        })
        .collect()
}

/// True when winget (App Installer) is available.
pub fn winget_available() -> bool {
    run_hidden("winget", &["--version"]).is_ok_and(|output| output.success)
}

/// Installs one component through winget. Installers that need admin
/// rights show their own UAC prompt.
pub fn install(id: &str) -> Result<String, String> {
    let entry = CATALOG
        .iter()
        .find(|entry| entry.id == id)
        .ok_or("Unknown component.")?;
    let output = run_hidden(
        "winget",
        &[
            "install",
            "--id",
            entry.winget_id,
            "--exact",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
    )
    .map_err(|error| {
        format!(
            "winget is not available ({error}). Install App Installer from the Microsoft Store."
        )
    })?;
    // 0x8A15002B: already installed and no newer version.
    const ALREADY: i32 = 0x8A15_002Bu32 as i32;
    match output.code {
        Some(0) => Ok(format!("{} installed.", entry.name)),
        Some(ALREADY) => Ok(format!("{} is already installed.", entry.name)),
        _ => {
            let last = output
                .stdout
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("winget failed")
                .trim()
                .to_owned();
            Err(format!("{}: {last}", entry.name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_rules() {
        let name = "microsoft visual c++ 2015-2022 redistributable (x64) - 14.40.33810";
        assert!(matches_name(
            name,
            &["visual c++", "redistributable", "x64"],
            VC_ANY_2015,
            &[]
        ));
        assert!(!matches_name(name, &["visual c++ 2013"], &[], &[]));
        assert!(!matches_name(
            "microsoft visual c++ 2005 redistributable (x64)",
            &["visual c++ 2005"],
            &[],
            &["x64"]
        ));
    }

    #[test]
    fn catalog_ids_are_unique() {
        let mut ids: Vec<_> = CATALOG.iter().map(|entry| entry.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATALOG.len());
    }
}
