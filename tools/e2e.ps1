# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
# End-to-end tests against the real development app with a clean data folder.
# Needs the page server on 1444 (npm run dev), Java for EPUBCheck, and Python with Pillow for the fixtures.
$root = Split-Path $PSScriptRoot
$env:QUILLSTEAD_DATA_DIR = Join-Path $root '.fixtures\e2e-data'
Get-CimInstance Win32_Process -Filter "Name='quillstead.exe'" | Where-Object { $_.ExecutablePath -like (Join-Path $root 'src-tauri\target\*') } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Sleep -Milliseconds 700
if (Test-Path $env:QUILLSTEAD_DATA_DIR) { Remove-Item -Recurse -Force $env:QUILLSTEAD_DATA_DIR }
Push-Location $root
if (Test-Path .fixtures\e2e) { Remove-Item -Recurse -Force .fixtures\e2e }
[void](New-Item -ItemType Directory .fixtures\e2e)
if (-not (Test-Path .fixtures\import\cover.jpg)) { python tools/make_fixtures.py .fixtures/import }
& (Join-Path $PSScriptRoot 'restart.ps1') -NoBuild
if ($LASTEXITCODE) { Pop-Location; exit 1 }
Start-Sleep 2
node node_modules/@playwright/test/cli.js test $args
$code = $LASTEXITCODE
Pop-Location
exit $code
