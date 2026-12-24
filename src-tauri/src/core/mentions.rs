// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Who is named where. Names match as whole words and keep their capitals,
//! so Will the gardener is not found in "will".
use crate::db::project::Entity;
use aho_corasick::{AhoCorasick, MatchKind};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mention {
    pub entity: i64,
    pub node: i64,
    pub count: usize,
    /// The words around the first one.
    pub near: String,
}

pub fn find(texts: &[(i64, String)], cast: &[Entity]) -> Vec<Mention> {
    let mut names: Vec<(String, i64)> = vec![];
    for e in cast {
        for n in std::iter::once(&e.name).chain(&e.aliases) {
            let n = n.trim();
            if n.chars().count() > 1 {
                names.push((n.replace('’', "'"), e.id));
            }
        }
    }
    let Ok(ac) = AhoCorasick::builder().match_kind(MatchKind::LeftmostLongest).build(names.iter().map(|n| &n.0)) else {
        return vec![];
    };
    let mut out: Vec<Mention> = vec![];
    for (node, text) in texts {
        let t = text.replace('’', "'");
        let from = out.len();
        for m in ac.find_iter(&t) {
            let word = |c: char| c.is_alphanumeric();
            if t[..m.start()].chars().next_back().is_some_and(word) || t[m.end()..].chars().next().is_some_and(word) {
                continue;
            }
            // Two people can share a surname; both are possible here.
            let hit = &names[m.pattern().as_usize()].0;
            for (_, id) in names.iter().filter(|n| n.0 == *hit) {
                match out[from..].iter_mut().find(|x| x.entity == *id) {
                    Some(x) => x.count += 1,
                    None => {
                        let a = t[..m.start()].char_indices().rev().nth(40).map_or(0, |(i, _)| i);
                        let b = t[m.end()..].char_indices().nth(60).map_or(t.len(), |(i, _)| m.end() + i);
                        out.push(Mention {
                            entity: *id,
                            node: *node,
                            count: 1,
                            near: t[a..b].replace('\n', " ").replace('\'', "’"),
                        });
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_words_and_longest_names() {
        let e = |id, name: &str, a: &[&str]| Entity {
            id,
            kind: "character".into(),
            name: name.into(),
            aliases: a.iter().map(|s| s.to_string()).collect(),
            color: String::new(),
            summary: String::new(),
            notes: String::new(),
            fields: vec![],
            pos: 0,
        };
        let cast = [e(1, "Mary Lennox", &["Mary", "Mistress Mary"]), e(2, "Will", &[]), e(3, "Mary’s garden", &[])];
        let t = vec![(9, "Mistress Mary will go. Mary’s garden. Mary’s hat; Maryland. Will!".to_string())];
        let m = find(&t, &cast);
        let n = |id| m.iter().find(|m| m.entity == id).map_or(0, |m| m.count);
        assert_eq!((n(1), n(2), n(3)), (2, 1, 1));
    }
}
