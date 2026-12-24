// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Everything that depends on the operating system sits behind a trait or a stand-in.
use crate::error::Res;

#[cfg(windows)]
mod snap;
#[cfg(windows)]
mod windows_spell;
#[cfg(windows)]
mod windows_voice;

/// A misspelt word as UTF-16 offsets into the checked text, the way the editor counts.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Slip {
    pub at: u32,
    pub len: u32,
}

pub trait Speller {
    fn languages(&self) -> Res<Vec<String>>;
    fn check(&self, lang: &str, texts: &[String]) -> Res<Vec<Vec<Slip>>>;
    fn suggest(&self, lang: &str, word: &str) -> Res<Vec<String>>;
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub language: String,
}
/// A word as it is spoken: when it starts, in milliseconds, and where it stands, in UTF-16 units.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Beat {
    pub ms: u32,
    pub at: u32,
    pub len: u32,
}
pub trait Reader {
    fn voices(&self) -> Res<Vec<Voice>>;
    /// WAV bytes and the moment of every word.
    fn speak(&self, voice: &str, rate: f64, text: &str) -> Res<(Vec<u8>, Vec<Beat>)>;
}

#[cfg(windows)]
pub fn speller() -> Box<dyn Speller> {
    Box::new(windows_spell::WindowsSpeller)
}
#[cfg(windows)]
pub fn reader() -> Box<dyn Reader> {
    Box::new(windows_voice::WindowsReader)
}

#[cfg(not(windows))]
mod absent {
    use super::*;
    use crate::error::AppError;
    pub struct Absent;
    impl Speller for Absent {
        fn languages(&self) -> Res<Vec<String>> {
            Ok(vec![])
        }
        fn check(&self, _: &str, t: &[String]) -> Res<Vec<Vec<Slip>>> {
            Ok(t.iter().map(|_| vec![]).collect())
        }
        fn suggest(&self, _: &str, _: &str) -> Res<Vec<String>> {
            Ok(vec![])
        }
    }
    impl Reader for Absent {
        fn voices(&self) -> Res<Vec<Voice>> {
            Ok(vec![])
        }
        fn speak(&self, _: &str, _: f64, _: &str) -> Res<(Vec<u8>, Vec<Beat>)> {
            Err(AppError::new(
                "voice",
                "Reading aloud works on Windows only so far.",
                "The rest of Quillstead does not need it.",
            ))
        }
    }
}
#[cfg(not(windows))]
pub fn speller() -> Box<dyn Speller> {
    Box::new(absent::Absent)
}
#[cfg(not(windows))]
pub fn reader() -> Box<dyn Reader> {
    Box::new(absent::Absent)
}

/// Offer the system's window layouts over the drawn maximise button.
#[cfg(windows)]
pub fn snap_button(w: &tauri::WebviewWindow) {
    use tauri::Emitter;
    if let Ok(h) = w.hwnd() {
        let app = w.clone();
        snap::attach(
            h.0 as isize,
            Box::new(move |on| {
                let _ = app.emit("maximise-hover", on);
            }),
        );
    }
}
#[cfg(not(windows))]
pub fn snap_button(_: &tauri::WebviewWindow) {}
