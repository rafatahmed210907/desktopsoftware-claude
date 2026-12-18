# Writes the CHANGELOG.md section for one version to a file, for the GitHub
# release body (the in-app update prompt shows these notes).
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [Parameter(Mandatory = $true)][string]$OutFile
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$clean = $Version.TrimStart('v')
$lines = Get-Content (Join-Path $root 'CHANGELOG.md')
$start = -1
for ($i = 0; $i -lt $lines.Count; $i++) {
  if ($lines[$i] -match "^## \[$([regex]::Escape($clean))\]") { $start = $i + 1; break }
}
if ($start -lt 0) { throw "CHANGELOG.md has no section for $clean" }
$end = $lines.Count
for ($i = $start; $i -lt $lines.Count; $i++) {
  if ($lines[$i] -match '^## \[') { $end = $i; break }
}
($lines[$start..($end - 1)] -join "`n").Trim() | Set-Content $OutFile -Encoding utf8
Write-Host "Release notes for $clean written to $OutFile"
