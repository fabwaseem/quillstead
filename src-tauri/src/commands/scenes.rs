// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Text and structure of the open book.
use super::State;
use crate::core::compare::{self, Piece as DiffPiece};
use crate::core::find::{self, Hit, Query};
use crate::db::project::Saved;
use crate::db::structure::{Change, Snapshot};
use crate::db::undo::Patch;
use crate::error::Res;
use serde::Serialize;

#[derive(Serialize)]
pub struct SceneDoc {
    pub id: i64,
    pub rev: i64,
    pub doc: String,
}

#[derive(Serialize)]
pub struct Made {
    pub id: i64,
    pub patch: Patch,
}

#[tauri::command(async)]
pub fn scene_docs(app: State, ids: Vec<i64>) -> Res<Vec<SceneDoc>> {
    app.with(|p| ids.into_iter().map(|id| Ok(SceneDoc { id, rev: p.node(id)?.rev, doc: p.doc(id)? })).collect())
}

#[tauri::command(async)]
pub fn scene_save(app: State, id: i64, doc: String, rev: i64, pasted: i64) -> Res<Saved> {
    app.with(|p| p.save_doc(id, &doc, rev, pasted))
}

#[tauri::command(async)]
pub fn node_add(
    app: State,
    section: String,
    kind: String,
    role: String,
    parent: Option<i64>,
    at: usize,
    title: String,
) -> Res<Made> {
    app.with(|p| p.add(&section, &kind, &role, parent, at, &title)).map(|(id, patch)| Made { id, patch })
}
#[tauri::command(async)]
pub fn node_change(app: State, ids: Vec<i64>, change: Change) -> Res<Patch> {
    app.with(|p| p.change(&ids, &change))
}
#[tauri::command(async)]
pub fn node_move(app: State, ids: Vec<i64>, parent: Option<i64>, at: usize) -> Res<Patch> {
    app.with(|p| p.relocate(&ids, parent, at))
}
#[tauri::command(async)]
pub fn node_trash(app: State, ids: Vec<i64>) -> Res<Patch> {
    app.with(|p| p.trash(&ids))
}
#[tauri::command(async)]
pub fn node_restore(app: State, id: i64) -> Res<Patch> {
    app.with(|p| p.untrash(id))
}
#[tauri::command(async)]
pub fn trash_empty(app: State) -> Res<Vec<i64>> {
    app.with(|p| {
        p.backup(&app.backups_of(&p.uid()?), "manual")?;
        p.empty_trash()
    })
}
#[tauri::command(async)]
pub fn scene_split(app: State, id: i64, first: String, second: String) -> Res<Made> {
    app.with(|p| p.split(id, &first, &second)).map(|(id, patch)| Made { id, patch })
}
#[tauri::command(async)]
pub fn scenes_join(app: State, ids: Vec<i64>) -> Res<Patch> {
    app.with(|p| p.join(&ids))
}
#[tauri::command(async)]
pub fn node_duplicate(app: State, id: i64) -> Res<Made> {
    app.with(|p| p.duplicate(id)).map(|(id, patch)| Made { id, patch })
}
#[tauri::command(async)]
pub fn undo(app: State, redo: bool) -> Res<Patch> {
    app.with(|p| p.undo_step(redo))
}

#[tauri::command(async)]
pub fn snapshot_take(app: State, id: i64, title: String, doc: Option<String>) -> Res<Vec<Snapshot>> {
    app.with(|p| {
        match doc {
            Some(d) => p.snapshot_text(id, title.trim(), &d)?,
            None => p.snapshot(id, title.trim())?,
        };
        p.snapshots(id)
    })
}
/// One snapshot of every scene, before a big revision.
#[tauri::command(async)]
pub fn snapshot_all(app: State, title: String) -> Res<usize> {
    app.with(|p| {
        let all: Vec<i64> =
            p.in_order("body")?.into_iter().filter(|n| n.kind == "scene" && n.words > 0).map(|n| n.id).collect();
        for id in &all {
            p.snapshot(*id, title.trim())?;
        }
        Ok(all.len())
    })
}
#[tauri::command(async)]
pub fn snapshots(app: State, id: i64) -> Res<Vec<Snapshot>> {
    app.with(|p| p.snapshots(id))
}
#[tauri::command(async)]
pub fn snapshot_restore(app: State, id: i64) -> Res<Patch> {
    app.with(|p| p.snapshot_restore(id))
}
#[tauri::command(async)]
pub fn snapshot_delete(app: State, id: i64) -> Res<()> {
    app.with(|p| p.snapshot_delete(id))
}
/// Compare a snapshot with another one, or with the scene as it is now.
#[tauri::command(async)]
pub fn snapshot_compare(app: State, id: i64, other: Option<i64>) -> Res<Vec<DiffPiece>> {
    let (a, b) = app.with(|p| {
        let (node, a) = p.snapshot_doc(id)?;
        let b = match other {
            Some(o) => p.snapshot_doc(o)?.1,
            None => p.doc(node)?,
        };
        Ok((a, b))
    })?;
    Ok(compare::compare(
        &crate::core::doc::parse(&a).unwrap_or_default(),
        &crate::core::doc::parse(&b).unwrap_or_default(),
    ))
}

#[tauri::command(async)]
pub fn find_all(app: State, query: Query) -> Res<Vec<Hit>> {
    let texts = app.with(|p| p.texts())?;
    find::find(&texts, &query)
}

#[derive(Serialize)]
pub struct Replaced {
    pub count: usize,
    pub scenes: usize,
    pub patch: Patch,
}
/// `only` limits the change to chosen matches: scene and number of the match in it.
#[tauri::command(async)]
pub fn replace_all(app: State, query: Query, with: String, only: Option<Vec<(i64, usize)>>) -> Res<Replaced> {
    app.with(|p| {
        let mut docs = vec![];
        let mut count = 0;
        for (id, _) in find::scenes_with(&p.texts()?, &query)? {
            let mut blocks = crate::core::doc::parse(&p.doc(id)?).unwrap_or_default();
            let n = find::replace(&mut blocks, &query, &with, |i| only.as_ref().is_none_or(|o| o.contains(&(id, i))))?;
            if n > 0 {
                count += n;
                docs.push((id, crate::core::doc::to_json(&blocks)));
            }
        }
        let scenes = docs.len();
        let patch = p.set_docs(&format!("Replace {count}"), "Before replacing", &docs)?;
        Ok(Replaced { count, scenes, patch })
    })
}
