// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Writes one scene over and over and reports each save once it is confirmed.
//! `tests/crash.rs` kills it at random moments.
use quillstead_lib::db::project::Project;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut p = Project::open(std::path::Path::new(&args[1])).expect("open");
    let scenes: Vec<i64> =
        p.in_order("body").expect("order").iter().filter(|n| n.kind == "scene").map(|n| n.id).collect();
    let mut n: i64 = args[2].parse().expect("start");
    let mut out = std::io::stdout().lock();
    loop {
        n += 1;
        let id = scenes[n as usize % scenes.len()];
        // Different lengths, so pages are allocated and freed all the time.
        let body = "word ".repeat((n as usize * 7919) % 9000);
        let doc = serde_json::json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":format!("{n} {body}END{n}")}]}]});
        let rev = p.node(id).expect("node").rev;
        p.save_doc(id, &doc.to_string(), rev, 0).expect("save");
        writeln!(out, "{id} {n}").expect("report");
        out.flush().expect("flush");
        if n % 25 == 0 {
            p.backup(&std::path::Path::new(&args[1]).with_extension("backups"), "timer").expect("backup");
        }
    }
}
