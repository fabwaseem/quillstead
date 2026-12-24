// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Reading aloud with the voices of this computer.
use crate::error::Res;
use crate::platform::{self, Voice};
use tauri::ipc::Response;

#[tauri::command(async)]
pub fn voices() -> Res<Vec<Voice>> {
    platform::reader().voices()
}

/// Four bytes of length, the word times as JSON, then the WAV.
#[tauri::command(async)]
pub fn speak(voice: String, rate: f64, text: String) -> Res<Response> {
    let text: String = text.chars().take(4000).collect();
    let (wav, beats) = platform::reader().speak(&voice, rate, &text)?;
    let head = serde_json::to_vec(&beats)?;
    let mut out = Vec::with_capacity(4 + head.len() + wav.len());
    out.extend((head.len() as u32).to_le_bytes());
    out.extend(head);
    out.extend(wav);
    Ok(Response::new(out))
}
