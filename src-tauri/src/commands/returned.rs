// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The editor's copy: look at what is in it, then put it into the scenes as revision marks.
use super::{App, State, checked};
use crate::core::doc;
use crate::core::in_docx;
use crate::core::returned::{self, Merged, Mine};
use crate::db::undo::Patch;
use crate::error::{AppError, Res};
use serde::Serialize;
use std::collections::HashSet;

fn read(app: &App, path: &str) -> Res<Merged> {
    let path = checked(path)?;
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx")) {
        return Err(AppError::new(
            "kind",
            "The editor’s copy has to be a Word file.",
            "Save it as .docx and choose it again.",
        ));
    }
    if path.metadata()?.len() > 200 * 1024 * 1024 {
        return Err(AppError::new(
            "too_big",
            "This file is too large to be a manuscript.",
            "Save it again from its own program, without pictures.",
        ));
    }
    let word = in_docx::read(std::io::Cursor::new(std::fs::read(&path)?))?;
    let (mine, sent, titles) = app.with(|p| {
        let nodes = p.in_order("body")?;
        let titles: HashSet<String> =
            nodes.iter().filter(|n| n.kind != "scene" && !n.title.is_empty()).map(|n| n.title.to_lowercase()).collect();
        let mine = nodes
            .iter()
            .filter(|n| n.kind == "scene" && n.include)
            .map(|n| {
                Ok(Mine {
                    id: n.id,
                    blocks: doc::parse(&p.doc(n.id)?)
                        .ok_or_else(|| AppError::internal("stored scene does not parse"))?,
                })
            })
            .collect::<Res<Vec<_>>>()?;
        let sent: Vec<u64> = p.meta("sent")?.unwrap_or_default();
        Ok((mine, sent.into_iter().collect::<HashSet<u64>>(), titles))
    })?;
    let m = returned::take_in(&mine, word.lines, &sent, &titles);
    if m.matched == 0 {
        return Err(AppError::new(
            "other_book",
            "Nothing in this file matches the open book.",
            "Check that it is the copy of this book. To bring in a different text, use Import.",
        ));
    }
    Ok(m)
}

#[tauri::command(async)]
pub fn returned_read(app: State, path: String) -> Res<Merged> {
    read(&app, &path)
}

#[tauri::command(async)]
pub fn returned_apply(app: State, path: String) -> Res<Patch> {
    let m = read(&app, &path)?;
    let docs: Vec<(i64, String)> = m.scenes.iter().map(|c| (c.id, doc::to_json(&c.blocks))).collect();
    app.with(|p| p.set_docs("Take in the editor’s copy", "Before the editor’s copy", &docs))
}

#[derive(Serialize)]
pub struct Marked {
    pub id: i64,
    pub changes: bool,
    pub comments: bool,
}
/// Scenes with suggested changes or open comments, in reading order.
#[tauri::command(async)]
pub fn marked(app: State) -> Res<Vec<Marked>> {
    app.with(|p| {
        let mut out = vec![];
        for n in p.in_order("body")?.iter().filter(|n| n.kind == "scene") {
            let d = p.doc(n.id)?;
            // Cheap to rule out before reading it properly.
            if !d.contains("\"ins\"") && !d.contains("\"del\"") && !d.contains("\"comment\"") {
                continue;
            }
            let (mut changes, mut comments) = (false, false);
            for b in doc::parse(&d).unwrap_or_default() {
                for r in b.runs() {
                    if let doc::Inline::Text(_, m) | doc::Inline::Footnote(_, m) = r {
                        changes |= m.ins || m.del;
                        comments |= m.comment.as_ref().is_some_and(|c| !c.done);
                    }
                }
            }
            if changes || comments {
                out.push(Marked { id: n.id, changes, comments });
            }
        }
        Ok(out)
    })
}
