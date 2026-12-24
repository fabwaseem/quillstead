// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Kills a writing process at random moments and checks that no confirmed save is ever lost.
use quillstead_lib::db::{backup, project::*, structure::*};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

fn book(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("Crash test.quillstead");
    let mut p = Project::create(&path, &Book { title: "Crash test".into(), ..Default::default() }).unwrap();
    let mut ch = Piece::new("body", "chapter", "One");
    ch.kids = (0..5).map(|_| Piece::new("body", "scene", "")).collect();
    p.fill(&[ch]).unwrap();
    path
}

#[test]
fn killed_while_writing() {
    let rounds: usize = std::env::var("CRASH_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(40);
    let dir = tempfile::tempdir().unwrap();
    let path = book(dir.path());
    let mut exe = std::env::current_exe().unwrap();
    // Up from the test program to `target\debug`, wherever Cargo puts tests.
    while !exe.join("examples").is_dir() {
        assert!(exe.pop(), "run `cargo build --example crash_writer` first");
    }
    let exe = exe.join("examples").join(format!("crash_writer{}", std::env::consts::EXE_SUFFIX));
    let (mut n, mut saves, mut hot) = (0i64, 0usize, 0usize);
    for round in 0..rounds {
        let mut child = Command::new(&exe).arg(&path).arg(n.to_string()).stdout(Stdio::piped()).spawn().unwrap();
        let out = child.stdout.take().unwrap();
        let reader = std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).collect::<Vec<_>>());
        let jitter = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().subsec_nanos() as u64 % 400;
        std::thread::sleep(Duration::from_millis(150 + jitter));
        child.kill().unwrap();
        child.wait().unwrap();
        let lines = reader.join().unwrap();
        let journal = std::path::PathBuf::from(format!("{}-journal", path.display()));
        hot += usize::from(journal.metadata().is_ok_and(|m| m.len() > 0));
        let p = Project::open(&path).unwrap_or_else(|e| panic!("round {round}: {e}"));
        let mut last = std::collections::HashMap::new();
        for l in &lines {
            let (id, k) = l.split_once(' ').unwrap();
            last.insert(id.parse::<i64>().unwrap(), k.parse::<i64>().unwrap());
        }
        saves += lines.len();
        for (id, k) in &last {
            let text =
                quillstead_lib::core::doc::plain(&quillstead_lib::core::doc::parse(&p.doc(*id).unwrap()).unwrap());
            // Either the last confirmed save, or the one that was being confirmed when the process died.
            let got: i64 = text.split(' ').next().unwrap().parse().unwrap();
            assert!(got >= *k, "round {round}: scene {id} has save {got}, but {k} was confirmed");
            assert!(text.ends_with(&format!("END{got}")), "round {round}: half a scene");
            n = n.max(got);
        }
        for b in backup::list(&path.with_extension("backups")) {
            Project::open(std::path::Path::new(&b.path)).unwrap_or_else(|e| panic!("round {round}: bad backup {e}"));
        }
    }
    println!("{rounds} kills, {saves} confirmed saves, {hot} journals rolled back, nothing lost");
    assert!(saves > rounds, "the writer hardly ran");
}

#[test]
fn full_disk_keeps_the_old_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = book(dir.path());
    let mut p = Project::open(&path).unwrap();
    let id = p.in_order("body").unwrap()[1].id;
    let doc = |s: &str| {
        serde_json::json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":s}]}]})
            .to_string()
    };
    let rev = p.save_doc(id, &doc("the good words"), 0, 0).unwrap().rev;
    let pages: i64 = p.conn.pragma_query_value(None, "page_count", |r| r.get(0)).unwrap();
    p.conn.pragma_update(None, "max_page_count", pages).unwrap();
    let e = p.save_doc(id, &doc(&"many words ".repeat(20_000)), rev, 0).expect_err("must fail");
    assert_eq!(e.code, "disk_full");
    assert!(p.doc(id).unwrap().contains("the good words"));
    p.conn.pragma_update(None, "max_page_count", 1_000_000).unwrap();
    p.save_doc(id, &doc("later words"), rev, 0).unwrap();
    assert!(p.doc(id).unwrap().contains("later words"));
}

