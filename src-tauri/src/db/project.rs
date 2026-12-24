// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! One book is one SQLite file.
//!
//! How a word stays safe: every save is one transaction with `synchronous=FULL`, so SQLite
//! reports success only after the system says the bytes are on the drive. The rollback journal
//! (instead of WAL) keeps the `.quillstead` file complete on its own whenever nothing is being
//! written, because writers keep books in OneDrive folders, copy them and mail them.
use crate::core::doc;
use crate::error::{AppError, Res};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const EXT: &str = "quillstead";
const APPLICATION_ID: i32 = 0x5155_494c; // "QUIL"
const VERSION: i32 = 1;

const SCHEMA: &str = r#"
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE nodes(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  parent INTEGER,
  section TEXT NOT NULL,
  kind TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT '',
  pos INTEGER NOT NULL,
  title TEXT NOT NULL DEFAULT '',
  synopsis TEXT NOT NULL DEFAULT '',
  notes TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT '',
  label TEXT NOT NULL DEFAULT '',
  pov INTEGER,
  story_date TEXT NOT NULL DEFAULT '',
  target INTEGER NOT NULL DEFAULT 0,
  include INTEGER NOT NULL DEFAULT 1,
  numbered INTEGER NOT NULL DEFAULT 1,
  trashed INTEGER,
  words INTEGER NOT NULL DEFAULT 0,
  modified INTEGER NOT NULL DEFAULT 0,
  rev INTEGER NOT NULL DEFAULT 0,
  doc TEXT NOT NULL,
  text TEXT NOT NULL DEFAULT ''
);
CREATE INDEX nodes_parent ON nodes(parent, pos);
CREATE TABLE entities(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL,
  name TEXT NOT NULL,
  aliases TEXT NOT NULL DEFAULT '[]',
  color TEXT NOT NULL DEFAULT '',
  summary TEXT NOT NULL DEFAULT '',
  notes TEXT NOT NULL DEFAULT '',
  fields TEXT NOT NULL DEFAULT '[]',
  pos INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE links(entity INTEGER NOT NULL, node INTEGER NOT NULL, shown INTEGER NOT NULL, PRIMARY KEY(entity, node)) WITHOUT ROWID;
CREATE TABLE snapshots(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  node INTEGER NOT NULL,
  created INTEGER NOT NULL,
  title TEXT NOT NULL DEFAULT '',
  auto INTEGER NOT NULL DEFAULT 0,
  words INTEGER NOT NULL,
  doc TEXT NOT NULL
);
CREATE INDEX snapshots_node ON snapshots(node, created);
CREATE TABLE sessions(id INTEGER PRIMARY KEY AUTOINCREMENT, day TEXT NOT NULL, started INTEGER NOT NULL, ended INTEGER NOT NULL, added INTEGER NOT NULL, removed INTEGER NOT NULL);
CREATE INDEX sessions_day ON sessions(day);
CREATE TABLE totals(day TEXT PRIMARY KEY, words INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE cover(id INTEGER PRIMARY KEY CHECK(id = 1), mime TEXT NOT NULL, data BLOB NOT NULL);
"#;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: i64,
    pub parent: Option<i64>,
    /// front, body, back or notes.
    pub section: String,
    /// part, chapter, scene, page, note or folder.
    pub kind: String,
    /// What a front or back page is, such as dedication.
    pub role: String,
    pub pos: i64,
    pub title: String,
    pub synopsis: String,
    pub notes: String,
    pub status: String,
    pub label: String,
    pub pov: Option<i64>,
    pub story_date: String,
    pub target: i64,
    pub include: bool,
    pub numbered: bool,
    pub trashed: Option<i64>,
    pub words: i64,
    pub modified: i64,
    pub rev: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entity {
    pub id: i64,
    /// character, place or thread.
    pub kind: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub color: String,
    pub summary: String,
    pub notes: String,
    /// Label and value pairs the writer adds, such as Age or Eyes.
    pub fields: Vec<(String, String)>,
    pub pos: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub entity: i64,
    pub node: i64,
    /// True adds a scene the text never names; false hides a mention that is wrong.
    pub shown: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Book {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub series: String,
    pub series_number: String,
    pub publisher: String,
    pub year: String,
    pub language: String,
    pub isbn_print: String,
    pub isbn_ebook: String,
    pub description: String,
    pub rights: String,
    /// Contact block of a manuscript submission.
    pub contact: String,
    pub legal_name: String,
    /// Set on the built-in sample only.
    pub sample: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub rev: i64,
    pub words: i64,
    pub modified: i64,
    /// Words written today in this book, after this save.
    pub today: Day,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub day: String,
    pub added: i64,
    pub removed: i64,
    pub seconds: i64,
    pub sessions: i64,
}

pub struct Project {
    pub path: PathBuf,
    pub conn: Connection,
    pub undo: super::undo::Undo,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The writing day ends at four in the morning, so a late evening counts as one day.
pub fn writing_day(ms: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_millis_opt(ms - 4 * 3_600_000) {
        chrono::LocalResult::Single(t) | chrono::LocalResult::Ambiguous(t, _) => t.format("%Y-%m-%d").to_string(),
        chrono::LocalResult::None => String::new(),
    }
}

pub fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "TRUNCATE")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "secure_delete", "OFF")?;
    conn.pragma_update(None, "cache_size", -32_000)?;
    Ok(())
}

pub const NODE_COLS: &str = "id,parent,section,kind,role,pos,title,synopsis,notes,status,label,pov,story_date,target,include,numbered,trashed,words,modified,rev";

pub fn node_row(r: &rusqlite::Row) -> rusqlite::Result<Node> {
    Ok(Node {
        id: r.get(0)?,
        parent: r.get(1)?,
        section: r.get(2)?,
        kind: r.get(3)?,
        role: r.get(4)?,
        pos: r.get(5)?,
        title: r.get(6)?,
        synopsis: r.get(7)?,
        notes: r.get(8)?,
        status: r.get(9)?,
        label: r.get(10)?,
        pov: r.get(11)?,
        story_date: r.get(12)?,
        target: r.get(13)?,
        include: r.get(14)?,
        numbered: r.get(15)?,
        trashed: r.get(16)?,
        words: r.get(17)?,
        modified: r.get(18)?,
        rev: r.get(19)?,
    })
}

impl Project {
    pub fn create(path: &Path, book: &Book) -> Res<Self> {
        if path.exists() {
            return Err(AppError::new(
                "exists",
                format!("There is already a file called {}.", path.file_name().unwrap_or_default().to_string_lossy()),
                "Choose another name.",
            ));
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut conn = Connection::open(path)?;
        configure(&conn)?;
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.pragma_update(None, "user_version", VERSION)?;
        set_meta(&tx, "id", &uuid::Uuid::new_v4().simple().to_string())?;
        set_meta(&tx, "created", &now())?;
        set_meta(&tx, "book", book)?;
        tx.commit()?;
        Ok(Self { path: path.to_path_buf(), conn, undo: Default::default() })
    }

    pub fn open(path: &Path) -> Res<Self> {
        if !path.is_file() {
            return Err(AppError::new(
                "not_found",
                format!("{} is no longer there.", path.file_name().unwrap_or_default().to_string_lossy()),
                "Check whether it was moved or renamed, or restore a backup.",
            ));
        }
        let conn =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        let id: i32 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if id != APPLICATION_ID {
            return Err(AppError::new(
                "not_book",
                "That file is not a Quillstead book.",
                "To bring in a DOCX, RTF, Markdown or Scrivener project, use Import.",
            ));
        }
        let version: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > VERSION {
            return Err(AppError::new(
                "newer",
                "This book was made with a newer version of Quillstead.",
                "Update Quillstead to open it.",
            ));
        }
        // Books made here hold tables and indexes. Anything that runs by itself was put in by somebody else.
        conn.pragma_update(None, "trusted_schema", false)?;
        let odd: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type IN ('trigger','view') OR sql LIKE 'CREATE VIRTUAL%'",
            [],
            |r| r.get(0),
        )?;
        if odd > 0 {
            return Err(AppError::new(
                "changed",
                "This book file was changed by another program.",
                "Open your own copy or a backup. Be careful with book files from people you do not know.",
            ));
        }
        // Reading everything once finds damage now instead of in the middle of a chapter.
        let check: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if check != "ok" {
            tracing::error!(%check, "damaged book");
            return Err(AppError::new(
                "corrupt",
                "This book file is damaged.",
                "Restore the latest backup. Quillstead keeps the damaged file.",
            ));
        }
        configure(&conn)?;
        Ok(Self { path: path.to_path_buf(), conn, undo: Default::default() })
    }

    pub fn meta<T: serde::de::DeserializeOwned>(&self, key: &str) -> Res<Option<T>> {
        let s: Option<String> =
            self.conn.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional()?;
        Ok(s.and_then(|s| serde_json::from_str(&s).ok()))
    }
    pub fn set_meta(&self, key: &str, v: &impl Serialize) -> Res<()> {
        set_meta(&self.conn, key, v)
    }
    pub fn uid(&self) -> Res<String> {
        self.meta("id")?.ok_or_else(|| AppError::internal("book without id"))
    }
    pub fn book(&self) -> Res<Book> {
        Ok(self.meta("book")?.unwrap_or_default())
    }

    pub fn nodes(&self) -> Res<Vec<Node>> {
        nodes(&self.conn)
    }
    pub fn node(&self, id: i64) -> Res<Node> {
        self.conn
            .query_row(&format!("SELECT {NODE_COLS} FROM nodes WHERE id=?1"), [id], node_row)
            .optional()?
            .ok_or_else(|| {
                AppError::new(
                    "gone",
                    "That scene is no longer in the book.",
                    "Look in the Trash, or press Ctrl+Z in the binder.",
                )
            })
    }

    /// The nodes a reader would meet, in book order, with their depth. Trashed branches are left out.
    pub fn in_order(&self, section: &str) -> Res<Vec<Node>> {
        let all = self.nodes()?;
        let mut out = vec![];
        fn walk(all: &[Node], section: &str, parent: Option<i64>, out: &mut Vec<Node>, depth: u8) {
            if depth > 12 {
                return;
            }
            let mut kids: Vec<&Node> =
                all.iter().filter(|n| n.section == section && n.parent == parent && n.trashed.is_none()).collect();
            kids.sort_by_key(|n| (n.pos, n.id));
            for k in kids {
                out.push(k.clone());
                walk(all, section, Some(k.id), out, depth + 1);
            }
        }
        walk(&all, section, None, &mut out, 0);
        Ok(out)
    }

    pub fn doc(&self, id: i64) -> Res<String> {
        self.conn.query_row("SELECT doc FROM nodes WHERE id=?1", [id], |r| r.get(0)).optional()?.ok_or_else(|| {
            AppError::new(
                "gone",
                "That scene is no longer in the book.",
                "Look in the Trash, or press Ctrl+Z in the binder.",
            )
        })
    }

    /// The most important function in the program. Either the whole new text is on the drive when
    /// this returns `Ok`, or the old text is still there and the caller hears why.
    /// `pasted` words are kept out of the writing record.
    pub fn save_doc(&mut self, id: i64, json: &str, base_rev: i64, pasted: i64) -> Res<Saved> {
        let blocks = doc::parse(json).ok_or_else(|| {
            AppError::new(
                "bad_doc",
                "This scene could not be saved because its text arrived damaged.",
                "Your last saved version is safe. Copy the scene elsewhere and reopen the book.",
            )
        })?;
        let text = doc::plain(&blocks);
        let words = doc::count_words(&text);
        let at = now();
        let tx = self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let (old_rev, old_words, section, old_mod): (i64, i64, String, i64) = tx
            .query_row("SELECT rev,words,section,modified FROM nodes WHERE id=?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?
            .ok_or_else(|| {
                AppError::new(
                    "gone",
                    "That scene is no longer in the book.",
                    "Look in the Trash, or press Ctrl+Z in the binder.",
                )
            })?;
        let day = writing_day(at);
        if old_words > 0 && (old_rev != base_rev || writing_day(old_mod) != day) {
            // The version from before today, or one this editor never saw. Never overwrite either silently.
            let title = if old_rev != base_rev { "Before an overlapping change" } else { "Start of the day" };
            snapshot(&tx, id, title, true)?;
        }
        tx.execute(
            "UPDATE nodes SET doc=?2,text=?3,words=?4,modified=?5,rev=rev+1 WHERE id=?1",
            params![id, json, text, words, at],
        )?;
        if section == "body" {
            log_words(&tx, words - old_words, pasted, at)?;
        }
        let today = day_total(&tx, &day)?;
        tx.commit()?;
        Ok(Saved { rev: old_rev + 1, words, modified: at, today })
    }

    pub fn today(&self) -> Res<Day> {
        Ok(day_total(&self.conn, &writing_day(now()))?)
    }

    /// Free text of every scene in book order, for search, mentions and checks.
    pub fn texts(&self) -> Res<Vec<(i64, String)>> {
        let order: Vec<i64> = ["front", "body", "back", "notes"]
            .iter()
            .map(|s| self.in_order(s))
            .collect::<Res<Vec<_>>>()?
            .into_iter()
            .flatten()
            .map(|n| n.id)
            .collect();
        let mut q = self.conn.prepare("SELECT id,text FROM nodes WHERE text<>''")?;
        let mut all: std::collections::HashMap<i64, String> =
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(order.into_iter().filter_map(|id| all.remove(&id).map(|t| (id, t))).collect())
    }

    pub fn entities(&self) -> Res<Vec<Entity>> {
        entities(&self.conn)
    }
    pub fn links(&self) -> Res<Vec<Link>> {
        links(&self.conn)
    }
}

pub fn set_meta(c: &Connection, key: &str, v: &impl Serialize) -> Res<()> {
    c.execute(
        "INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, serde_json::to_string(v)?],
    )?;
    Ok(())
}

pub fn nodes(c: &Connection) -> Res<Vec<Node>> {
    let mut q = c.prepare_cached(&format!("SELECT {NODE_COLS} FROM nodes ORDER BY pos,id"))?;
    Ok(q.query_map([], node_row)?.collect::<rusqlite::Result<_>>()?)
}

pub fn entities(c: &Connection) -> Res<Vec<Entity>> {
    let mut q = c.prepare_cached(
        "SELECT id,kind,name,aliases,color,summary,notes,fields,pos FROM entities ORDER BY kind,pos,id",
    )?;
    Ok(q.query_map([], |r| {
        Ok(Entity {
            id: r.get(0)?,
            kind: r.get(1)?,
            name: r.get(2)?,
            aliases: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
            color: r.get(4)?,
            summary: r.get(5)?,
            notes: r.get(6)?,
            fields: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
            pos: r.get(8)?,
        })
    })?
    .collect::<rusqlite::Result<_>>()?)
}

pub fn links(c: &Connection) -> Res<Vec<Link>> {
    let mut q = c.prepare_cached("SELECT entity,node,shown FROM links ORDER BY entity,node")?;
    Ok(q.query_map([], |r| Ok(Link { entity: r.get(0)?, node: r.get(1)?, shown: r.get(2)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn snapshot(c: &Connection, node: i64, title: &str, auto: bool) -> Res<i64> {
    c.execute(
        "INSERT INTO snapshots(node,created,title,auto,words,doc) SELECT id,?2,?3,?4,words,doc FROM nodes WHERE id=?1",
        params![node, now(), title, auto],
    )?;
    let made = c.last_insert_rowid();
    // Automatic ones thin out: the newest forty of a scene stay. The writer's own are never touched.
    if auto {
        c.execute("DELETE FROM snapshots WHERE node=?1 AND auto=1 AND id NOT IN (SELECT id FROM snapshots WHERE node=?1 AND auto=1 ORDER BY id DESC LIMIT 40)", [node])?;
    }
    Ok(made)
}

/// A pause of twenty minutes starts a new session.
const PAUSE: i64 = 20 * 60_000;

fn log_words(c: &Connection, delta: i64, pasted: i64, at: i64) -> rusqlite::Result<()> {
    let added = (delta - pasted.max(0)).max(0);
    let removed = (-delta).max(0);
    let day = writing_day(at);
    let last: Option<(i64, i64)> = c
        .query_row("SELECT id,ended FROM sessions WHERE day=?1 ORDER BY id DESC LIMIT 1", [&day], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    match last {
        Some((id, end)) if at - end < PAUSE && at >= end => c.execute(
            "UPDATE sessions SET ended=?2,added=added+?3,removed=removed+?4 WHERE id=?1",
            params![id, at, added, removed],
        )?,
        _ if added + removed > 0 => c.execute(
            "INSERT INTO sessions(day,started,ended,added,removed) VALUES(?1,?2,?2,?3,?4)",
            params![day, at, added, removed],
        )?,
        _ => 0,
    };
    c.execute(
        "INSERT INTO totals(day,words) SELECT ?1,COALESCE(SUM(words),0) FROM nodes WHERE section='body' AND trashed IS NULL ON CONFLICT(day) DO UPDATE SET words=excluded.words",
        [&day],
    )?;
    Ok(())
}

fn day_total(c: &Connection, day: &str) -> rusqlite::Result<Day> {
    c.query_row("SELECT COALESCE(SUM(added),0),COALESCE(SUM(removed),0),COALESCE(SUM(ended-started),0)/1000,COUNT(*) FROM sessions WHERE day=?1", [day], |r| {
        Ok(Day { day: day.into(), added: r.get(0)?, removed: r.get(1)?, seconds: r.get(2)?, sessions: r.get(3)? })
    })
}
