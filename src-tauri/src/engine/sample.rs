// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The built-in sample: The Secret Garden (1911), in the public domain, with notes written for Quillstead.
use crate::core::doc::{Block, Inline, Marks};
use crate::db::project::{Book, Entity, Link, Project, now, set_meta, writing_day};
use crate::db::structure::{Piece, fill};
use crate::error::{AppError, Res};
use rusqlite::params;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Sample {
    book: Book,
    goals: serde_json::Value,
    design: serde_json::Value,
    front: Vec<Page>,
    parts: Vec<Part>,
    back: Vec<Page>,
    notes: Vec<Page>,
    cast: Vec<Entity>,
    /// Chapter, scene (from one) and the entity that the text does not name there.
    links: Vec<(i64, usize, usize)>,
}
#[derive(Deserialize)]
struct Page {
    role: String,
    title: String,
    text: Vec<String>,
}
#[derive(Deserialize)]
struct Part {
    title: String,
    chapters: Vec<Chapter>,
}
#[derive(Deserialize)]
struct Chapter {
    title: String,
    scenes: Vec<Scene>,
}
#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Scene {
    title: String,
    synopsis: String,
    status: String,
    label: String,
    date: String,
    pov: i64,
    text: Vec<String>,
}

/// `_word_` is how plain-text editions mark italics.
fn block(s: &str) -> Block {
    let runs = s
        .split('_')
        .enumerate()
        .filter(|(_, t)| !t.is_empty())
        .map(|(i, t)| Inline::Text(t.into(), Marks { em: i % 2 == 1, ..Default::default() }))
        .collect();
    Block::para(runs)
}

pub fn create(from: &Path, to: &Path) -> Res<Project> {
    let s: Sample = serde_json::from_slice(&std::fs::read(from).map_err(|_| {
        AppError::new(
            "sample",
            "The sample book is missing from this installation.",
            "Reinstall Quillstead, or start a book of your own.",
        )
    })?)?;
    let mut p = Project::create(to, &Book { sample: true, ..s.book })?;
    let page = |section, kind, x: &Page| Piece {
        role: x.role.clone(),
        blocks: x.text.iter().map(|t| block(t)).collect(),
        ..Piece::new(section, kind, &x.title)
    };
    let mut pieces: Vec<Piece> = s.front.iter().map(|x| page("front", "page", x)).collect();
    for part in &s.parts {
        let mut pp = Piece::new("body", "part", &part.title);
        for c in &part.chapters {
            let mut cp = Piece::new("body", "chapter", &c.title);
            cp.kids = c
                .scenes
                .iter()
                .map(|x| Piece {
                    synopsis: x.synopsis.clone(),
                    blocks: x.text.iter().map(|t| block(t)).collect(),
                    ..Piece::new("body", "scene", &x.title)
                })
                .collect();
            pp.kids.push(cp);
        }
        pieces.push(pp);
    }
    pieces.extend(s.back.iter().map(|x| page("back", "page", x)));
    pieces.extend(s.notes.iter().map(|x| page("notes", "note", x)));
    let tx = p.conn.transaction()?;
    fill(&tx, &pieces, None)?;
    for e in &s.cast {
        crate::db::undo::write_entity(&tx, e)?;
    }
    let ids: Vec<i64> = {
        let mut q = tx.prepare("SELECT id FROM nodes WHERE kind='scene' ORDER BY id")?;
        q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    let mut it = ids.iter();
    let mut at = vec![];
    for c in s.parts.iter().flat_map(|p| &p.chapters) {
        let mut row = vec![];
        for x in &c.scenes {
            let Some(id) = it.next() else { break };
            tx.execute(
                "UPDATE nodes SET status=?2,label=?3,story_date=?4,pov=?5 WHERE id=?1",
                params![id, x.status, x.label, x.date, (x.pov > 0).then_some(x.pov)],
            )?;
            row.push(*id);
        }
        at.push(row);
    }
    for (e, c, sc) in &s.links {
        if let Some(id) = at.get(c.wrapping_sub(1)).and_then(|r| r.get(sc.wrapping_sub(1))) {
            let l = Link { entity: *e, node: *id, shown: true };
            tx.execute("INSERT INTO links(entity,node,shown) VALUES(?1,?2,?3)", params![l.entity, l.node, l.shown])?;
        }
    }
    // An invented writing record, so the record page shows what it is for. The sample is labelled as one.
    let day = 86_400_000;
    let total: i64 = tx.query_row("SELECT SUM(words) FROM nodes WHERE section='body'", [], |r| r.get(0))?;
    let mut left = total;
    for back in 1..120i64 {
        let seed = (back * 7919 + 13) % 101;
        if back > 9 && (seed % 5 == 0 || seed % 7 == 3) {
            continue;
        }
        let at = now() - back * day;
        // Written after supper, not all at the minute the sample was opened.
        let at = writing_day(at)
            .parse::<chrono::NaiveDate>()
            .ok()
            .and_then(|d| d.and_hms_opt(19 + (seed % 3) as u32, (seed * 7 % 60) as u32, 0))
            .and_then(|t| t.and_local_timezone(chrono::Local).earliest())
            .map_or(at, |t| t.timestamp_millis());
        let words = 260 + seed * 9;
        tx.execute(
            "INSERT INTO sessions(day,started,ended,added,removed) VALUES(?1,?2,?3,?4,?5)",
            params![writing_day(at), at, at + (18 + seed / 2) * 60_000, words, seed],
        )?;
        tx.execute("INSERT OR REPLACE INTO totals(day,words) VALUES(?1,?2)", params![writing_day(at), left])?;
        left = (left - words + seed).max(0);
    }
    set_meta(&tx, "goals", &s.goals)?;
    set_meta(&tx, "design", &s.design)?;
    tx.commit()?;
    Ok(p)
}
