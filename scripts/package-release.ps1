# Packages the built release binary into a portable zip and an NSIS installer.
# Requires: cargo build --release --features custom-protocol, frontend built, NSIS on PATH.
param([Parameter(Mandatory = $true)][string]$Version)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target/release/windows-all-in-one-utility.exe'
if (-not (Test-Path $exe)) { throw "Build the release binary first: $exe" }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Get-ChildItem $dist -File -ErrorAction SilentlyContinue | Remove-Item -Force
$cleanVersion = $Version.TrimStart('v')
$portableName = "windows-all-in-one-utility-$cleanVersion-portable"

$stage = Join-Path $dist $portableName
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item $exe (Join-Path $stage "$portableName.exe")
"Portable build $Version`nDo not modify files in this folder." | Set-Content (Join-Path $stage 'README.txt')
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath (Join-Path $dist "$portableName.zip") -Force
Remove-Item $stage -Recurse -Force

$nsi = Join-Path $dist 'installer.nsi'
@"
OutFile "$dist\windows-all-in-one-utility-$cleanVersion-setup.exe"
InstallDir `$LOCALAPPDATA\WindowsAllInOneUtility
RequestExecutionLevel user
SilentInstall silent
Section "Install"
  SetOutPath `$INSTDIR
  File "$exe"
SectionEnd
Section "Uninstall"
  Delete `$INSTDIR\windows-all-in-one-utility.exe
SectionEnd
"@ | Set-Content $nsi

$makensis = Get-Command makensis -ErrorAction SilentlyContinue
if ($makensis) {
  & $makensis.Source $nsi
  if ($LASTEXITCODE -ne 0) { throw "makensis failed with $LASTEXITCODE" }
} else {
  Write-Warning 'makensis not found on PATH; skipping installer.'
}

$hashLines = Get-ChildItem $dist -File | Where-Object { $_.Name -notlike 'SHA256SUMS*' -and $_.Name -ne 'installer.nsi' } | ForEach-Object {
  "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
}
$hashLines | Set-Content (Join-Path $dist 'SHA256SUMS')
Write-Host "Packaged $Version into $dist"
