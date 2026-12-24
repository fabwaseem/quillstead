// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Preferences, and everything about the program itself.
use super::{App, State, checked};
use crate::db::app::Recent;
use crate::error::{AppError, Res};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    pub settings: BTreeMap<String, String>,
    pub recents: Vec<Recent>,
    pub data_dir: String,
    pub books_dir: String,
    pub version: &'static str,
    pub waiting: Vec<String>,
}

#[tauri::command(async)]
pub fn boot(app: State) -> Res<Boot> {
    Ok(Boot {
        settings: app.db.all()?,
        recents: app.db.recents()?,
        data_dir: app.data_dir.to_string_lossy().into_owned(),
        books_dir: app.books_dir.to_string_lossy().into_owned(),
        version: env!("CARGO_PKG_VERSION"),
        waiting: std::mem::take(&mut *app.waiting.lock().unwrap_or_else(|e| e.into_inner())),
    })
}

#[tauri::command(async)]
pub fn setting_set(app: State, key: String, value: Option<String>) -> Res<()> {
    if key.len() > 60 || value.as_ref().is_some_and(|v| v.len() > 20_000) {
        return Err(AppError::internal("setting refused"));
    }
    if key == "backupFolder"
        && let Some(v) = value.as_deref().filter(|v| !v.is_empty())
        && !checked(v)?.is_dir()
    {
        return Err(AppError::new("folder", "That folder is not there.", "Choose another one."));
    }
    app.db.set(&key, value.as_deref())
}

#[tauri::command(async)]
pub fn show_in_folder(path: String) -> Res<()> {
    let p = checked(&path)?;
    tauri_plugin_opener::reveal_item_in_dir(&p).map_err(|e| {
        tracing::warn!(%e, "reveal");
        AppError::new("reveal", "That folder could not be shown.", "It may have been moved.")
    })
}
/// Opens a file this program just made, in the program this computer uses for it.
#[tauri::command(async)]
pub fn open_made(app: State, path: String) -> Res<()> {
    let p = checked(&path)?;
    if app.db.get("lastExport")?.as_deref() != Some(path.as_str()) {
        return Err(AppError::internal("not a file made here"));
    }
    tauri_plugin_opener::open_path(&p, None::<&str>).map_err(|_| {
        AppError::new(
            "open",
            "No program on this computer opens that kind of file.",
            "Install one, or send the file to another device.",
        )
    })
}
#[tauri::command(async)]
pub fn open_link(app: State, which: String) -> Res<()> {
    let url = match which.as_str() {
        "maker" => "https://fabwaseem.com/",
        "source" => "https://github.com/fabwaseem/quillstead",
        // These two come with the program, so they can be read without a network.
        "licence" | "notices" => {
            let p = app.resource_dir.join("licences").join(if which == "licence" {
                "LICENSE.txt"
            } else {
                "THIRD-PARTY.txt"
            });
            return tauri_plugin_opener::open_path(&p, None::<&str>).map_err(|_| {
                AppError::new("open", "That text could not be opened.", format!("It is in {}.", p.display()))
            });
        }
        _ => return Err(AppError::internal("unknown link")),
    };
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(AppError::internal)
}

/// Everything this program stores, in one folder of files other programs can read.
#[tauri::command(async)]
pub fn export_data(app: State, folder: String) -> Res<String> {
    let to = checked(&folder)?.join(format!("Quillstead export {}", chrono::Local::now().format("%Y-%m-%d %H.%M.%S")));
    std::fs::create_dir_all(&to)?;
    std::fs::write(to.join("settings.json"), serde_json::to_string_pretty(&app.db.all()?)?)?;
    for r in app.db.recents()?.iter().filter(|r| !r.missing) {
        export_book(&app, r, &to)?;
    }
    Ok(to.to_string_lossy().into_owned())
}

fn export_book(app: &App, r: &Recent, to: &std::path::Path) -> Res<()> {
    let name = super::file_name(&r.title);
    let mut dir = to.join(&name);
    let mut i = 2;
    while dir.exists() {
        dir = to.join(format!("{name} {i}"));
        i += 1;
    }
    std::fs::create_dir_all(&dir)?;
    let write = |p: &crate::db::project::Project| -> Res<()> {
        crate::db::backup::copy_checked(&p.conn, &dir.join(format!("{name}.{}", crate::db::project::EXT)))?;
        let book = crate::core::manuscript::gather(p, false)?;
        std::fs::write(dir.join(format!("{name}.md")), crate::core::out_text::markdown(&book))?;
        let j =
            serde_json::json!({ "book": p.book()?, "nodes": p.nodes()?, "cast": p.entities()?, "links": p.links()? });
        std::fs::write(dir.join("notes and cast.json"), serde_json::to_string_pretty(&j)?)?;
        Ok(())
    };
    let slot = app.lock();
    match slot.as_ref().filter(|p| p.path == std::path::Path::new(&r.path)) {
        Some(p) => write(p),
        None => match crate::db::project::Project::open(std::path::Path::new(&r.path)) {
            Ok(p) => write(&p),
            Err(e) => Ok(std::fs::write(dir.join("could not read this book.txt"), format!("{}\n{e}", r.path))?),
        },
    }
}
