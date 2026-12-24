// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Import.
use super::books::{self, Opened};
use super::{State, checked};
use crate::core::bring::{Outline, outline};
use crate::db::project::{Book, Project, now, writing_day};
use crate::db::structure::{Piece, default_matter};
use crate::db::undo::Patch;
use crate::engine::import::{self, Options};
use crate::error::Res;
use serde::Serialize;

#[derive(Serialize)]
pub struct Preview {
    pub title: String,
    pub author: String,
    pub outline: Vec<Outline>,
    pub words: i64,
    pub warnings: Vec<String>,
}

#[tauri::command(async)]
pub fn import_read(path: String, options: Options) -> Res<Preview> {
    let b = import::read(&checked(&path)?, &options)?;
    let mut o = vec![];
    outline(&b.pieces, 0, &mut o);
    Ok(Preview {
        title: b.title,
        author: b.author,
        words: b.pieces.iter().filter(|p| p.section == "body").map(Piece::words).sum(),
        outline: o,
        warnings: b.warnings,
    })
}

#[tauri::command(async)]
pub fn import_new(app: State, path: String, options: Options, title: String, author: String) -> Res<Opened> {
    let b = import::read(&checked(&path)?, &options)?;
    let title = if title.trim().is_empty() { b.title } else { title.trim().into() };
    let book = Book {
        title: title.clone(),
        author,
        language: "en-GB".into(),
        year: writing_day(now()).chars().take(4).collect(),
        ..Default::default()
    };
    let to = books::free_path(&app.books_dir, &title);
    let made = (|| {
        let mut p = Project::create(&to, &book)?;
        let mut all = default_matter();
        all.splice(4..4, b.pieces);
        p.fill(&all)
    })();
    if let Err(e) = made {
        let _ = std::fs::remove_file(&to);
        return Err(e);
    }
    books::book_open(app, to.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn import_here(app: State, path: String, options: Options) -> Res<Patch> {
    let b = import::read(&checked(&path)?, &options)?;
    app.with(|p| p.bring_in(&b.pieces))
}
