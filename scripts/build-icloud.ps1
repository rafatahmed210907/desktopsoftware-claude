# Copyright 2026 Tahsan Ahmed Rafat and contributors
# SPDX-License-Identifier: Apache-2.0
#
# Makes dist/icloud: the iCloud helper of the widgets with a Python of its own,
# so that nobody has to install one. The app looks for it in the folder
# "icloud" next to its program.
# Usage: ./scripts/build-icloud.ps1 [-Python <a python.exe with pip>]
param([string]$Python = 'python')
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$version = '3.13.17'
$root = Split-Path -Parent $PSScriptRoot
$from = Join-Path $root 'vendor/smooth/icloud'
$out = Join-Path $root 'dist/icloud'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
$scripts = Join-Path $out '.venv/Scripts'
$site = Join-Path $out '.venv/site-packages'
New-Item -ItemType Directory -Force $scripts, $site | Out-Null

$zip = Join-Path ([IO.Path]::GetTempPath()) "python-$version-embed-amd64.zip"
Invoke-WebRequest "https://www.python.org/ftp/python/$version/python-$version-embed-amd64.zip" -OutFile $zip -UseBasicParsing
Expand-Archive $zip $scripts -Force
Remove-Item $zip
if ((Get-AuthenticodeSignature (Join-Path $scripts 'python.exe')).Status -ne 'Valid') { throw 'The downloaded Python is not signed by its makers.' }
# Where it looks for modules: its library, the packages, and the helper.
Set-Content (Join-Path $scripts 'python313._pth') "python313.zip`n.`n..\site-packages`n..\.." -Encoding ascii

& $Python -m pip --disable-pip-version-check install -q --target $site --only-binary ':all:' --no-compile --python-version 3.13 -r (Join-Path $from 'requirements.txt')
if ($LASTEXITCODE -ne 0) { throw 'pip failed' }
if (Test-Path (Join-Path $site 'bin')) { Remove-Item (Join-Path $site 'bin') -Recurse -Force }

foreach ($name in 'bridge.py', 'desk.py', 'note_edit.py', 'slim.py', 'signin.py', 'signin.cmd', 'README.txt') { Copy-Item (Join-Path $from $name) $out }
& (Join-Path $scripts 'python.exe') -B -c 'import slim, bridge, signin; assert slim.SLIM'
if ($LASTEXITCODE -ne 0) { throw 'the helper does not start' }
$size = (Get-ChildItem $out -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("dist/icloud: {0:N0} MB" -f $size)
