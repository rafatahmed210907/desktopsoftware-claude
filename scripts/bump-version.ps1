# Bumps the app version in every place it is recorded:
#   - Cargo.toml (workspace.package.version)
#   - crates/app/tauri.conf.json
#   - frontend/package.json + package-lock.json (root entries only)
# Then add the CHANGELOG entry and rebuild.
param([Parameter(Mandatory = $true)][string]$Version)

$ErrorActionPreference = 'Stop'
$clean = $Version.TrimStart('v')
$root = Split-Path -Parent $PSScriptRoot

# Cargo workspace version (the only top-level `version =` line).
$cargo = Join-Path $root 'Cargo.toml'
(Get-Content $cargo -Raw) -replace '(?m)^version = "[^"]+"', "version = `"$clean`"" |
  Set-Content $cargo -NoNewline

# Tauri config.
$tauri = Join-Path $root 'crates/app/tauri.conf.json'
(Get-Content $tauri -Raw) -replace '("version":\s*)"[^"]+"', "`$1`"$clean`"" |
  Set-Content $tauri -NoNewline

# npm manifests: only the root version fields, never dependency versions.
$npmFiles = @('frontend/package.json', 'frontend/package-lock.json')
foreach ($file in $npmFiles) {
  $path = (Join-Path $root $file).Replace('\', '\\')
  node -e "const fs=require('fs');const p='$path';const l=JSON.parse(fs.readFileSync(p,'utf8'));l.version='$clean';if(l.packages&&l.packages[''])l.packages[''].version='$clean';fs.writeFileSync(p,JSON.stringify(l,null,2)+'\n');"
}

Write-Host "Version set to $clean in Cargo, Tauri and npm manifests."
Write-Host 'Next: add the CHANGELOG entry, rebuild the frontend and the release exe.'
