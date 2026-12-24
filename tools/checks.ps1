# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
# Every static check and unit test, the web half beside the Rust half. Stops this folder's app first, because Windows locks its files.
$root = Split-Path $PSScriptRoot
Get-CimInstance Win32_Process -Filter "Name='quillstead.exe'" | Where-Object { $_.ExecutablePath -like (Join-Path $root 'src-tauri\target\*') } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
$web = Start-Job { Set-Location $using:root; npx tsc --noEmit 2>&1; "tsc $LASTEXITCODE"; npx biome check . 2>&1 | Select-Object -Last 25; "biome $LASTEXITCODE"; npx vitest run 2>&1 | Select-Object -Last 12; "vitest $LASTEXITCODE" }
Push-Location (Join-Path $root 'src-tauri')
cargo fmt --check; "rustfmt $LASTEXITCODE"
cargo clippy --all-targets --message-format short -- -D warnings 2>&1 | Select-Object -Last 40; "clippy $LASTEXITCODE"
cargo build --example crash_writer 2>&1 | Select-Object -Last 2
cargo test 2>&1 | Select-String 'test result|FAILED|panicked|^error|kills'; "cargo test $LASTEXITCODE"
Pop-Location
Receive-Job $web -Wait -AutoRemoveJob
