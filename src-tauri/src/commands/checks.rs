// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Spelling, repeated words and the writing record.
use super::{App, State};
use crate::core::checks::{self, Echo, Report};
use crate::error::Res;
use crate::platform::{self, Slip};
use serde::Serialize;
use std::collections::HashSet;

fn names(app: &App) -> Res<HashSet<String>> {
    app.with(|p| {
        Ok(p.entities()?
            .iter()
            .flat_map(|e| std::iter::once(&e.name).chain(&e.aliases))
            .flat_map(|n| n.split_whitespace().map(|w| w.to_lowercase().replace('’', "'")))
            .collect())
    })
}

#[tauri::command(async)]
pub fn spell_languages() -> Res<Vec<String>> {
    platform::speller().languages()
}
#[tauri::command(async)]
pub fn spell_check(lang: String, texts: Vec<String>) -> Res<Vec<Vec<Slip>>> {
    platform::speller().check(&lang, &texts)
}
#[tauri::command(async)]
pub fn spell_suggest(lang: String, word: String) -> Res<Vec<String>> {
    platform::speller().suggest(&lang, &word)
}

#[tauri::command(async)]
pub fn echoes(app: State, id: i64, within: usize) -> Res<Vec<Echo>> {
    let text = app.with(|p| Ok(p.texts()?.into_iter().find(|(i, _)| *i == id).map(|t| t.1).unwrap_or_default()))?;
    Ok(checks::echoes(&text, &names(&app)?, within.clamp(5, 400)))
}
#[tauri::command(async)]
pub fn habits(app: State) -> Res<Report> {
    let texts = app.with(|p| {
        let body: HashSet<i64> = p.in_order("body")?.iter().map(|n| n.id).collect();
        Ok(p.texts()?.into_iter().filter(|(i, _)| body.contains(i)).collect::<Vec<_>>())
    })?;
    Ok(checks::report(&texts, &names(&app)?))
}

#[derive(Serialize)]
pub struct Sitting {
    pub day: String,
    pub started: i64,
    pub ended: i64,
    pub added: i64,
    pub removed: i64,
}
#[derive(Serialize)]
pub struct Record {
    pub sittings: Vec<Sitting>,
    pub totals: Vec<(String, i64)>,
    pub today: String,
}
#[tauri::command(async)]
pub fn record(app: State) -> Res<Record> {
    app.with(|p| {
        let mut q =
            p.conn.prepare("SELECT day,started,ended,added,removed FROM sessions ORDER BY started DESC LIMIT 5000")?;
        let sittings = q
            .query_map([], |r| {
                Ok(Sitting {
                    day: r.get(0)?,
                    started: r.get(1)?,
                    ended: r.get(2)?,
                    added: r.get(3)?,
                    removed: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut q = p.conn.prepare("SELECT day,words FROM totals ORDER BY day")?;
        let totals = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(Record { sittings, totals, today: crate::db::project::writing_day(crate::db::project::now()) })
    })
}
