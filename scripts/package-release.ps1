# Packages the release binary into a portable zip and a per-user installer,
# then writes SHA256SUMS over both (the release workflow signs it).
#
# Requires: frontend built, `cargo build --release --features custom-protocol`,
# `cargo build --release -p utility-updater`,
# and NSIS (makensis on PATH, or unpacked under .tools/nsis-*).
param([Parameter(Mandatory = $true)][string]$Version)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target/release/windows-all-in-one-utility.exe'
if (-not (Test-Path $exe)) { throw "Build the release binary first: $exe" }
$updater = Join-Path $root 'target/release/utility-updater.exe'
if (-not (Test-Path $updater)) { throw "Build Utility Updater first (cargo build --release -p utility-updater): $updater" }

$clean = $Version.TrimStart('v')
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Get-ChildItem $dist -File -ErrorAction SilentlyContinue | Remove-Item -Force

# -- Portable zip ------------------------------------------------------------
# portable.flag makes the app keep settings, quarantine, audit log and logs in
# the data\ folder beside the exe, so the whole app lives inside the zip.
$portableName = "windows-all-in-one-utility-$clean-portable"
$stage = Join-Path $dist $portableName
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'data') | Out-Null
Copy-Item $exe (Join-Path $stage 'windows-all-in-one-utility.exe')
Copy-Item $updater (Join-Path $stage 'utility-updater.exe')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $stage 'LICENSE.txt')
@"
This file makes Windows All-in-One Utility run in portable mode.
Settings, quarantined files, the audit log and logs are stored in the
data folder next to the program instead of in your user profile.
Delete this file to use the normal per-user locations instead.
"@ | Set-Content (Join-Path $stage 'portable.flag') -Encoding utf8
@"
Windows All-in-One Utility $clean (portable)

Run windows-all-in-one-utility.exe. Nothing is installed; everything the app
stores goes into the data folder. To move it, move the whole folder.
Updates: the app checks GitHub Releases. Update now (or running
utility-updater.exe) downloads the new version, verifies its signature and
checksum, replaces the app files and keeps the data folder.
"@ | Set-Content (Join-Path $stage 'README.txt') -Encoding utf8
"App data for portable mode lives here." | Set-Content (Join-Path $stage 'data/README.txt') -Encoding utf8
Compress-Archive -Path $stage -DestinationPath (Join-Path $dist "$portableName.zip") -Force
Remove-Item $stage -Recurse -Force

# -- Installer ---------------------------------------------------------------
$makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $makensis) {
  foreach ($folder in @('.tools', 'target/tools')) {
    $bundled = Get-ChildItem (Join-Path $root $folder) -Filter makensis.exe -Recurse -ErrorAction SilentlyContinue |
      Where-Object { $_.DirectoryName -notlike '*\Bin' } | Select-Object -First 1
    if ($bundled) { $makensis = $bundled.FullName; break }
  }
}
$setup = Join-Path $dist "windows-all-in-one-utility-$clean-setup.exe"
if ($makensis) {
  & $makensis /V2 "/DVERSION=$clean" "/DSOURCE_EXE=$exe" "/DUPDATER_EXE=$updater" "/DROOT=$root" "/DOUT_FILE=$setup" (Join-Path $root 'scripts/installer.nsi')
  if ($LASTEXITCODE -ne 0) { throw "makensis failed with $LASTEXITCODE" }
} else {
  Write-Warning 'makensis not found (PATH or .tools/nsis-*); skipping the installer.'
}

# -- Checksums ---------------------------------------------------------------
$hashLines = Get-ChildItem $dist -File | Where-Object { $_.Name -notlike 'SHA256SUMS*' } | ForEach-Object {
  "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
}
$hashLines | Set-Content (Join-Path $dist 'SHA256SUMS')
Write-Host "Packaged $clean into $dist"
Get-ChildItem $dist -File | ForEach-Object { Write-Host ("  {0,-55} {1,8:N1} MB" -f $_.Name, ($_.Length / 1MB)) }
