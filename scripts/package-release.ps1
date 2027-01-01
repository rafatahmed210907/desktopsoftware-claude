# Packages the release binary into a portable zip and a per-user installer,
# then writes SHA256SUMS over both (the release workflow signs it).
#
# Requires: frontend built, `cargo build --release --features custom-protocol`,
# `cargo build --release -p utility-updater -p utility-uninstaller`,
# `cargo build --release -p smooth-shell` in vendor/smooth (the widgets),
# and NSIS (makensis on PATH, or unpacked under .tools/nsis-*).
#
# -Arch x86 or arm64 packs what `cargo build --target` made for another
# processor and adds it to what is in dist already; pack x64 first.
# -Before is a folder with the portable zips of earlier versions. For each one
# there is also a small update with only what has changed since (.update, see
# crates/core-update/src/small.rs).
# UTILITY_SIGN_COMMAND, if set, signs every program, with "%1" where the file
# goes. The edition for the Microsoft Store has scripts/build-msix.ps1.
param([Parameter(Mandatory = $true)][string]$Version, [ValidateSet('x64', 'x86', 'arm64')][string]$Arch = 'x64', [string]$Before = '')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$built = @{ x64 = 'release'; x86 = 'i686-pc-windows-msvc/release'; arm64 = 'aarch64-pc-windows-msvc/release' }[$Arch]
# Versions up to 1.6.1 take the first file with "portable" or "-setup.exe" in its name, so only x64 has those.
$suffix = if ($Arch -eq 'x64') { '' } else { "-$Arch" }
$exe = Join-Path $root "target/$built/windows-all-in-one-utility.exe"
if (-not (Test-Path $exe)) { throw "Build the release binary first: $exe" }
$updater = Join-Path $root "target/$built/utility-updater.exe"
if (-not (Test-Path $updater)) { throw "Build Utility Updater first (cargo build --release -p utility-updater): $updater" }

$uninstaller = Join-Path $root "target/$built/utility-uninstaller.exe"
if (-not (Test-Path $uninstaller)) { throw "Build Utility Uninstaller first (cargo build --release -p utility-uninstaller): $uninstaller" }

$widgets = Join-Path $root "vendor/smooth/target/$built/smooth.exe"
if (-not (Test-Path $widgets)) { throw "Build the widgets first (cargo build --release -p smooth-shell in vendor/smooth): $widgets" }

$clean = $Version.TrimStart('v')
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
if ($Arch -eq 'x64') { Get-ChildItem $dist -File -ErrorAction SilentlyContinue | Remove-Item -Force }

# -- Signatures --------------------------------------------------------------
$sign = $env:UTILITY_SIGN_COMMAND
if ($sign -and -not $sign.Contains('"%1"')) { throw 'UTILITY_SIGN_COMMAND needs "%1" where the file goes.' }
function Set-Signature([string]$file) {
  if (-not $sign) { return }
  cmd /d /s /c "`"$($sign.Replace('%1', $file))`""
  if ($LASTEXITCODE -ne 0) { throw "Signing $file failed with $LASTEXITCODE" }
}
$exe, $updater, $uninstaller, $widgets | ForEach-Object { Set-Signature $_ }

# -- Portable zip ------------------------------------------------------------
# portable.flag makes the app keep settings, quarantine, audit log and logs in
# the data\ folder beside the exe, so the whole app lives inside the zip.
$portableName = "windows-all-in-one-utility-$clean$(if ($suffix) { $suffix } else { '-portable' })"
$stage = Join-Path $dist $portableName
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'data') | Out-Null
Copy-Item $exe (Join-Path $stage 'windows-all-in-one-utility.exe')
Copy-Item $updater (Join-Path $stage 'utility-updater.exe')
Copy-Item $uninstaller (Join-Path $stage 'utility-uninstaller.exe')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $stage 'LICENSE.txt')
Copy-Item (Join-Path $root 'THIRD_PARTY_NOTICES.md') (Join-Path $stage 'THIRD-PARTY-NOTICES.txt')
Copy-Item $widgets (Join-Path $stage 'utility-widgets.exe')
Copy-Item (Join-Path $root 'vendor/smooth/LICENSE') (Join-Path $stage 'WIDGETS-LICENSE.txt')
Copy-Item (Join-Path $root 'vendor/smooth/README.txt') (Join-Path $stage 'WIDGETS-README.txt')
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
To remove it, run utility-uninstaller.exe: it brings the Windows taskbar, your
lock screen picture and your monitor colours back, takes the app out of the
sign-in start and deletes its files. Other files in this folder stay.

utility-widgets.exe is a separate program under the GPL-3.0; see
WIDGETS-LICENSE.txt and WIDGETS-README.txt. Its source is in vendor/smooth of
https://github.com/rafatahmed210907/desktopsoftware-claude/tree/v$clean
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
$setup = Join-Path $dist "windows-all-in-one-utility-$clean-setup$suffix.exe"
$extra = @()
if ($sign) { $extra += '/DSIGN' } # the command itself is read from UTILITY_SIGN_COMMAND
function New-Setup([string]$file, [string[]]$more) {
  & $makensis /V2 "/DVERSION=$clean" "/DVERSION_NUMBERS=$(($clean -split '-')[0])" "/DSOURCE_EXE=$exe" "/DUPDATER_EXE=$updater" "/DWIDGETS_EXE=$widgets" "/DUNINSTALLER_EXE=$uninstaller" "/DROOT=$root" "/DOUT_FILE=$file" @more (Join-Path $root 'scripts/installer.nsi')
  if ($LASTEXITCODE -ne 0) { throw "makensis failed with $LASTEXITCODE" }
  Set-Signature $file
}
if ($makensis) { New-Setup $setup $extra } else {
  Write-Warning 'makensis not found (PATH or .tools/nsis-*); skipping the installer.'
}

# -- Small updates -----------------------------------------------------------
$ending = if ($suffix) { "$suffix.zip" } else { '-portable.zip' }
$earlier = @(if ($Before -and $makensis) { Get-ChildItem $Before -File -Filter "windows-all-in-one-utility-*$ending" })
if ($earlier) {
  $small = Join-Path ([IO.Path]::GetTempPath()) "aio-small-setup-$PID.exe"
  New-Setup $small ($extra + '/DSMALL')
  foreach ($zip in $earlier) {
    $from = $zip.Name.Substring('windows-all-in-one-utility-'.Length)
    $from = $from.Substring(0, $from.Length - $ending.Length)
    if ($from -eq $clean) { continue }
    $out = Join-Path $dist "windows-all-in-one-utility-$clean-$Arch-from-$from.update"
    cargo run --quiet --release --locked --manifest-path (Join-Path $root 'Cargo.toml') -p core-update --bin small -- $from $zip.FullName $clean (Join-Path $dist "$portableName.zip") $small $out
    if ($LASTEXITCODE -ne 0) { throw "The small update from $from failed with $LASTEXITCODE" }
  }
  Remove-Item $small -Force
}

# -- Checksums ---------------------------------------------------------------
$hashLines = Get-ChildItem $dist -File | Where-Object { $_.Name -notlike 'SHA256SUMS*' } | ForEach-Object {
  "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
}
$hashLines | Set-Content (Join-Path $dist 'SHA256SUMS')
Write-Host "Packaged $clean ($Arch) into $dist"
Get-ChildItem $dist -File | ForEach-Object { Write-Host ("  {0,-55} {1,8:N1} MB" -f $_.Name, ($_.Length / 1MB)) }
