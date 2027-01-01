# Builds the edition for the Microsoft Store from nothing and packs it:
# dist/store/desktop-utility-widgets-<version>-<arch>.msix. See docs/microsoft-store.md.
#
# The Store signs the package itself, so it leaves here unsigned. The three
# names in crates/app/msix/identity.json come from Partner Center, "Product
# identity"; without them the package is only good for looking at.
#
# -Arch x86 or arm64 makes it for another processor; the Store takes one file for
# each and gives everybody the right one. -PackOnly packs what was built before.
#
# To try a newer build over one that is installed: another -Out folder and a higher
# -Revision. The Store takes only revision 0.
param(
  [ValidateSet('x64', 'x86', 'arm64')][string]$Arch = 'x64',
  [switch]$PackOnly,
  [string]$Out = 'dist/store',
  [ValidateRange(0, 99)][int]$Revision = 0
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "The Store takes no version like $version" }
$before = $env:UTILITY_EDITION, $env:TAURI_CONFIG
$target = @{ x64 = $null; x86 = 'i686-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
$forArch = if ($target) { @('--target', $target) } else { @() }
$built = if ($target) { "$target/release" } else { 'release' }

function Invoke-Step([scriptblock]$step) {
  & $step
  if ($LASTEXITCODE -ne 0) { throw "Failed with ${LASTEXITCODE}: $step" }
}

$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$tools = Get-ChildItem $kits -Directory -Filter '10.*' -ErrorAction SilentlyContinue |
  Sort-Object { [version]$_.Name } -Descending | ForEach-Object { Join-Path $_.FullName 'x64' } |
  Where-Object { (Test-Path (Join-Path $_ 'makeappx.exe')) -and (Test-Path (Join-Path $_ 'makepri.exe')) } |
  Select-Object -First 1
if (-not $tools) { throw "The Windows SDK is missing: no makeappx.exe and makepri.exe in $kits" }

if (-not $PackOnly) {
  try {
    # Read by crates/core-model, the build scripts and vendor/smooth.
    $env:UTILITY_EDITION = 'store'
    $env:TAURI_CONFIG = Get-Content crates/app/tauri.store.json -Raw

    Push-Location frontend
    try { Invoke-Step { npm run build:store } } finally { Pop-Location }
    Copy-Item crates/app/icons-store/app-icon.png, crates/app/icons-store/favicon.png frontend/dist -Force
    # Pictures for browser tests only.
    if (Test-Path frontend/dist/widget-preview) { Remove-Item frontend/dist/widget-preview -Recurse -Force }

    Push-Location vendor/smooth
    try { Invoke-Step { cargo build --release --locked @forArch -p smooth-shell } } finally { Pop-Location }
    Invoke-Step { cargo build --release --locked @forArch --features custom-protocol }
  } finally {
    $env:UTILITY_EDITION, $env:TAURI_CONFIG = $before
  }
}

# -- What goes in ------------------------------------------------------------
$folder = Join-Path $root $Out
$stage = Join-Path $folder "package-$Arch"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
$programs = @{
  'windows-all-in-one-utility.exe' = "target/$built/windows-all-in-one-utility.exe"
  'utility-widgets.exe'            = "vendor/smooth/target/$built/smooth.exe"
}
foreach ($name in $programs.Keys) {
  $file = Join-Path $root $programs[$name]
  $edition = (Get-Item $file).VersionInfo.ProductName
  if ($edition -ne 'Desktop Utility & Widgets') { throw "$file is not from the Store edition but '$edition'." }
  Copy-Item $file (Join-Path $stage $name)
}
Copy-Item LICENSE (Join-Path $stage 'LICENSE.txt')
Copy-Item THIRD_PARTY_NOTICES.md (Join-Path $stage 'THIRD-PARTY-NOTICES.txt')
Copy-Item vendor/smooth/LICENSE (Join-Path $stage 'WIDGETS-LICENSE.txt')
Copy-Item vendor/smooth/README.txt (Join-Path $stage 'WIDGETS-README.txt')
Copy-Item crates/app/msix/Assets (Join-Path $stage 'Assets') -Recurse -Exclude README.txt

# -- Its manifest ------------------------------------------------------------
$identity = Get-Content crates/app/msix/identity.json -Raw | ConvertFrom-Json
$real = $identity.name -and $identity.publisher -and $identity.publisherName
$words = @{
  NAME           = $(if ($real) { $identity.name } else { 'Test.DesktopUtilityWidgets' })
  PUBLISHER      = $(if ($real) { $identity.publisher } else { 'CN=Test' })
  PUBLISHER_NAME = $(if ($real) { $identity.publisherName } else { 'Test' })
  VERSION        = "$version.$Revision"
  ARCH           = $Arch
}
$manifest = Get-Content crates/app/msix/AppxManifest.xml -Raw -Encoding UTF8
foreach ($word in $words.Keys) {
  $manifest = $manifest.Replace("{{$word}}", [Security.SecurityElement]::Escape($words[$word]))
}
[IO.File]::WriteAllText((Join-Path $stage 'AppxManifest.xml'), $manifest)

# -- The list of its pictures, one for each size -----------------------------
$config = Join-Path $folder "priconfig-$Arch.xml"
Invoke-Step { & "$tools\makepri.exe" createconfig /cf $config /dq en-US /o | Out-Null }
# Otherwise the sharper pictures would go into packages of their own.
$lines = Get-Content $config | Where-Object { $_ -notmatch 'autoResourcePackage' }
[IO.File]::WriteAllLines($config, $lines)
Invoke-Step { & "$tools\makepri.exe" new /pr $stage /cf $config /mn "$stage\AppxManifest.xml" /of "$stage\resources.pri" /o | Out-Null }

$package = Join-Path $folder "desktop-utility-widgets-$version-$Arch.msix"
Invoke-Step { & "$tools\makeappx.exe" pack /d $stage /p $package /h SHA256 /o | Out-Null }
if (-not $real) { Write-Warning 'identity.json is empty: this package is for testing only, the Store refuses it.' }
Get-Item $package | Select-Object FullName, Length
