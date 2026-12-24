// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Opening, creating, closing and protecting whole books.
use super::{App, State, checked, file_name};
use crate::db::app::Recent;
use crate::db::backup::{self, Backup};
use crate::db::project::{Book, Day, EXT, Entity, Link, Node, Project, now, writing_day};
use crate::db::structure::{Piece, default_matter};
use crate::db::undo::Patch;
use crate::error::{AppError, Res};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub path: String,
    pub uid: String,
    pub book: Book,
    pub nodes: Vec<Node>,
    pub entities: Vec<Entity>,
    pub links: Vec<Link>,
    pub goals: Value,
    pub design: Value,
    pub words: Vec<String>,
    pub view: Value,
    pub has_cover: bool,
    pub today: Day,
    pub patch: Patch,
    /// Scenes saved outside the book because its drive was gone.
    pub recovery: Vec<Recovery>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recovery {
    pub file: String,
    pub node: i64,
    pub at: i64,
    pub words: i64,
    pub title: String,
}

fn opened(app: &App, p: &Project) -> Res<Opened> {
    let uid = p.uid()?;
    let nodes = p.nodes()?;
    let recovery = read_recovery(app, &uid)
        .into_iter()
        .map(|(file, node, at, words)| Recovery {
            title: nodes.iter().find(|n| n.id == node).map(|n| n.title.clone()).unwrap_or_default(),
            file,
            node,
            at,
            words,
        })
        .collect();
    Ok(Opened {
        path: p.path.to_string_lossy().into_owned(),
        uid,
        book: p.book()?,
        nodes,
        entities: p.entities()?,
        links: p.links()?,
        goals: p.meta("goals")?.unwrap_or(Value::Null),
        design: p.meta("design")?.unwrap_or(Value::Null),
        words: p.meta("words")?.unwrap_or_default(),
        view: p.meta("view")?.unwrap_or(Value::Null),
        has_cover: p.cover()?.is_some(),
        today: p.today()?,
        patch: p.undo_labels(),
        recovery,
    })
}

fn remember(app: &App, p: &Project) -> Res<()> {
    let b = p.book()?;
    let words = p.nodes()?.iter().filter(|n| n.section == "body" && n.trashed.is_none()).map(|n| n.words).sum();
    app.db.remember(&Recent {
        path: p.path.to_string_lossy().into_owned(),
        uid: p.uid()?,
        title: b.title,
        author: b.author,
        words,
        opened: now(),
        sample: b.sample,
        missing: false,
    })
}

/// Put the open book away: back it up if it changed, and note its size for the shelf.
pub fn put_away(app: &App) -> Res<()> {
    let mut slot = app.lock();
    if let Some(p) = slot.as_ref() {
        if p.needs_backup().unwrap_or(true)
            && let Err(e) = p.backup(&app.backups_of(&p.uid()?), "close")
        {
            tracing::error!(%e, "backup on close");
        }
        let _ = remember(app, p);
    }
    *slot = None;
    Ok(())
}

fn install(app: &App, p: Project) -> Res<Opened> {
    // A copy from before today's work, so the worst case is one evening.
    if p.needs_backup()?
        && let Err(e) = p.backup(&app.backups_of(&p.uid()?), "open")
    {
        tracing::error!(%e, "backup on open");
    }
    remember(app, &p)?;
    let o = opened(app, &p)?;
    *app.lock() = Some(p);
    app.press.forget();
    Ok(o)
}

#[tauri::command(async)]
pub fn book_open(app: State, path: String) -> Res<Opened> {
    let path = checked(&path)?;
    let same = app.lock().as_ref().is_some_and(|p| p.path == path);
    if same {
        return app.with(|p| opened(&app, p));
    }
    // Open the new one first: if it fails, the current book stays open.
    let p = Project::open(&path)?;
    put_away(&app)?;
    install(&app, p)
}

