// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The whole book in reading order, cleaned and ready to be set or exported.
use super::doc::{self, Block};
use crate::db::project::{Book, Node, Project};
use crate::error::{AppError, Res};

#[derive(Debug, Clone, Default)]
pub struct Manuscript {
    pub book: Book,
    pub front: Vec<Matter>,
    pub body: Vec<Item>,
    pub back: Vec<Matter>,
    pub words: i64,
}

#[derive(Debug, Clone)]
pub struct Matter {
    pub role: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone)]
pub enum Item {
    Part { number: usize, title: String },
    Chapter(Chapter),
}

#[derive(Debug, Clone)]
pub struct Chapter {
    pub id: i64,
    /// Absent for a prologue and anything else the writer left unnumbered.
    pub number: Option<usize>,
    pub title: String,
    pub scenes: Vec<Vec<Block>>,
}

impl Manuscript {
    pub fn chapters(&self) -> impl Iterator<Item = &Chapter> {
        self.body.iter().filter_map(|i| if let Item::Chapter(c) = i { Some(c) } else { None })
    }
}

/// `raw` keeps comments and revision marks for a manuscript that goes to an editor.
pub fn gather(p: &Project, raw: bool) -> Res<Manuscript> {
    let read = |n: &Node| -> Res<Vec<Block>> {
        let b = doc::parse(&p.doc(n.id)?).ok_or_else(|| AppError::internal("stored scene does not parse"))?;
        Ok(if raw { b } else { doc::clean(&b) })
    };
    let empty = |b: &[Block]| b.iter().all(|b| b.runs().is_empty());
    let mut m = Manuscript { book: p.book()?, ..Default::default() };
    for (section, to) in [("front", &mut m.front), ("back", &mut m.back)] {
        for n in p.in_order(section)? {
            let blocks = read(&n)?;
            // Pages that write themselves are always there; an empty dedication is not.
            let own = matches!(n.role.as_str(), "title" | "half" | "copyright" | "contents");
            if n.include && (own || !empty(&blocks)) {
                to.push(Matter { role: n.role, title: n.title, blocks });
            }
        }
    }
    let nodes = p.in_order("body")?;
    let hidden = |n: &Node| {
        let mut at = Some(n);
        while let Some(x) = at {
            if !x.include {
                return true;
            }
            at = x.parent.and_then(|p| nodes.iter().find(|n| n.id == p));
        }
        false
    };
    let (mut parts, mut chapters) = (0, 0);
    for n in &nodes {
        if hidden(n) {
            continue;
        }
        match n.kind.as_str() {
            "part" => {
                parts += 1;
                m.body.push(Item::Part { number: parts, title: n.title.clone() });
            }
            "chapter" => {
                let mut scenes = vec![];
                for s in nodes.iter().filter(|s| s.parent == Some(n.id) && !hidden(s)) {
                    let b = read(s)?;
                    if !empty(&b) {
                        m.words += doc::count_words(&doc::plain(&b));
                        scenes.push(b);
                    }
                }
                if scenes.is_empty() {
                    continue;
                }
                if n.numbered {
                    chapters += 1;
                }
                m.body.push(Item::Chapter(Chapter {
                    id: n.id,
                    number: n.numbered.then_some(chapters),
                    title: n.title.clone(),
                    scenes,
                }));
            }
            _ => {}
        }
    }
    // A part whose chapters are all empty would be a page with nothing after it.
    let body = std::mem::take(&mut m.body);
    let n = body.len();
    for (i, it) in body.iter().enumerate() {
        if matches!(it, Item::Part { .. }) && (i + 1 == n || matches!(body[i + 1], Item::Part { .. })) {
            continue;
        }
        m.body.push(it.clone());
    }
    Ok(m)
}

pub fn require_text(m: &Manuscript) -> Res<()> {
    if m.chapters().next().is_none() {
        return Err(AppError::new(
            "empty",
            "There is nothing to print yet.",
            "Write something in a chapter that is included in the book.",
        ));
    }
    Ok(())
}

pub fn roman(mut n: usize) -> String {
    let mut s = String::new();
    for (v, r) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

pub fn in_words(n: usize) -> String {
    const ONES: [&str; 20] = [
        "Zero",
        "One",
        "Two",
        "Three",
        "Four",
        "Five",
        "Six",
        "Seven",
        "Eight",
        "Nine",
        "Ten",
        "Eleven",
        "Twelve",
        "Thirteen",
        "Fourteen",
        "Fifteen",
        "Sixteen",
        "Seventeen",
        "Eighteen",
        "Nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety"];
    match n {
        0..20 => ONES[n].into(),
        20..100 if n.is_multiple_of(10) => TENS[n / 10].into(),
        20..100 => format!("{}-{}", TENS[n / 10], ONES[n % 10].to_lowercase()),
        _ => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers() {
        assert_eq!(super::roman(1994), "MCMXCIV");
        assert_eq!(
            (super::in_words(7), super::in_words(42), super::in_words(100)),
            ("Seven".into(), "Forty-two".into(), "100".into())
        );
    }
}
