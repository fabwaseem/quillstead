// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The shape of the book: adding, moving, splitting, joining and removing its parts.
use super::project::{Entity, NODE_COLS, Node, Project, node_row, now, set_meta, snapshot};
use super::undo::{Op, Patch, write_entity};
use crate::core::doc;
use crate::error::{AppError, Res};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Every optional field left out stays as it is.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Change {
    pub title: Option<String>,
    pub synopsis: Option<String>,
    pub notes: Option<String>,
    pub status: Option<String>,
    pub label: Option<String>,
    /// 0 clears the point of view.
    pub pov: Option<i64>,
    pub story_date: Option<String>,
    pub target: Option<i64>,
    pub include: Option<bool>,
    pub numbered: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: i64,
    pub node: i64,
    pub created: i64,
    pub title: String,
    pub auto: bool,
    pub words: i64,
}

fn get(c: &Connection, id: i64) -> Res<Node> {
    c.query_row(&format!("SELECT {NODE_COLS} FROM nodes WHERE id=?1"), [id], node_row).optional()?.ok_or_else(|| {
        AppError::new(
            "gone",
            "That part of the book is no longer there.",
            "It may have been removed. Look in the Trash.",
        )
    })
}

/// Can `kind` live directly under `parent`?
fn fits(kind: &str, section: &str, parent: Option<&Node>) -> bool {
    match (kind, parent.map(|p| p.kind.as_str())) {
        ("part", None) | ("chapter", None | Some("part")) => section == "body",
        ("scene", Some("chapter")) => section == "body",
        ("page", None) => section == "front" || section == "back",
        ("note" | "folder", None | Some("folder")) => section == "notes",
        _ => false,
    }
}

