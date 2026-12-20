# Copyright 2026 Tahsan Ahmed Rafat and contributors
# SPDX-License-Identifier: Apache-2.0
#
# Fails if a tracked source/data folder is missing its README.txt.
# Usage: ./scripts/check-readmes.ps1
$ErrorActionPreference = 'Stop'

# Folders that are intentionally README-free (build output, vendored deps).
$skip = @('node_modules', 'target', 'dist', '.git')

# GitHub shows .github/README.* on the repository page *instead of* the root
# README.md, so that one folder must not have a README.
$skipExact = @('.github')

$files = git ls-files
$dirs = $files | ForEach-Object { Split-Path -Parent $_ } | Where-Object { $_ -and $_ -ne '.' } | Sort-Object -Unique

$missing = @()
foreach ($dir in $dirs) {
    $parts = $dir -split '[\\/]'
    if ($parts | Where-Object { $skip -contains $_ }) { continue }
    if ($skipExact -contains ($dir -replace '\\', '/')) { continue }
    $readme = Join-Path $dir 'README.txt'
    if (-not (Test-Path $readme)) { $missing += $dir }
}

if ($missing.Count -gt 0) {
    Write-Host "Missing README.txt in:" -ForegroundColor Red
    $missing | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "All tracked folders have a README.txt."
