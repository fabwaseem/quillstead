// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Scrivener projects, version 1, 2 and 3: the binder, texts, synopses and notes.
use super::bring::{Brought, Line, is_break};
use super::doc::{Block, Inline, plain};
use super::in_rtf;
use crate::db::structure::Piece;
use crate::error::{AppError, Res};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
struct Item {
    id: String,
    kind: String,
    title: String,
    include: bool,
    kids: Vec<Item>,
}

fn binder(xml: &str) -> Res<Vec<Item>> {
    let bad = || {
        AppError::new(
            "scriv",
            "The Scrivener binder could not be read.",
            "Open the project in Scrivener, save it, close it and try again.",
        )
    };
    let mut r = Reader::from_str(xml);
    let mut stack = vec![Item::default()];
    let mut field = String::new();
    loop {
        match r.read_event().map_err(|_| bad())? {
            Event::Start(e) => match e.local_name().as_ref() {
                "BinderItem" => {
                    let a =
                        |k: &str| e.attributes().flatten().find(|a| a.key.as_ref() == k).map(|a| a.value.into_owned());
                    stack.push(Item {
                        id: a("UUID").or(a("ID")).unwrap_or_default(),
                        kind: a("Type").unwrap_or_default(),
                        include: true,
                        ..Default::default()
                    });
                    if stack.len() > 200 {
                        return Err(bad());
                    }
                }
                n => field = n.to_string(),
            },
            Event::Text(t) => {
                if let Some(i) = stack.last_mut() {
                    let t = t.as_ref().to_string();
                    match field.as_str() {
                        "Title" => i.title.push_str(&t),
                        "IncludeInCompile" => i.include = t.trim() != "No",
                        _ => {}
                    }
                }
            }
            Event::GeneralRef(g) => {
                if let Some(i) = stack.last_mut().filter(|_| field == "Title") {
                    match g.as_ref() {
                        "amp" => i.title.push('&'),
                        "lt" => i.title.push('<'),
                        "gt" => i.title.push('>'),
                        "quot" => i.title.push('"'),
                        "apos" => i.title.push('\''),
                        _ => i.title.extend(g.resolve_char_ref().ok().flatten()),
                    }
                }
            }
            Event::End(e) if e.local_name().as_ref() == "BinderItem" => {
                let i = stack.pop().ok_or_else(bad)?;
                stack.last_mut().ok_or_else(bad)?.kids.push(i);
            }
            Event::End(_) => field.clear(),
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err(bad());
    }
    Ok(stack.pop().map(|s| s.kids).unwrap_or_default())
}

struct Files {
    root: PathBuf,
    missing: usize,
}

impl Files {
    fn read(&self, id: &str, name3: &str, name2: &str) -> Option<Vec<u8>> {
        // The id comes from the project file, so it must not lead out of the project.
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return None;
        }
        [self.root.join("Files/Data").join(id).join(name3), self.root.join("Files/Docs").join(format!("{id}{name2}"))]
            .into_iter()
            .find_map(|p| std::fs::read(p).ok())
    }
    fn blocks(&mut self, id: &str) -> Vec<Block> {
        let lines = match self.read(id, "content.rtf", ".rtf") {
            Some(b) if b.is_empty() => vec![],
            Some(b) => in_rtf::read(&b).unwrap_or_else(|_| {
                self.missing += 1;
                vec![]
            }),
            None => self
                .read(id, "content.txt", ".txt")
                .map(|b| super::bring::from_text(&String::from_utf8_lossy(&b)))
                .unwrap_or_default(),
        };
        let mut v: Vec<Block> = lines
            .into_iter()
            .filter_map(|l| match l {
                Line::Text(b) => Some(if is_break(&b) { Block::Rule } else { b }),
                Line::Head(_, s) => Some(Block::Heading { level: 1, runs: vec![super::doc::text(s)] }),
                Line::Page => None,
            })
            .filter(|b| {
                !b.runs().iter().all(|r| matches!(r, Inline::Text(t, _) if t.trim().is_empty())) || *b == Block::Rule
            })
            .collect();
        v.dedup_by(|a, b| *a == Block::Rule && *b == Block::Rule);
        v
    }
    fn text(&self, id: &str, name3: &str, name2: &str) -> String {
        self.read(id, name3, name2).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default()
    }
    fn notes(&self, id: &str) -> String {
        self.read(id, "notes.rtf", "_notes.rtf")
            .and_then(|b| in_rtf::read(&b).ok())
            .map(|l| {
                l.iter()
                    .filter_map(|l| if let Line::Text(b) = l { Some(plain(std::slice::from_ref(b))) } else { None })
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .to_string()
            })
            .unwrap_or_default()
    }
}

fn depth(i: &Item) -> usize {
    1 + i.kids.iter().map(depth).max().unwrap_or(0)
}

