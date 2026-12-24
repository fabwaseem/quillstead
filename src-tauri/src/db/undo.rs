// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Undo for everything outside the text itself: moving, renaming, splitting, deleting, replacing.
//! Each step remembers the rows it changed, before and after.
use super::project::{Entity, Link, NODE_COLS, Node, Project, entities, links, nodes, now, snapshot};
use crate::error::{AppError, Res};
use rusqlite::{Connection, Transaction, params};
use serde::Serialize;
use std::collections::BTreeMap;

const DEPTH: usize = 100;

#[derive(Debug, Clone, PartialEq)]
struct Doc {
    doc: String,
    text: String,
    words: i64,
}

#[derive(Default, Clone)]
struct State {
    nodes: BTreeMap<i64, Node>,
    entities: BTreeMap<i64, Entity>,
    links: BTreeMap<(i64, i64), Link>,
}

/// Which link, before and after.
type LinkStep = ((i64, i64), Option<Link>, Option<Link>);

pub struct Step {
    label: String,
    nodes: Vec<(i64, Option<Node>, Option<Node>)>,
    entities: Vec<(i64, Option<Entity>, Option<Entity>)>,
    links: Vec<LinkStep>,
    /// Text a step replaced: before, after.
    docs: BTreeMap<i64, (Option<Doc>, Option<Doc>)>,
}

#[derive(Default)]
pub struct Undo {
    back: Vec<Step>,
    forward: Vec<Step>,
}

/// What changed, for the interface to apply to its own copy.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    pub nodes: Vec<Node>,
    pub removed: Vec<i64>,
    pub entities: Vec<Entity>,
    pub entities_removed: Vec<i64>,
    pub links: Option<Vec<Link>>,
    /// Scenes whose text changed underneath an open editor.
    pub docs: Vec<i64>,
    pub undo: Option<String>,
    pub redo: Option<String>,
}

pub struct Op<'a> {
    pub tx: &'a Transaction<'a>,
    docs: BTreeMap<i64, Option<Doc>>,
}

fn read_doc(c: &Connection, id: i64) -> Res<Option<Doc>> {
    use rusqlite::OptionalExtension;
    Ok(c.query_row("SELECT doc,text,words FROM nodes WHERE id=?1", [id], |r| {
        Ok(Doc { doc: r.get(0)?, text: r.get(1)?, words: r.get(2)? })
    })
    .optional()?)
}

impl Op<'_> {
    /// Replace a scene's text, keeping the old text as an automatic snapshot.
    pub fn set_doc(&mut self, id: i64, json: &str, reason: &str) -> Res<()> {
        let blocks = crate::core::doc::parse(json).ok_or_else(|| AppError::internal("bad document in operation"))?;
        let text = crate::core::doc::plain(&blocks);
        let words = crate::core::doc::count_words(&text);
        let old = read_doc(self.tx, id)?;
        if old.as_ref().is_some_and(|d| d.words > 0) {
            snapshot(self.tx, id, reason, true)?;
        }
        self.docs.entry(id).or_insert(old);
        self.tx.execute(
            "UPDATE nodes SET doc=?2,text=?3,words=?4,modified=?5,rev=rev+1 WHERE id=?1",
            params![id, json, text, words, now()],
        )?;
        Ok(())
    }
}

fn read(c: &Connection) -> Res<State> {
    Ok(State {
        nodes: nodes(c)?.into_iter().map(|n| (n.id, n)).collect(),
        entities: entities(c)?.into_iter().map(|e| (e.id, e)).collect(),
        links: links(c)?.into_iter().map(|l| ((l.entity, l.node), l)).collect(),
    })
}

fn diff<K: Ord + Copy, V: PartialEq + Clone>(a: &BTreeMap<K, V>, b: &BTreeMap<K, V>) -> Vec<(K, Option<V>, Option<V>)> {
    let mut out = vec![];
    for (k, v) in a {
        match b.get(k) {
            Some(w) if w == v => {}
            w => out.push((*k, Some(v.clone()), w.cloned())),
        }
    }
    for (k, w) in b {
        if !a.contains_key(k) {
            out.push((*k, None, Some(w.clone())));
        }
    }
    out
}

fn write_node(tx: &Connection, n: &Node) -> Res<()> {
    let known = tx.execute(
        "UPDATE nodes SET parent=?2,section=?3,kind=?4,role=?5,pos=?6,title=?7,synopsis=?8,notes=?9,status=?10,label=?11,pov=?12,story_date=?13,target=?14,include=?15,numbered=?16,trashed=?17 WHERE id=?1",
        params![n.id, n.parent, n.section, n.kind, n.role, n.pos, n.title, n.synopsis, n.notes, n.status, n.label, n.pov, n.story_date, n.target, n.include, n.numbered, n.trashed],
    )?;
    if known == 0 {
        tx.execute(
            &format!("INSERT INTO nodes({NODE_COLS},doc) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)"),
            params![n.id, n.parent, n.section, n.kind, n.role, n.pos, n.title, n.synopsis, n.notes, n.status, n.label, n.pov, n.story_date, n.target, n.include, n.numbered, n.trashed, 0, n.modified, n.rev, crate::core::doc::EMPTY],
        )?;
    }
    Ok(())
}

