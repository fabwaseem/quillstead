// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Automatic copies of a book, kept away from the book itself.
use super::project::{EXT, Project, now};
use crate::error::{AppError, Res};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub path: String,
    pub at: i64,
    pub size: u64,
    pub words: i64,
    /// Why it was made: open, timer, close, manual, restore.
    pub reason: String,
}

fn name(at: i64, words: i64, reason: &str) -> String {
    format!("{at}-{words}-{reason}.{EXT}")
}

fn parse(p: &Path) -> Option<Backup> {
    let stem = p.file_stem()?.to_str()?;
    if p.extension()? != EXT {
        return None;
    }
    let mut it = stem.splitn(3, '-');
    Some(Backup {
        at: it.next()?.parse().ok()?,
        words: it.next()?.parse().ok()?,
        reason: it.next()?.into(),
        size: p.metadata().ok()?.len(),
        path: p.to_string_lossy().into_owned(),
    })
}

pub fn list(dir: &Path) -> Vec<Backup> {
    let mut v: Vec<Backup> =
        std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| parse(&e.path())).collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.at));
    v
}

impl Project {
    /// Copy with SQLite's own backup, check the copy, then give it its name. A half-made
    /// copy can never be mistaken for a backup.
    pub fn backup(&self, dir: &Path, reason: &str) -> Res<Backup> {
        std::fs::create_dir_all(dir)?;
        for e in std::fs::read_dir(dir)?.flatten() {
            if e.path().extension().is_some_and(|x| x == "part") {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let at = now();
        let words: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(words),0) FROM nodes WHERE section='body' AND trashed IS NULL",
            [],
            |r| r.get(0),
        )?;
        let part = dir.join(format!("{at}.part"));
        copy_checked(&self.conn, &part)?;
        let done = dir.join(name(at, words, reason));
        std::fs::rename(&part, &done)?;
        self.set_meta("backed_up", &at)?;
        thin(dir);
        parse(&done).ok_or_else(|| AppError::internal("backup name"))
    }

    /// True when something was saved since the last backup.
    pub fn needs_backup(&self) -> Res<bool> {
        let last: i64 = self.meta("backed_up")?.unwrap_or(0);
        let changed: i64 = self.conn.query_row("SELECT COALESCE(MAX(modified),0) FROM nodes", [], |r| r.get(0))?;
        Ok(changed > last)
    }
}

pub fn copy_checked(from: &Connection, to: &Path) -> Res<()> {
    let mut out = Connection::open(to)?;
    out.pragma_update(None, "synchronous", "FULL")?;
    rusqlite::backup::Backup::new(from, &mut out)?.run_to_completion(500, std::time::Duration::ZERO, None)?;
    let ok: String = out.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    drop(out);
    if ok != "ok" {
        let _ = std::fs::remove_file(to);
        return Err(AppError::new(
            "corrupt",
            "The backup did not pass its check.",
            "Your book is unchanged. Try again, and check the drive if it keeps happening.",
        ));
    }
    std::fs::OpenOptions::new().write(true).open(to)?.sync_all()?;
    Ok(())
}

/// Keep the newest 20, then one a day for 30 days, then one a month for good.
fn thin(dir: &Path) {
    let day = 86_400_000;
    let (mut days, mut months) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    for (i, b) in list(dir).into_iter().enumerate() {
        let age = now() - b.at;
        let first_of_day = days.insert(b.at / day);
        let first_of_month = months.insert(b.at / (30 * day));
        if i >= 20 && !(age < 30 * day && first_of_day) && !first_of_month {
            let _ = std::fs::remove_file(&b.path);
        }
    }
}

/// Look inside a backup without changing it.
pub fn peek(path: &Path) -> Res<Vec<(String, i64)>> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut q = c.prepare("SELECT CASE WHEN title='' THEN 'Untitled' ELSE title END,(WITH RECURSIVE t(id) AS (SELECT n.id UNION SELECT k.id FROM nodes k JOIN t ON k.parent=t.id WHERE k.trashed IS NULL) SELECT SUM(words) FROM nodes WHERE id IN t) FROM nodes n WHERE kind='chapter' AND trashed IS NULL ORDER BY (SELECT pos FROM nodes WHERE id=n.parent),pos")?;
    Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}

/// Put a backup in the book's place. What was there is kept beside the backups first.
pub fn restore(backup: &Path, book: &Path, dir: &Path) -> Res<PathBuf> {
    // Never replace anything with a file that cannot be opened.
    drop(Project::open(backup)?);
    let kept = dir.join(name(now(), 0, if Project::open(book).is_ok() { "replaced" } else { "damaged" }));
    std::fs::create_dir_all(dir)?;
    if book.exists() {
        std::fs::copy(book, &kept)?;
        std::fs::OpenOptions::new().write(true).open(&kept)?.sync_all()?;
    }
    let part = book.with_extension("restoring");
    std::fs::copy(backup, &part)?;
    std::fs::OpenOptions::new().write(true).open(&part)?.sync_all()?;
    // A leftover journal belongs to the old file and must not be played into the new one.
    let journal = PathBuf::from(format!("{}-journal", book.display()));
    if journal.exists() {
        std::fs::remove_file(&journal)?;
    }
    std::fs::rename(&part, book)?;
    Ok(kept)
}