#[tauri::command(async)]
pub fn book_close(app: State) -> Res<()> {
    put_away(&app)
}

/// A free name in the books folder.
pub fn free_path(dir: &Path, title: &str) -> PathBuf {
    let base = file_name(title);
    (1..)
        .map(|i| dir.join(if i == 1 { format!("{base}.{EXT}") } else { format!("{base} {i}.{EXT}") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{base}.{EXT}")))
}

#[tauri::command(async)]
pub fn book_create(app: State, title: String, author: String, path: Option<String>) -> Res<Opened> {
    let title = title.trim().to_string();
    let path = match path {
        Some(p) => checked(&p)?.with_extension(EXT),
        None => free_path(&app.books_dir, &title),
    };
    let book = Book {
        title: if title.is_empty() { "Untitled book".into() } else { title },
        author: author.trim().into(),
        language: "en-GB".into(),
        year: writing_day(now()).chars().take(4).collect(),
        ..Default::default()
    };
    let mut p = Project::create(&path, &book)?;
    let mut pieces = default_matter();
    let mut ch = Piece::new("body", "chapter", "");
    ch.kids.push(Piece::new("body", "scene", ""));
    pieces.insert(4, ch);
    p.fill(&pieces)?;
    put_away(&app)?;
    install(&app, p)
}

#[tauri::command(async)]
pub fn book_sample(app: State) -> Res<Opened> {
    let known = app.db.recents()?.into_iter().find(|r| r.sample && !r.missing);
    let p = match known {
        Some(r) => Project::open(Path::new(&r.path))?,
        None => crate::engine::sample::create(
            &app.resource_dir.join("sample.json"),
            &free_path(&app.books_dir, "The Secret Garden (sample)"),
        )?,
    };
    put_away(&app)?;
    install(&app, p)
}

#[tauri::command(async)]
pub fn recents(app: State) -> Res<Vec<Recent>> {
    app.db.recents()
}
#[tauri::command(async)]
pub fn forget_recent(app: State, path: String) -> Res<()> {
    app.db.forget(&path)
}

const META: [&str; 5] = ["book", "goals", "design", "words", "view"];

#[tauri::command(async)]
pub fn meta_set(app: State, key: String, value: Value) -> Res<()> {
    if !META.contains(&key.as_str()) {
        return Err(AppError::internal("unknown setting"));
    }
    app.with(|p| {
        if key == "book" {
            let mut b: Book = serde_json::from_value(value)?;
            b.sample = p.book()?.sample;
            return p.set_meta("book", &b);
        }
        p.set_meta(&key, &value)
    })
}

// Backups

#[tauri::command(async)]
pub fn backups(app: State) -> Res<Vec<Backup>> {
    let uid = app.with(|p| p.uid())?;
    Ok(backup::list(&app.backups_of(&uid)))
}

#[tauri::command(async)]
pub fn backup_now(app: State, reason: String) -> Res<Option<Backup>> {
    let reason = if reason == "timer" { "timer" } else { "manual" };
    app.with(|p| {
        if reason == "timer" && !p.needs_backup()? {
            return Ok(None);
        }
        let b = p.backup(&app.backups_of(&p.uid()?), reason)?;
        // A second copy on another drive, if the writer chose a folder for it.
        if let Some(dir) = app.db.get("backupFolder")?.filter(|d| !d.is_empty()) {
            let to = Path::new(&dir).join(format!("{} (backup).{EXT}", file_name(&p.book()?.title)));
            let part = to.with_extension("part");
            std::fs::copy(&b.path, &part).and_then(|_| std::fs::rename(&part, &to)).map_err(|e| {
                tracing::error!(%e, "second backup");
                AppError::new(
                    "second_backup",
                    "The backup was made, but the copy in your second folder failed.",
                    "Check that the folder in Settings, Backups is still there.",
                )
            })?;
        }
        Ok(Some(b))
    })
}

fn known_backup(app: &App, uid: &str, path: &str) -> Res<PathBuf> {
    let p = checked(path)?;
    if p.parent() != Some(app.backups_of(uid).as_path()) {
        return Err(AppError::internal("not a backup of this book"));
    }
    Ok(p)
}

#[tauri::command(async)]
pub fn backup_peek(app: State, uid: String, path: String) -> Res<Vec<(String, i64)>> {
    backup::peek(&known_backup(&app, &uid, &path)?)
}

/// Backups of a book that will not open, for the shelf.
#[tauri::command(async)]
pub fn backups_of(app: State, uid: String) -> Res<Vec<Backup>> {
    if !uid.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::internal("bad id"));
    }
    Ok(backup::list(&app.backups_of(&uid)))
}

#[tauri::command(async)]
pub fn backup_restore(app: State, uid: String, path: String, book: String) -> Res<Opened> {
    let from = known_backup(&app, &uid, &path)?;
    let book = checked(&book)?;
    let mut slot = app.lock();
    if slot.as_ref().is_some_and(|p| p.path == book) {
        *slot = None;
    }
    drop(slot);
    backup::restore(&from, &book, &app.backups_of(&uid))?;
    let p = Project::open(&book)?;
    p.set_meta("backed_up", &now())?;
    install(&app, p)
}

// Text saved outside the book when the book file could not be written.

fn read_recovery(app: &App, uid: &str) -> Vec<(String, i64, i64, i64)> {
    let mut v = vec![];
    for e in std::fs::read_dir(app.recovery_dir()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(&format!("{uid}-")).and_then(|r| r.strip_suffix(".json")) else { continue };
        let Some(blocks) = std::fs::read_to_string(e.path()).ok().and_then(|s| crate::core::doc::parse(&s)) else {
            continue;
        };
        let at = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        v.push((
            name.clone(),
            rest.parse().unwrap_or(0),
            at,
            crate::core::doc::count_words(&crate::core::doc::plain(&blocks)),
        ));
    }
    v
}

#[tauri::command(async)]
pub fn recovery_write(app: State, uid: String, id: i64, doc: String) -> Res<String> {
    if !uid.chars().all(|c| c.is_ascii_alphanumeric()) || crate::core::doc::parse(&doc).is_none() {
        return Err(AppError::internal("bad recovery text"));
    }
    use std::io::Write;
    std::fs::create_dir_all(app.recovery_dir())?;
    let to = app.recovery_dir().join(format!("{uid}-{id}.json"));
    let part = to.with_extension("part");
    let mut f = std::fs::File::create(&part)?;
    f.write_all(doc.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&part, &to)?;
    Ok(to.to_string_lossy().into_owned())
}

/// Put recovered text back (as a new version of its scene) or drop it.
#[tauri::command(async)]
pub fn recovery_use(app: State, file: String, keep: bool) -> Res<Option<Patch>> {
    if file.contains(['/', '\\', ':']) {
        return Err(AppError::internal("bad recovery name"));
    }
    let path = app.recovery_dir().join(&file);
    let patch = if keep {
        let doc = std::fs::read_to_string(&path)?;
        Some(app.with(|p| {
            let id: i64 = file
                .strip_prefix(&format!("{}-", p.uid()?))
                .and_then(|r| r.strip_suffix(".json"))
                .and_then(|r| r.parse().ok())
                .ok_or_else(|| AppError::internal("recovery of another book"))?;
            p.set_docs("Recover text", "Before recovery", &[(id, doc)])
        })?)
    } else {
        None
    };
    std::fs::remove_file(&path)?;
    Ok(patch)
}

#[tauri::command(async)]
pub fn recovery_clear(app: State, uid: String, id: i64) -> Res<()> {
    if uid.chars().all(|c| c.is_ascii_alphanumeric()) {
        let _ = std::fs::remove_file(app.recovery_dir().join(format!("{uid}-{id}.json")));
    }
    Ok(())
}
