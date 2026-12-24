// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Markdown and plain text: the formats that will still open in fifty years.
use super::doc::{Align, Block, Inline, Marks};
use super::manuscript::{Item, Manuscript, Matter};
use super::out_typst::submission_title;
use std::fmt::Write;

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>') {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

fn emphasis(t: &str, m: &Marks) -> String {
    let w = match (m.strong, m.em) {
        (true, true) => "***",
        (true, false) => "**",
        (false, true) => "*",
        _ => return esc(t),
    };
    // Markdown wants the stars to touch the words.
    let core = t.trim();
    if core.is_empty() {
        return t.into();
    }
    let lead = &t[..t.len() - t.trim_start().len()];
    let tail = &t[t.trim_end().len()..];
    format!("{lead}{w}{}{w}{tail}", esc(core))
}

fn blocks(bs: &[Block], o: &mut String, notes: &mut Vec<String>) {
    for b in bs {
        match b {
            Block::Rule => o.push_str("* * *\n\n"),
            Block::Heading { runs, level } => {
                let _ = writeln!(o, "{} {}\n", "#".repeat(3 + usize::from((*level).min(2))), line(runs, notes));
            }
            Block::Para { quote, runs, .. } => {
                let mut l = line(runs, notes);
                // A line that would start a list or heading by accident.
                if l.starts_with(['#', '-', '+'])
                    || l.split_once(['.', ')'])
                        .is_some_and(|(a, _)| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()))
                {
                    let at = l.find(['#', '-', '+', '.', ')']).unwrap_or(0);
                    l.insert(at, '\\');
                }
                if *quote {
                    l = format!("> {}", l.replace('\n', "\n> "));
                }
                let _ = writeln!(o, "{l}\n");
            }
        }
    }
}

fn line(runs: &[Inline], notes: &mut Vec<String>) -> String {
    runs.iter()
        .map(|r| match r {
            Inline::Text(t, m) => emphasis(t, m),
            Inline::Break => "\\\n".into(),
            Inline::Footnote(t, _) => {
                notes.push(t.clone());
                format!("[^{}]", notes.len())
            }
        })
        .collect()
}

pub fn markdown(m: &Manuscript) -> String {
    let mut o = format!("# {}\n\n", esc(&m.book.title));
    if !m.book.author.is_empty() {
        let _ = writeln!(o, "by {}\n", esc(&m.book.author));
    }
    let mut notes = vec![];
    let matter = |p: &Matter, o: &mut String, notes: &mut Vec<String>| {
        if p.blocks.iter().any(|b| !b.runs().is_empty()) {
            let _ = writeln!(o, "## {}\n", esc(&p.title));
            blocks(&p.blocks, o, notes);
        }
    };
    m.front.iter().for_each(|p| matter(p, &mut o, &mut notes));
    for it in &m.body {
        match it {
            Item::Part { title, .. } => {
                let _ = writeln!(o, "# {}\n", esc(title));
            }
            Item::Chapter(c) => {
                let _ = writeln!(o, "## {}\n", esc(&submission_title(c)));
                for (i, s) in c.scenes.iter().enumerate() {
                    if i > 0 {
                        o.push_str("* * *\n\n");
                    }
                    blocks(s, &mut o, &mut notes);
                }
            }
        }
    }
    m.back.iter().for_each(|p| matter(p, &mut o, &mut notes));
    for (i, n) in notes.iter().enumerate() {
        let _ = writeln!(o, "[^{}]: {n}\n", i + 1);
    }
    o
}

pub fn text(m: &Manuscript) -> String {
    let mut o = format!("{}\r\n{}\r\n\r\n", m.book.title, m.book.author);
    let mut notes = vec![];
    let put = |bs: &[Block], o: &mut String, notes: &mut Vec<String>| {
        for b in bs {
            let l: String = b
                .runs()
                .iter()
                .map(|r| match r {
                    Inline::Text(t, _) => t.clone(),
                    Inline::Break => "\r\n".into(),
                    Inline::Footnote(t, _) => {
                        notes.push(t.replace('*', ""));
                        format!("[{}]", notes.len())
                    }
                })
                .collect();
            let l = if matches!(b, Block::Rule) { "* * *".into() } else { l };
            let l = if matches!(b, Block::Para { align: Align::Center, .. } | Block::Rule) {
                format!("{:>w$}", l, w = (72 + l.chars().count()) / 2)
            } else {
                l
            };
            let _ = write!(o, "{l}\r\n\r\n");
        }
    };
    m.front.iter().filter(|p| p.role != "copyright").for_each(|p| put(&p.blocks, &mut o, &mut notes));
    for it in &m.body {
        match it {
            Item::Part { title, .. } => {
                let _ = write!(o, "\r\n\r\n{}\r\n\r\n", title.to_uppercase());
            }
            Item::Chapter(c) => {
                let _ = write!(o, "\r\n\r\n{}\r\n\r\n", submission_title(c));
                for (i, s) in c.scenes.iter().enumerate() {
                    if i > 0 {
                        put(&[Block::Rule], &mut o, &mut notes);
                    }
                    put(s, &mut o, &mut notes);
                }
            }
        }
    }
    m.back.iter().for_each(|p| put(&p.blocks, &mut o, &mut notes));
    for (i, n) in notes.iter().enumerate() {
        let _ = write!(o, "[{}] {n}\r\n", i + 1);
    }
    o
}
