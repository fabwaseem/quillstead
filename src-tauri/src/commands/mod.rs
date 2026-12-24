// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! What the interface may ask for. Each command checks its input, does one thing and returns.
pub mod books;
pub mod cast;
pub mod checks;
pub mod continuity;
pub mod files;
pub mod making;
pub mod returned;
pub mod scenes;
pub mod settings;
pub mod voice;

use crate::db::app::AppDb;
use crate::db::project::Project;
use crate::error::{AppError, Res};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct App {
    pub db: AppDb,
    pub data_dir: PathBuf,
    pub resource_dir: PathBuf,
    /// Where new books go.
    pub books_dir: PathBuf,
    pub open: Mutex<Option<Project>>,
    /// Files the program was started with.
    pub waiting: Mutex<Vec<String>>,
    pub press: crate::engine::press::Press,
    pub stops: Mutex<HashMap<u32, Arc<AtomicBool>>>,
}

pub type State<'a> = tauri::State<'a, Arc<App>>;

impl App {
    pub fn lock(&self) -> MutexGuard<'_, Option<Project>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn with<T>(&self, f: impl FnOnce(&mut Project) -> Res<T>) -> Res<T> {
        f(self.lock().as_mut().ok_or_else(AppError::no_project)?)
    }
    pub fn backups_of(&self, uid: &str) -> PathBuf {
        self.data_dir.join("backups").join(uid)
    }
    pub fn recovery_dir(&self) -> PathBuf {
        self.data_dir.join("recovery")
    }
    pub fn stop_flag(&self, job: u32) -> Arc<AtomicBool> {
        let f = Arc::new(AtomicBool::new(false));
        self.stops.lock().unwrap_or_else(|e| e.into_inner()).insert(job, f.clone());
        f
    }
}

/// A path the interface sends must be a full local path without tricks.
pub fn checked(path: &str) -> Res<PathBuf> {
    let p = Path::new(path);
    if !p.is_absolute()
        || p.components().any(|c| matches!(c, std::path::Component::ParentDir))
        || path.chars().any(char::is_control)
    {
        return Err(AppError::new("path", "That file name cannot be used.", "Choose the file with the file picker."));
    }
    Ok(p.to_path_buf())
}

/// A title turned into a file name every system accepts.
pub fn file_name(title: &str) -> String {
    let s: String = title.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    let s = s.trim_matches(['.', ' ']).to_string();
    let stem = s.split('.').next().unwrap_or("").to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    match (s.is_empty(), reserved) {
        (true, _) => "Untitled book".into(),
        (_, true) => format!("{s} book"),
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_paths() {
        assert_eq!(file_name("  Who? What: \"Where\" "), "Who What Where");
        assert_eq!(file_name("..."), "Untitled book");
        assert_eq!(file_name("con"), "con book");
        assert!(checked("relative.docx").is_err());
        assert!(checked(if cfg!(windows) { r"C:\a\..\b.docx" } else { "/a/../b.docx" }).is_err());
        assert!(checked(if cfg!(windows) { r"C:\a\b.docx" } else { "/a/b.docx" }).is_ok());
    }
}