pub fn write_entity(tx: &Connection, e: &Entity) -> Res<()> {
    tx.execute(
        "INSERT INTO entities(id,kind,name,aliases,color,summary,notes,fields,pos) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT(id) DO UPDATE SET kind=excluded.kind,name=excluded.name,aliases=excluded.aliases,color=excluded.color,summary=excluded.summary,notes=excluded.notes,fields=excluded.fields,pos=excluded.pos",
        params![e.id, e.kind, e.name, serde_json::to_string(&e.aliases)?, e.color, e.summary, e.notes, serde_json::to_string(&e.fields)?, e.pos],
    )?;
    Ok(())
}

impl Project {
    /// Run a change as one transaction and one undo step.
    pub fn op<T>(&mut self, label: &str, f: impl FnOnce(&mut Op) -> Res<T>) -> Res<(T, Patch)> {
        let tx = self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let before = read(&tx)?;
        let mut op = Op { tx: &tx, docs: BTreeMap::new() };
        let value = f(&mut op)?;
        let docs = op.docs;
        let after = read(&tx)?;
        let mut step = Step {
            label: label.into(),
            nodes: diff(&before.nodes, &after.nodes),
            entities: diff(&before.entities, &after.entities),
            links: diff(&before.links, &after.links),
            docs: BTreeMap::new(),
        };
        for (id, old) in docs {
            step.docs.insert(id, (old, read_doc(&tx, id)?));
        }
        tx.commit()?;
        if step.nodes.is_empty() && step.entities.is_empty() && step.links.is_empty() && step.docs.is_empty() {
            return Ok((value, self.labels(Patch::default())));
        }
        let patch = self.patch_of(&step, true)?;
        self.undo.back.push(step);
        if self.undo.back.len() > DEPTH {
            self.undo.back.remove(0);
        }
        self.undo.forward.clear();
        Ok((value, self.labels(patch)))
    }

    fn labels(&self, mut p: Patch) -> Patch {
        p.undo = self.undo.back.last().map(|s| s.label.clone());
        p.redo = self.undo.forward.last().map(|s| s.label.clone());
        p
    }
    pub fn undo_labels(&self) -> Patch {
        self.labels(Patch::default())
    }

    fn patch_of(&self, s: &Step, forward: bool) -> Res<Patch> {
        let mut p = Patch { docs: s.docs.keys().copied().collect(), ..Default::default() };
        let now: BTreeMap<i64, Node> = self.nodes()?.into_iter().map(|n| (n.id, n)).collect();
        for (id, ..) in &s.nodes {
            match now.get(id) {
                Some(n) => p.nodes.push(n.clone()),
                None => p.removed.push(*id),
            }
        }
        for (id, a, b) in &s.entities {
            match if forward { b } else { a } {
                Some(e) => p.entities.push(e.clone()),
                None => p.entities_removed.push(*id),
            }
        }
        if !s.links.is_empty() {
            p.links = Some(self.links()?);
        }
        Ok(p)
    }

    pub fn undo_step(&mut self, forward: bool) -> Res<Patch> {
        let Some(step) = (if forward { self.undo.forward.pop() } else { self.undo.back.pop() }) else {
            return Ok(self.undo_labels());
        };
        match self.apply(&step, forward) {
            Ok(()) => {
                let p = self.patch_of(&step, forward)?;
                if forward { &mut self.undo.back } else { &mut self.undo.forward }.push(step);
                Ok(self.labels(p))
            }
            Err(e) => {
                if forward { &mut self.undo.forward } else { &mut self.undo.back }.push(step);
                Err(e)
            }
        }
    }

    fn apply(&mut self, s: &Step, forward: bool) -> Res<()> {
        let tx = self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let gone: std::collections::BTreeSet<i64> =
            s.nodes.iter().filter(|(_, b, a)| if forward { a } else { b }.is_none()).map(|(id, ..)| *id).collect();
        for (_, before, after) in &s.nodes {
            if let Some(n) = if forward { after } else { before } {
                write_node(&tx, n)?;
            }
        }
        for (id, (before, after)) in &s.docs {
            let (from, to) = if forward { (before, after) } else { (after, before) };
            let Some(to) = to else { continue };
            // Text typed after the step stays reachable.
            if read_doc(&tx, *id)?.as_ref() != from.as_ref() {
                if gone.contains(id) {
                    continue;
                }
                snapshot(&tx, *id, if forward { "Before redo" } else { "Before undo" }, true)?;
            }
            tx.execute(
                "UPDATE nodes SET doc=?2,text=?3,words=?4,modified=?5,rev=rev+1 WHERE id=?1",
                params![id, to.doc, to.text, to.words, now()],
            )?;
        }
        for id in &gone {
            // Taking back "New scene" must not take back what was written in it since.
            let kept = tx.execute("UPDATE nodes SET trashed=?2 WHERE id=?1 AND words>0", params![id, now()])?;
            if kept == 0 {
                tx.execute("DELETE FROM nodes WHERE id=?1", [id])?;
            }
        }
        for (id, before, after) in &s.entities {
            match if forward { after } else { before } {
                Some(e) => write_entity(&tx, e)?,
                None => {
                    tx.execute("DELETE FROM entities WHERE id=?1", [id])?;
                }
            }
        }
        for ((e, n), before, after) in &s.links {
            match if forward { after } else { before } {
                Some(l) => tx.execute("INSERT INTO links(entity,node,shown) VALUES(?1,?2,?3) ON CONFLICT(entity,node) DO UPDATE SET shown=excluded.shown", params![l.entity, l.node, l.shown])?,
                None => tx.execute("DELETE FROM links WHERE entity=?1 AND node=?2", params![e, n])?,
            };
        }
        tx.commit()?;
        Ok(())
    }
}
