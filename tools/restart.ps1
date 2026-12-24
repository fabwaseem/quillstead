# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
# Rebuild and restart the development app with its own data folder and test port.
# Stops only the copy built in this folder. -Release drives the release program instead.
param([switch]$Release, [switch]$NoBuild)
$root = Split-Path $PSScriptRoot
$kind = if ($Release) { 'release' } else { 'debug' }
$exe = Join-Path $root "src-tauri\target\$kind\quillstead.exe"
Get-CimInstance Win32_Process -Filter "Name='quillstead.exe'" | Where-Object { $_.ExecutablePath -like (Join-Path $root 'src-tauri\target\*') } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Sleep -Milliseconds 500
if (-not $Release -and -not $NoBuild) {
  Push-Location (Join-Path $root 'src-tauri')
  cargo build --message-format short 2>&1 | Select-Object -Last 30 | Out-String -Width 220
  $ok = $LASTEXITCODE -eq 0
  Pop-Location
  if (-not $ok) { exit 1 }
}
if (-not $env:QUILLSTEAD_DATA_DIR) { $env:QUILLSTEAD_DATA_DIR = Join-Path $root '.fixtures\app' }
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root '.fixtures\webview'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9344 --disable-features=CalculateNativeWinOcclusion'
Start-Process $exe
for ($i = 0; $i -lt 60; $i++) { try { Invoke-RestMethod http://127.0.0.1:9344/json/version | Out-Null; 'ready'; exit 0 } catch { Start-Sleep -Milliseconds 250 } }
'no answer on 9344'; exit 1