fn scene(f: &mut Files, i: &Item) -> Piece {
    let mut p = Piece::new("body", "scene", &i.title);
    p.blocks = f.blocks(&i.id);
    p.synopsis = f.text(&i.id, "synopsis.txt", "_synopsis.txt");
    p.notes = f.notes(&i.id);
    p
}

/// Everything below a chapter, in order, as its scenes.
fn scenes(f: &mut Files, i: &Item, out: &mut Vec<Piece>) {
    for k in &i.kids {
        let s = scene(f, k);
        if !(!k.kids.is_empty() && s.blocks.is_empty()) {
            out.push(s);
        }
        scenes(f, k, out);
    }
}

fn chapter(f: &mut Files, i: &Item) -> Piece {
    let (t, numbered) = super::bring::chapter_title(&i.title);
    let mut c = Piece::new("body", "chapter", t);
    c.numbered = numbered;
    let own = scene(f, i);
    c.synopsis = own.synopsis.clone();
    c.notes = own.notes.clone();
    if !own.blocks.is_empty() || i.kids.is_empty() {
        c.kids.push(Piece { title: String::new(), synopsis: String::new(), notes: String::new(), ..own });
    }
    scenes(f, i, &mut c.kids);
    c
}

fn notes(f: &mut Files, i: &Item) -> Piece {
    let folder = !i.kids.is_empty() || i.kind.contains("Folder");
    let mut p = Piece::new(
        "notes",
        if folder { "folder" } else { "note" },
        if i.title.is_empty() { "Untitled" } else { &i.title },
    );
    p.synopsis = f.text(&i.id, "synopsis.txt", "_synopsis.txt");
    let blocks = f.blocks(&i.id);
    if folder {
        if !blocks.is_empty() {
            let mut own = Piece::new("notes", "note", &i.title);
            own.blocks = blocks;
            p.kids.push(own);
        }
        p.kids.extend(i.kids.iter().map(|k| notes(f, k)));
    } else {
        p.blocks = blocks;
    }
    p
}

/// `path` is the `.scriv` folder or the `.scrivx` file inside it.
pub fn read(path: &Path) -> Res<Brought> {
    let root = if path.is_dir() { path.to_path_buf() } else { path.parent().unwrap_or(path).to_path_buf() };
    let x = std::fs::read_dir(&root)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("scrivx")))
        .ok_or_else(|| {
            AppError::new(
                "scriv",
                "There is no Scrivener project in that folder.",
                "Choose the .scrivx file inside the folder whose name ends in .scriv.",
            )
        })?;
    let items = binder(&String::from_utf8_lossy(&std::fs::read(&x)?))?;
    let mut f = Files { root, missing: 0 };
    let mut out =
        Brought { title: x.file_stem().unwrap_or_default().to_string_lossy().into_owned(), ..Default::default() };
    let mut left_out = 0;
    for i in &items {
        match i.kind.as_str() {
            "DraftFolder" => {
                // Loose documents next to folders are chapters. When every folder holds folders, the top level is parts.
                let deep = i.kids.iter().map(depth).max().unwrap_or(1);
                let flat = i.kids.iter().all(|k| k.kids.is_empty());
                if flat
                    && i.kids.len() > 1
                    && !i
                        .kids
                        .iter()
                        .any(|k| k.kind.contains("Folder") || k.title.to_lowercase().starts_with("chapter"))
                {
                    let mut c = Piece::new("body", "chapter", "");
                    scenes(&mut f, i, &mut c.kids);
                    out.pieces.push(c);
                    continue;
                }
                for k in &i.kids {
                    left_out += usize::from(!k.include);
                    if deep >= 3 && k.kids.iter().any(|g| !g.kids.is_empty()) {
                        let mut p = Piece::new("body", "part", &k.title);
                        let own = scene(&mut f, k);
                        p.synopsis = own.synopsis.clone();
                        if !own.blocks.is_empty() {
                            let mut c = Piece::new("body", "chapter", "");
                            c.numbered = false;
                            c.kids.push(Piece { title: String::new(), ..own });
                            p.kids.push(c);
                        }
                        p.kids.extend(k.kids.iter().map(|c| chapter(&mut f, c)));
                        out.pieces.push(p);
                    } else {
                        out.pieces.push(chapter(&mut f, k));
                    }
                }
            }
            "TrashFolder" => {}
            _ => {
                let n = notes(&mut f, i);
                if n.words() > 0 || !n.kids.is_empty() {
                    out.pieces.push(n);
                }
            }
        }
    }
    if f.missing > 0 {
        out.warnings.push(format!(
            "{} document{} could not be read and came in empty.",
            f.missing,
            if f.missing == 1 { "" } else { "s" }
        ));
    }
    if left_out > 0 {
        out.warnings.push(
            "Items marked “don’t compile” in Scrivener are included. Leave them out in the binder if you like.".into(),
        );
    }
    Ok(out)
}
