// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! People, places and threads.
use super::State;
use super::scenes::Made;
use crate::core::mentions::{self, Mention};
use crate::db::project::Entity;
use crate::db::undo::Patch;
use crate::error::Res;

#[tauri::command(async)]
pub fn entity_save(app: State, entity: Entity) -> Res<Made> {
    app.with(|p| p.entity_save(&entity)).map(|(id, patch)| Made { id, patch })
}
#[tauri::command(async)]
pub fn entity_delete(app: State, id: i64) -> Res<Patch> {
    app.with(|p| p.entity_delete(id))
}
#[tauri::command(async)]
pub fn link_set(app: State, entity: i64, node: i64, shown: Option<bool>) -> Res<Patch> {
    app.with(|p| p.link(entity, node, shown))
}
#[tauri::command(async)]
pub fn mentions(app: State) -> Res<Vec<Mention>> {
    let (texts, cast) = app.with(|p| Ok((p.texts()?, p.entities()?)))?;
    Ok(mentions::find(&texts, &cast))
}
