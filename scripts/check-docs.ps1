# Copyright 2026 Tahsan Ahmed Rafat and contributors
# SPDX-License-Identifier: Apache-2.0
#
# Validates relative markdown links in tracked *.md files resolve to real files.
# External (http/https) links and pure anchors are ignored.
# Usage: ./scripts/check-docs.ps1
$ErrorActionPreference = 'Stop'

$files = git ls-files '*.md'
$broken = @()

foreach ($file in $files) {
    $dir = Split-Path -Parent $file
    if (-not $dir) { $dir = '.' }
    $content = Get-Content -Raw $file
    $matches = [regex]::Matches($content, '\]\((?<target>[^)\s]+)\)')
    foreach ($m in $matches) {
        $target = $m.Groups['target'].Value
        if ($target -match '^(https?:|mailto:|#)') { continue }
        $path = ($target -split '#')[0]
        if (-not $path) { continue }
        $resolved = Join-Path $dir $path
        if (-not (Test-Path $resolved)) {
            $broken += "$file -> $target"
        }
    }
}

if ($broken.Count -gt 0) {
    Write-Host "Broken relative links:" -ForegroundColor Red
    $broken | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "All relative markdown links resolve."