#[test]
fn damaged_file_is_noticed_and_restored() {
    let dir = tempfile::tempdir().unwrap();
    let path = book(dir.path());
    let backups = dir.path().join("backups");
    let mut p = Project::open(&path).unwrap();
    let id = p.in_order("body").unwrap()[1].id;
    let doc = serde_json::json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"safe words ".repeat(5000)}]}]}).to_string();
    p.save_doc(id, &doc, 0, 0).unwrap();
    let b = p.backup(&backups, "manual").unwrap();
    assert_eq!(b.words, 10_000);
    drop(p);
    let good = std::fs::read(&path).unwrap();
    let mut bad = good.clone();
    for x in bad.iter_mut().skip(8192).take(20_000) {
        *x = 0x5a;
    }
    std::fs::write(&path, &bad).unwrap();
    assert_eq!(Project::open(&path).err().unwrap().code, "corrupt");
    let kept = backup::restore(std::path::Path::new(&b.path), &path, &backups).unwrap();
    assert_eq!(std::fs::read(kept).unwrap(), bad, "the damaged file is kept");
    assert_eq!(Project::open(&path).unwrap().node(id).unwrap().words, 10_000);
    std::fs::write(&path, &good[..good.len() / 2]).unwrap();
    assert!(Project::open(&path).is_err());
    std::fs::write(&path, b"not a database at all, just text").unwrap();
    assert!(Project::open(&path).is_err());
}

#[test]
fn structure_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let path = book(dir.path());
    let mut p = Project::open(&path).unwrap();
    let doc = |s: &str| {
        serde_json::json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":s}]}]})
            .to_string()
    };
    let titles = |p: &Project| p.in_order("body").unwrap().iter().map(|n| n.id).collect::<Vec<_>>();
    let start = titles(&p);
    let (ch, sc) = (start[0], start[1..].to_vec());
    p.save_doc(sc[0], &doc("one two three"), 0, 0).unwrap();
    // Move, undo, redo.
    p.relocate(&[sc[0]], Some(ch), 3).unwrap();
    assert_eq!(titles(&p), vec![ch, sc[1], sc[2], sc[0], sc[3], sc[4]]);
    p.undo_step(false).unwrap();
    assert_eq!(titles(&p), start);
    p.undo_step(true).unwrap();
    assert_eq!(titles(&p)[3], sc[0]);
    p.undo_step(false).unwrap();
    // Refuse impossible places.
    assert!(p.relocate(&[ch], Some(ch), 0).is_err());
    assert!(p.relocate(&[sc[0]], None, 0).is_err());
    // Split and take it back.
    let (new, patch) = p.split(sc[0], &doc("one"), &doc("two three")).unwrap();
    assert_eq!(patch.docs.len(), 2);
    assert_eq!(p.node(new).unwrap().words, 2);
    p.undo_step(false).unwrap();
    assert!(p.node(new).is_err(), "an untouched half goes away");
    assert_eq!(p.node(sc[0]).unwrap().words, 3);
    // Written in after the split: undo keeps the words, in the Trash.
    p.undo_step(true).unwrap();
    let rev = p.node(new).unwrap().rev;
    p.save_doc(new, &doc("two three four five"), rev, 0).unwrap();
    p.undo_step(false).unwrap();
    let n = p.node(new).unwrap();
    assert!(n.trashed.is_some() && n.words == 4);
    // Join three scenes.
    p.save_doc(sc[1], &doc("four"), 0, 0).unwrap();
    p.join(&[sc[0], sc[1]]).unwrap();
    assert_eq!(p.node(sc[0]).unwrap().words, 4);
    p.undo_step(false).unwrap();
    assert_eq!((p.node(sc[0]).unwrap().words, p.node(sc[1]).unwrap().trashed), (3, None));
    // Trash a chapter, put back one scene: it finds a home.
    p.trash(&[ch]).unwrap();
    assert!(p.in_order("body").unwrap().is_empty());
    p.untrash(sc[0]).unwrap();
    assert_eq!(p.in_order("body").unwrap().len(), 2);
    // An overlapping write is kept as a snapshot.
    let before = p.snapshots(sc[0]).unwrap().len();
    p.save_doc(sc[0], &doc("from a stale editor"), 0, 0).unwrap();
    assert_eq!(p.snapshots(sc[0]).unwrap().len(), before + 1);
}