fn siblings(c: &Connection, section: &str, parent: Option<i64>) -> Res<Vec<i64>> {
    let mut q =
        c.prepare_cached("SELECT id FROM nodes WHERE section=?1 AND parent IS ?2 AND trashed IS NULL ORDER BY pos,id")?;
    Ok(q.query_map(params![section, parent], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

fn renumber(c: &Connection, ids: &[i64]) -> Res<()> {
    let mut q = c.prepare_cached("UPDATE nodes SET pos=?2 WHERE id=?1 AND pos<>?2")?;
    for (i, id) in ids.iter().enumerate() {
        q.execute(params![id, i as i64])?;
    }
    Ok(())
}

pub struct New<'a> {
    pub section: &'a str,
    pub kind: &'a str,
    pub role: &'a str,
    pub parent: Option<i64>,
    /// Place among its siblings; past the end means last.
    pub at: usize,
    pub title: &'a str,
}

pub fn insert(c: &Connection, n: &New) -> Res<i64> {
    let parent = n.parent.map(|p| get(c, p)).transpose()?;
    if !fits(n.kind, n.section, parent.as_ref()) {
        return Err(AppError::new(
            "place",
            format!("A {} cannot go there.", n.kind),
            "Scenes live in chapters, and chapters live in the book or in a part.",
        ));
    }
    let mut sib = siblings(c, n.section, n.parent)?;
    c.execute(
        "INSERT INTO nodes(parent,section,kind,role,pos,title,modified,doc) VALUES(?1,?2,?3,?4,0,?5,?6,?7)",
        params![n.parent, n.section, n.kind, n.role, n.title, now(), doc::EMPTY],
    )?;
    let id = c.last_insert_rowid();
    sib.insert(n.at.min(sib.len()), id);
    renumber(c, &sib)?;
    Ok(id)
}

fn branch(c: &Connection, id: i64) -> Res<BTreeSet<i64>> {
    let mut q = c.prepare_cached(
        "WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT n.id FROM nodes n JOIN t ON n.parent=t.id) SELECT id FROM t",
    )?;
    Ok(q.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

fn read_doc(c: &Connection, id: i64) -> Res<Vec<doc::Block>> {
    let s: String = c.query_row("SELECT doc FROM nodes WHERE id=?1", [id], |r| r.get(0))?;
    doc::parse(&s).ok_or_else(|| AppError::internal("stored scene does not parse"))
}

fn entity_ok(e: &Entity) -> Res<()> {
    if e.name.trim().is_empty() {
        return Err(AppError::new("name", "This needs a name.", "Type one and try again."));
    }
    if !["character", "place", "thread"].contains(&e.kind.as_str()) {
        return Err(AppError::internal("unknown entity kind"));
    }
    Ok(())
}
fn put_entity(tx: &rusqlite::Transaction, e: &Entity) -> Res<i64> {
    let mut e = e.clone();
    e.name = e.name.trim().to_string();
    e.aliases = e.aliases.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
    if e.id == 0 {
        (e.id, e.pos) = tx.query_row(
            "SELECT (SELECT COALESCE(MAX(id),0)+1 FROM entities),(SELECT COUNT(*) FROM entities WHERE kind=?1)",
            [&e.kind],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
    }
    write_entity(tx, &e)?;
    Ok(e.id)
}

impl Project {
    pub fn add(
        &mut self,
        section: &str,
        kind: &str,
        role: &str,
        parent: Option<i64>,
        at: usize,
        title: &str,
    ) -> Res<(i64, Patch)> {
        self.op(&format!("New {kind}"), |op| {
            let id = insert(op.tx, &New { section, kind, role, parent, at, title })?;
            // A chapter without a scene has nowhere to write.
            if kind == "chapter" {
                insert(op.tx, &New { section, kind: "scene", role: "", parent: Some(id), at: 0, title: "" })?;
            }
            Ok(id)
        })
    }

    pub fn change(&mut self, ids: &[i64], ch: &Change) -> Res<Patch> {
        let label = if ch.title.is_some() {
            "Rename"
        } else if ch.synopsis.is_some() || ch.notes.is_some() {
            "Edit notes"
        } else {
            "Change details"
        };
        let ((), p) = self.op(label, |op| {
            for id in ids {
                let n = get(op.tx, *id)?;
                op.tx.execute(
                    "UPDATE nodes SET title=?2,synopsis=?3,notes=?4,status=?5,label=?6,pov=?7,story_date=?8,target=?9,include=?10,numbered=?11 WHERE id=?1",
                    params![
                        id,
                        ch.title.as_ref().unwrap_or(&n.title),
                        ch.synopsis.as_ref().unwrap_or(&n.synopsis),
                        ch.notes.as_ref().unwrap_or(&n.notes),
                        ch.status.as_ref().unwrap_or(&n.status),
                        ch.label.as_ref().unwrap_or(&n.label),
                        match ch.pov {
                            Some(0) => None,
                            Some(p) => Some(p),
                            None => n.pov,
                        },
                        ch.story_date.as_ref().unwrap_or(&n.story_date),
                        ch.target.unwrap_or(n.target).max(0),
                        ch.include.unwrap_or(n.include),
                        ch.numbered.unwrap_or(n.numbered)
                    ],
                )?;
            }
            Ok(())
        })?;
        Ok(p)
    }

    /// Move things, in the order given, to sit before the sibling now at `at`.
    pub fn relocate(&mut self, ids: &[i64], parent: Option<i64>, at: usize) -> Res<Patch> {
        let ((), p) = self.op(if ids.len() > 1 { "Move items" } else { "Move" }, |op| {
            let c = op.tx;
            let target = parent.map(|p| get(c, p)).transpose()?;
            let nodes: Vec<Node> = ids.iter().map(|i| get(c, *i)).collect::<Res<_>>()?;
            let Some(first) = nodes.first() else { return Ok(()) };
            for n in &nodes {
                if n.section != first.section
                    || !fits(&n.kind, &n.section, target.as_ref())
                    || target.as_ref().is_some_and(|t| t.section != n.section)
                {
                    return Err(AppError::new(
                        "place",
                        format!("A {} cannot go there.", n.kind),
                        "Scenes live in chapters, and chapters live in the book or in a part.",
                    ));
                }
                if let Some(p) = parent
                    && branch(c, n.id)?.contains(&p)
                {
                    return Err(AppError::new(
                        "place",
                        "Something cannot be moved inside itself.",
                        "Drop it somewhere else.",
                    ));
                }
            }
            let sib = siblings(c, &first.section, parent)?;
            let before = sib.iter().skip(at).find(|i| !ids.contains(i)).copied();
            let mut rest: Vec<i64> = sib.into_iter().filter(|i| !ids.contains(i)).collect();
            let i = before.and_then(|b| rest.iter().position(|x| *x == b)).unwrap_or(rest.len());
            rest.splice(i..i, ids.iter().copied());
            for id in ids {
                c.execute("UPDATE nodes SET parent=?2 WHERE id=?1", params![id, parent])?;
            }
            renumber(c, &rest)
        })?;
        Ok(p)
    }

    pub fn trash(&mut self, ids: &[i64]) -> Res<Patch> {
        let ((), p) = self.op("Move to Trash", |op| {
            for id in ids {
                op.tx.execute("UPDATE nodes SET trashed=?2 WHERE id=?1", params![id, now()])?;
            }
            Ok(())
        })?;
        Ok(p)
    }

    /// Put something back where it was, or at the end of the book if that place is gone.
    pub fn untrash(&mut self, id: i64) -> Res<Patch> {
        let ((), p) = self.op("Put back", |op| {
            let c = op.tx;
            let n = get(c, id)?;
            let mut parent = n.parent;
            let mut up = parent;
            while let Some(i) = up {
                let q = get(c, i)?;
                if q.trashed.is_some() {
                    parent = None;
                }
                up = q.parent;
            }
            if !fits(&n.kind, &n.section, parent.map(|p| get(c, p)).transpose()?.as_ref()) {
                // Only a scene needs a home: a new chapter at the end.
                let at = usize::MAX;
                parent = Some(insert(
                    c,
                    &New { section: "body", kind: "chapter", role: "", parent: None, at, title: "Recovered" },
                )?);
            }
            let mut sib = siblings(c, &n.section, parent)?;
            c.execute("UPDATE nodes SET trashed=NULL,parent=?2 WHERE id=?1", params![id, parent])?;
            sib.insert((n.pos.max(0) as usize).min(sib.len()), id);
            renumber(c, &sib)
        })?;
        Ok(p)
    }

    /// Delete everything in the Trash for good. The caller has asked, and made a backup.
    pub fn empty_trash(&mut self) -> Res<Vec<i64>> {
        let tx = self.conn.transaction()?;
        let roots: Vec<i64> = {
            let mut q = tx.prepare("SELECT id FROM nodes WHERE trashed IS NOT NULL")?;
            q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        let mut gone = BTreeSet::new();
        for r in roots {
            gone.extend(branch(&tx, r)?);
        }
        for id in &gone {
            tx.execute("DELETE FROM nodes WHERE id=?1", [id])?;
            tx.execute("DELETE FROM snapshots WHERE node=?1", [id])?;
            tx.execute("DELETE FROM links WHERE node=?1", [id])?;
        }
        tx.commit()?;
        self.undo = Default::default();
        Ok(gone.into_iter().collect())
    }

    /// Cut a scene in two. The editor sends both halves, since only it knows where the caret is.
    pub fn split(&mut self, id: i64, first: &str, second: &str) -> Res<(i64, Patch)> {
        self.op("Split scene", |op| {
            let n = get(op.tx, id)?;
            let sib = siblings(op.tx, &n.section, n.parent)?;
            let at = sib.iter().position(|x| *x == id).map_or(usize::MAX, |i| i + 1);
            let new = insert(
                op.tx,
                &New { section: &n.section, kind: &n.kind, role: &n.role, parent: n.parent, at, title: "" },
            )?;
            op.tx.execute(
                "UPDATE nodes SET status=?2,label=?3,pov=?4,story_date=?5,include=?6 WHERE id=?1",
                params![new, n.status, n.label, n.pov, n.story_date, n.include],
            )?;
            op.set_doc(id, first, "Before splitting")?;
            op.set_doc(new, second, "Before splitting")?;
            Ok(new)
        })
    }

    /// Join scenes into the first one, in the order given.
    pub fn join(&mut self, ids: &[i64]) -> Res<Patch> {
        let (Some(&first), true) = (ids.first(), ids.len() > 1) else {
            return Err(AppError::new(
                "join",
                "Select two or more scenes to join.",
                "Hold Ctrl or Shift and click them in the binder.",
            ));
        };
        let ((), p) = self.op("Join scenes", |op| {
            let c = op.tx;
            let mut all = vec![];
            let (mut syn, mut notes) = (vec![], vec![]);
            for id in ids {
                let n = get(c, *id)?;
                if n.kind != "scene" && n.kind != "note" {
                    return Err(AppError::new(
                        "join",
                        "Only scenes can be joined.",
                        "To join chapters, drag the scenes of one into the other.",
                    ));
                }
                let b = read_doc(c, *id)?;
                all.extend(b.into_iter().filter(|b| !matches!(b, doc::Block::Para { runs, .. } if runs.is_empty())));
                syn.extend(Some(n.synopsis).filter(|s| !s.is_empty()));
                notes.extend(Some(n.notes).filter(|s| !s.is_empty()));
            }
            op.set_doc(first, &doc::to_json(&all), "Before joining")?;
            c.execute(
                "UPDATE nodes SET synopsis=?2,notes=?3 WHERE id=?1",
                params![first, syn.join(" "), notes.join("\n\n")],
            )?;
            for id in &ids[1..] {
                c.execute("UPDATE nodes SET trashed=?2 WHERE id=?1", params![id, now()])?;
            }
            Ok(())
        })?;
        Ok(p)
    }

    pub fn duplicate(&mut self, id: i64) -> Res<(i64, Patch)> {
        self.op("Duplicate", |op| {
            fn copy(op: &mut Op, id: i64, parent: Option<i64>, at: usize, top: bool) -> Res<i64> {
                let n = get(op.tx, id)?;
                let title = if top && !n.title.is_empty() { format!("{} copy", n.title) } else { n.title.clone() };
                let new = insert(op.tx, &New { section: &n.section, kind: &n.kind, role: &n.role, parent, at, title: &title })?;
                op.tx.execute(
                    "UPDATE nodes SET synopsis=?2,notes=?3,status=?4,label=?5,pov=?6,story_date=?7,target=?8,include=?9,numbered=?10 WHERE id=?1",
                    params![new, n.synopsis, n.notes, n.status, n.label, n.pov, n.story_date, n.target, n.include, n.numbered],
                )?;
                let doc: String = op.tx.query_row("SELECT doc FROM nodes WHERE id=?1", [id], |r| r.get(0))?;
                op.set_doc(new, &doc, "")?;
                for k in siblings(op.tx, &n.section, Some(id))? {
                    copy(op, k, Some(new), usize::MAX, false)?;
                }
                Ok(new)
            }
            let n = get(op.tx, id)?;
            let at = siblings(op.tx, &n.section, n.parent)?.iter().position(|x| *x == id).map_or(usize::MAX, |i| i + 1);
            copy(op, id, n.parent, at, true)
        })
    }

    // People, places and threads

    pub fn entity_save(&mut self, e: &Entity) -> Res<(i64, Patch)> {
        entity_ok(e)?;
        self.op(if e.id == 0 { "Add to the cast" } else { "Edit the cast" }, |op| put_entity(op.tx, e))
    }

    /// Several new ones in one step.
    pub fn entities_add(&mut self, list: &[Entity]) -> Res<Patch> {
        list.iter().try_for_each(entity_ok)?;
        let ((), p) =
            self.op("Add to the cast", |op| list.iter().try_for_each(|e| put_entity(op.tx, e).map(|_| ())))?;
        Ok(p)
    }

    pub fn entity_delete(&mut self, id: i64) -> Res<Patch> {
        let ((), p) = self.op("Remove from the cast", |op| {
            op.tx.execute("DELETE FROM links WHERE entity=?1", [id])?;
            op.tx.execute("UPDATE nodes SET pov=NULL WHERE pov=?1", [id])?;
            op.tx.execute("DELETE FROM entities WHERE id=?1", [id])?;
            Ok(())
        })?;
        Ok(p)
    }

    /// `None` goes back to what the text says.
    pub fn link(&mut self, entity: i64, node: i64, shown: Option<bool>) -> Res<Patch> {
        let ((), p) = self.op("Change who appears", |op| {
            match shown {
                Some(s) => op.tx.execute("INSERT INTO links(entity,node,shown) VALUES(?1,?2,?3) ON CONFLICT(entity,node) DO UPDATE SET shown=excluded.shown", params![entity, node, s])?,
                None => op.tx.execute("DELETE FROM links WHERE entity=?1 AND node=?2", params![entity, node])?,
            };
            Ok(())
        })?;
        Ok(p)
    }

    // Snapshots

    pub fn snapshot(&mut self, node: i64, title: &str) -> Res<i64> {
        snapshot(&self.conn, node, title, false)
    }
    /// Keep this very text: what was on screen when the writer asked, whatever has been typed or saved since.
    pub fn snapshot_text(&mut self, node: i64, title: &str, json: &str) -> Res<i64> {
        let blocks = crate::core::doc::parse(json).ok_or_else(|| {
            AppError::new(
                "bad_doc",
                "The snapshot could not be kept because its text arrived damaged.",
                "Your scene is not affected. Try again.",
            )
        })?;
        let words = crate::core::doc::count_words(&crate::core::doc::plain(&blocks));
        let n = self.conn.execute(
            "INSERT INTO snapshots(node,created,title,auto,words,doc) SELECT id,?2,?3,0,?4,?5 FROM nodes WHERE id=?1",
            params![node, super::project::now(), title, words, json],
        )?;
        if n == 0 {
            return Err(AppError::new(
                "gone",
                "That scene is no longer in the book.",
                "Look in the Trash, or press Ctrl+Z in the binder.",
            ));
        }
        Ok(self.conn.last_insert_rowid())
    }
    pub fn snapshots(&self, node: i64) -> Res<Vec<Snapshot>> {
        let mut q = self
            .conn
            .prepare_cached("SELECT id,node,created,title,auto,words FROM snapshots WHERE node=?1 ORDER BY id DESC")?;
        Ok(q.query_map([node], |r| {
            Ok(Snapshot {
                id: r.get(0)?,
                node: r.get(1)?,
                created: r.get(2)?,
                title: r.get(3)?,
                auto: r.get(4)?,
                words: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn snapshot_doc(&self, id: i64) -> Res<(i64, String)> {
        self.conn
            .query_row("SELECT node,doc FROM snapshots WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .ok_or_else(|| AppError::new("gone", "That snapshot is no longer there.", "Pick another one."))
    }
    pub fn snapshot_restore(&mut self, id: i64) -> Res<Patch> {
        let (node, json) = self.snapshot_doc(id)?;
        let ((), p) = self.op("Restore snapshot", |op| op.set_doc(node, &json, "Before restoring"))?;
        Ok(p)
    }
    pub fn snapshot_delete(&mut self, id: i64) -> Res<()> {
        self.conn.execute("DELETE FROM snapshots WHERE id=?1", [id])?;
        Ok(())
    }

    /// Set several scenes' text as one step, for replacing across the book.
    pub fn set_docs(&mut self, label: &str, reason: &str, docs: &[(i64, String)]) -> Res<Patch> {
        let ((), p) = self.op(label, |op| {
            for (id, d) in docs {
                op.set_doc(*id, d, reason)?;
            }
            Ok(())
        })?;
        Ok(p)
    }

    pub fn set_cover(&self, cover: Option<(&str, &[u8])>) -> Res<()> {
        match cover {
            Some((mime, data)) => self.conn.execute("INSERT INTO cover(id,mime,data) VALUES(1,?1,?2) ON CONFLICT(id) DO UPDATE SET mime=excluded.mime,data=excluded.data", params![mime, data])?,
            None => self.conn.execute("DELETE FROM cover", [])?,
        };
        Ok(())
    }
    pub fn cover(&self) -> Res<Option<(String, Vec<u8>)>> {
        Ok(self
            .conn
            .query_row("SELECT mime,data FROM cover WHERE id=1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    }
}

/// Fill a new book in one go: an import, the sample, or a blank start.
#[derive(Debug)]
pub struct Piece {
    pub section: &'static str,
    pub kind: &'static str,
    pub role: String,
    pub title: String,
    pub synopsis: String,
    pub notes: String,
    pub numbered: bool,
    pub blocks: Vec<doc::Block>,
    pub kids: Vec<Piece>,
}

impl Piece {
    pub fn new(section: &'static str, kind: &'static str, title: impl Into<String>) -> Self {
        Self {
            section,
            kind,
            role: String::new(),
            title: title.into(),
            synopsis: String::new(),
            notes: String::new(),
            numbered: true,
            blocks: vec![],
            kids: vec![],
        }
    }
    pub fn words(&self) -> i64 {
        doc::count_words(&doc::plain(&self.blocks)) + self.kids.iter().map(Piece::words).sum::<i64>()
    }
}

pub fn fill(c: &Connection, pieces: &[Piece], parent: Option<i64>) -> Res<Vec<i64>> {
    let mut made = vec![];
    for p in pieces {
        let id = insert(
            c,
            &New { section: p.section, kind: p.kind, role: &p.role, parent, at: usize::MAX, title: &p.title },
        )?;
        let text = doc::plain(&p.blocks);
        c.execute(
            "UPDATE nodes SET synopsis=?2,notes=?3,numbered=?4,doc=?5,text=?6,words=?7 WHERE id=?1",
            params![id, p.synopsis, p.notes, p.numbered, doc::to_json(&p.blocks), text, doc::count_words(&text)],
        )?;
        fill(c, &p.kids, Some(id))?;
        made.push(id);
    }
    Ok(made)
}

/// The pages most novels open and close with.
pub fn default_matter() -> Vec<Piece> {
    let page = |section, role: &str, title: &str| Piece { role: role.into(), ..Piece::new(section, "page", title) };
    vec![
        page("front", "title", "Title page"),
        page("front", "copyright", "Copyright"),
        page("front", "dedication", "Dedication"),
        page("front", "contents", "Contents"),
        page("back", "acknowledgements", "Acknowledgements"),
        page("back", "author", "About the author"),
    ]
}

impl Project {
    pub fn fill(&mut self, pieces: &[Piece]) -> Res<()> {
        let tx = self.conn.transaction()?;
        fill(&tx, pieces, None)?;
        set_meta(&tx, "filled", &now())?;
        tx.commit()?;
        Ok(())
    }
    /// Bring an import into an open book as one undoable step.
    pub fn bring_in(&mut self, pieces: &[Piece]) -> Res<Patch> {
        let ((), p) = self.op("Import", |op| fill(op.tx, pieces, None).map(|_| ()))?;
        Ok(p)
    }
}
