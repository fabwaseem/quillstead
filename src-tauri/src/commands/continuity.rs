// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The second reader: contradictions, what the book says about everybody, and names it can suggest.
use super::State;
use crate::core::continuity::{self, Finding, Known, Newcomer, Scene, Who};
use crate::core::mentions;
use crate::db::project::{Entity, Project};
use crate::db::undo::Patch;
use crate::error::{AppError, Res};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Serialize)]
pub struct Slip {
    #[serde(flatten)]
    pub finding: Finding,
    /// The writer said this is meant.
    pub settled: bool,
}
#[derive(Serialize)]
pub struct Reading {
    pub slips: Vec<Slip>,
    pub known: Vec<Known>,
    pub scenes: usize,
    pub words: i64,
}

fn date(s: &str) -> Option<chrono::NaiveDate> {
    let s = s.trim();
    ["%Y-%m-%d", "%d %B %Y", "%B %d, %Y", "%B %d %Y", "%d %b %Y", "%d.%m.%Y"]
        .iter()
        .find_map(|f| chrono::NaiveDate::parse_from_str(s, f).ok())
}

pub struct Gathered {
    pub scenes: Vec<Scene>,
    pub cast: Vec<Entity>,
    pub present: HashMap<i64, Vec<usize>>,
    pub words: i64,
}
/// Everything in the body that goes into the finished book, in reading order.
pub fn gather(p: &Project) -> Res<Gathered> {
    let mut texts: HashMap<i64, String> = p.texts()?.into_iter().collect();
    let cast = p.entities()?;
    let nodes: Vec<_> = p.in_order("body")?.into_iter().filter(|n| n.kind == "scene" && n.include).collect();
    let words = nodes.iter().map(|n| n.words).sum();
    let scenes: Vec<Scene> = nodes
        .into_iter()
        .map(|n| Scene {
            id: n.id,
            text: texts.remove(&n.id).unwrap_or_default(),
            date: date(&n.story_date),
            pov: n.pov,
        })
        .collect();
    let order: HashMap<i64, usize> = scenes.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let pairs: Vec<(i64, String)> = scenes.iter().map(|s| (s.id, s.text.clone())).collect();
    let mut at: HashMap<i64, HashSet<usize>> = HashMap::new();
    for m in mentions::find(&pairs, &cast) {
        at.entry(m.entity).or_default().insert(order[&m.node]);
    }
    for l in p.links()? {
        if let Some(i) = order.get(&l.node) {
            let e = at.entry(l.entity).or_default();
            if l.shown {
                e.insert(*i)
            } else {
                e.remove(i)
            };
        }
    }
    let present = at
        .into_iter()
        .map(|(k, v)| {
            let mut v: Vec<usize> = v.into_iter().collect();
            v.sort_unstable();
            (k, v)
        })
        .collect();
    Ok(Gathered { scenes, cast, present, words })
}
pub fn people(cast: &[Entity]) -> Vec<Who> {
    cast.iter()
        .map(|e| Who {
            id: e.id,
            kind: e.kind.clone(),
            name: e.name.clone(),
            aliases: e.aliases.clone(),
            fields: e.fields.clone(),
        })
        .collect()
}
fn settled(p: &Project) -> Res<Vec<String>> {
    Ok(p.meta("settled")?.unwrap_or_default())
}

#[tauri::command(async)]
pub fn continuity(app: State) -> Res<Reading> {
    let (g, done) = app.with(|p| Ok((gather(p)?, settled(p)?)))?;
    let o = continuity::check(&g.scenes, &people(&g.cast), &g.present);
    let slips = o.findings.into_iter().map(|f| Slip { settled: done.contains(&f.key), finding: f }).collect();
    Ok(Reading { slips, known: o.known, scenes: g.scenes.len(), words: g.words })
}

/// Remembers in the book that something is meant, or forgets it again.
#[tauri::command(async)]
pub fn continuity_settle(app: State, key: String, settle: bool) -> Res<()> {
    if key.len() > 400 {
        return Err(AppError::internal("key too long"));
    }
    app.with(|p| {
        let mut all = settled(p)?;
        all.retain(|k| *k != key);
        if settle {
            all.push(key);
        }
        p.set_meta("settled", &all)
    })
}

#[tauri::command(async)]
pub fn names_find(app: State) -> Res<Vec<Newcomer>> {
    let g = app.with(|p| gather(p))?;
    let texts: Vec<&str> = g.scenes.iter().map(|s| s.text.as_str()).collect();
    Ok(continuity::discover(&texts, &people(&g.cast)))
}

#[derive(Deserialize)]
pub struct Chosen {
    pub name: String,
    pub aliases: Vec<String>,
    pub kind: String,
}
/// All at once, so that one undo takes them out again.
#[tauri::command(async)]
pub fn cast_add(app: State, people: Vec<Chosen>) -> Res<Patch> {
    if people.is_empty() || people.len() > 500 {
        return Err(AppError::new("name", "Nobody was chosen.", "Tick the names to add and try again."));
    }
    const COLORS: [&str; 9] = ["moss", "candle", "slate", "rose", "fern", "plum", "gold", "russet", "bark"];
    let list: Vec<Entity> = people
        .into_iter()
        .enumerate()
        .map(|(i, c)| Entity {
            id: 0,
            fields: if c.kind == "character" {
                ["Born", "Eyes", "Hair", "Wants", "Fears"].map(|k| (k.to_string(), String::new())).to_vec()
            } else {
                vec![]
            },
            kind: c.kind,
            name: c.name,
            aliases: c.aliases,
            color: COLORS[i % COLORS.len()].into(),
            summary: String::new(),
            notes: String::new(),
            pos: 0,
        })
        .collect();
    app.with(|p| p.entities_add(&list))
}

#[cfg(test)]
mod tests {
    #[test]
    fn story_dates() {
        for s in ["1905-05-02", "2 May 1905", "May 2, 1905", " 02.05.1905 "] {
            assert_eq!(super::date(s).map(|d| d.to_string()).as_deref(), Some("1905-05-02"), "{s}");
        }
        assert!(super::date("Tuesday").is_none());
    }
}
