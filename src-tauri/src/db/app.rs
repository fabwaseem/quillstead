// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! What this computer remembers: recent books and preferences.
use crate::error::Res;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

pub struct AppDb(Mutex<Connection>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recent {
    pub path: String,
    pub uid: String,
    pub title: String,
    pub author: String,
    pub words: i64,
    pub opened: i64,
    pub sample: bool,
    pub missing: bool,
}

const MIGRATIONS: &[&str] = &["CREATE TABLE settings(key TEXT PRIMARY KEY,value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE recents(path TEXT PRIMARY KEY,uid TEXT NOT NULL,title TEXT NOT NULL,author TEXT NOT NULL,words INTEGER NOT NULL,opened INTEGER NOT NULL,sample INTEGER NOT NULL);
CREATE TABLE days(day TEXT PRIMARY KEY) WITHOUT ROWID;"];

impl AppDb {
    pub fn open(path: &Path) -> Res<Self> {
        let mut c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, m) in MIGRATIONS.iter().enumerate().skip(usize::try_from(v).unwrap_or(0)) {
            let tx = c.transaction()?;
            tx.execute_batch(m)?;
            tx.pragma_update(None, "user_version", i as i64 + 1)?;
            tx.commit()?;
        }
        Ok(Self(Mutex::new(c)))
    }
    fn c(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn get(&self, key: &str) -> Res<Option<String>> {
        Ok(self.c().query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set(&self, key: &str, value: Option<&str>) -> Res<()> {
        match value {
            Some(v) => self.c().execute(
                "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![key, v],
            )?,
            None => self.c().execute("DELETE FROM settings WHERE key=?1", [key])?,
        };
        Ok(())
    }
    pub fn all(&self) -> Res<std::collections::BTreeMap<String, String>> {
        let c = self.c();
        // Early copies kept a licence key here. It means nothing now and is left alone.
        let mut q = c.prepare("SELECT key,value FROM settings WHERE key<>'licence'")?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn remember(&self, r: &Recent) -> Res<()> {
        self.c().execute(
            "INSERT OR REPLACE INTO recents(path,uid,title,author,words,opened,sample) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![r.path, r.uid, r.title, r.author, r.words, r.opened, r.sample],
        )?;
        Ok(())
    }
    pub fn forget(&self, path: &str) -> Res<()> {
        self.c().execute("DELETE FROM recents WHERE path=?1", [path])?;
        Ok(())
    }
    pub fn recents(&self) -> Res<Vec<Recent>> {
        let c = self.c();
        let mut q =
            c.prepare("SELECT path,uid,title,author,words,opened,sample FROM recents ORDER BY opened DESC LIMIT 60")?;
        Ok(q.query_map([], |r| {
            let path: String = r.get(0)?;
            Ok(Recent {
                missing: !Path::new(&path).is_file(),
                path,
                uid: r.get(1)?,
                title: r.get(2)?,
                author: r.get(3)?,
                words: r.get(4)?,
                opened: r.get(5)?,
                sample: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Early copies counted days of use and could hold a licence key. Such a file opens as if nothing were there.
    #[test]
    fn settings_from_the_time_of_licences_still_open() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("quillstead.db");
        let db = AppDb::open(&path).unwrap();
        db.set("licence", Some("QS1.old.key")).unwrap();
        db.set("pref.theme", Some("\"dark\"")).unwrap();
        db.c().execute("INSERT INTO days(day) VALUES('2026-01-01')", []).unwrap();
        drop(db);
        let all = AppDb::open(&path).unwrap().all().unwrap();
        assert_eq!(all.into_iter().collect::<Vec<_>>(), [("pref.theme".to_string(), "\"dark\"".to_string())]);
    }
}
