// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Files built to crash, exhaust or mislead the program. Each must end in a plain error or a harmless book.
use quillstead_lib::commands::{checked, file_name};
use quillstead_lib::db::project::{Book, Project};
use quillstead_lib::engine::import::{self, Options};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

fn docx(path: &Path, body: impl Fn(&mut dyn Write)) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("word/document.xml", o).unwrap();
    body(&mut z);
    z.finish().unwrap();
}
fn w(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{inner}</w:body></w:document>"#
    )
}
/// Import with a time limit in mind, whatever the outcome.
fn within(path: &Path, limit: u64) -> Result<quillstead_lib::core::bring::Brought, quillstead_lib::error::AppError> {
    let t = Instant::now();
    let r = import::read(path, &Options::default());
    assert!(t.elapsed() < Duration::from_secs(limit), "{} took {:?}", path.display(), t.elapsed());
    r
}

#[test]
fn a_small_file_that_unpacks_to_gigabytes() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("bomb.docx");
    docx(&p, |z| {
        let block = vec![b' '; 1 << 20];
        for _ in 0..600 {
            z.write_all(&block).unwrap();
        }
    });
    assert!(p.metadata().unwrap().len() < 4 << 20);
    assert_eq!(within(&p, 60).err().unwrap().code, "too_big");
}

#[test]
fn xml_that_nests_or_multiplies() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("deep.docx");
    let n = 200_000;
    docx(&p, |z| {
        z.write_all(w(&format!("{}{}", "<w:p><w:r>".repeat(n), "</w:r></w:p>".repeat(n))).as_bytes()).unwrap()
    });
    assert!(within(&p, 10).is_err());
    let p = d.path().join("laughs.docx");
    let mut dtd = String::from("<!DOCTYPE x [<!ENTITY a0 \"ha\">");
    for i in 1..40 {
        dtd += &format!("<!ENTITY a{i} \"&a{};&a{};\">", i - 1, i - 1);
    }
    docx(&p, |z| {
        z.write_all(
            (dtd.clone()
                + "<!ENTITY f SYSTEM \"file:///c:/windows/win.ini\">]>"
                + &w("<w:p><w:r><w:t>one &a39; &f; two</w:t></w:r></w:p>"))
                .as_bytes(),
        )
        .unwrap()
    });
    if let Ok(b) = within(&p, 10) {
        let all = format!("{:?}", b.pieces);
        assert!(all.len() < 5000 && !all.contains("[fonts]"), "an entity was followed");
    }
}

#[test]
fn rtf_with_endless_groups() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("deep.rtf");
    std::fs::write(&p, format!("{{\\rtf1 start {}end", "{\\b ".repeat(300_000))).unwrap();
    let _ = within(&p, 10);
    std::fs::write(&p, "{\\rtf1 {\\field{\\*\\fldinst HYPERLINK \"javascript:alert(1)\"}{\\fldrslt here}} \\bin999999999 x\\u-99999 ?\\'zz}").unwrap();
    let _ = within(&p, 5);
}

#[test]
fn a_scrivener_project_cannot_reach_outside() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("secret.txt"), "TOPSECRET").unwrap();
    std::fs::create_dir_all(d.path().join("secret")).unwrap();
    std::fs::write(d.path().join("secret/content.rtf"), "{\\rtf1 TOPSECRET}").unwrap();
    let root = d.path().join("Evil.scriv");
    std::fs::create_dir_all(root.join("Files/Data/OK")).unwrap();
    std::fs::write(root.join("Files/Data/OK/content.rtf"), "{\\rtf1 Harmless words.}").unwrap();
    let item = |id: &str| format!(r#"<BinderItem UUID="{id}" Type="Text"><Title>x</Title></BinderItem>"#);
    let odd = ["../../../secret", "..\\..\\..\\secret", "C:\\Windows\\win.ini", "\\\\host\\share"].map(item).concat();
    std::fs::write(root.join("Evil.scrivx"), format!(r#"<ScrivenerProject><Binder><BinderItem UUID="D" Type="DraftFolder"><Title>D</Title><Children>{odd}{}</Children></BinderItem></Binder></ScrivenerProject>"#, item("OK"))).unwrap();
    let all = format!("{:?}", within(&root, 5).unwrap().pieces);
    assert!(all.contains("Harmless") && !all.contains("TOPSECRET"));
}

#[test]
fn scripts_in_text_stay_text() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("s.md");
    std::fs::write(&p, "# One\n\n<img src=x onerror=alert(1)> [go](javascript:alert(1)) <script>alert(2)</script>\n")
        .unwrap();
    let b = within(&p, 5).unwrap();
    assert!(format!("{:?}", b.pieces).contains("<script>"), "kept as the words they are");
}

#[test]
fn a_book_file_that_does_things_by_itself_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("b.quillstead");
    drop(Project::create(&p, &Book { title: "B".into(), ..Default::default() }).unwrap());
    assert!(Project::open(&p).is_ok());
    let c = rusqlite::Connection::open(&p).unwrap();
    c.execute_batch("CREATE TRIGGER t AFTER INSERT ON sessions BEGIN DELETE FROM meta; END").unwrap();
    drop(c);
    assert_eq!(Project::open(&p).err().unwrap().code, "changed");
    std::fs::write(&p, b"SQLite format 3\0 and then nothing of the kind").unwrap();
    assert!(Project::open(&p).is_err());
}

#[test]
fn damaged_copies_never_crash() {
    let d = tempfile::tempdir().unwrap();
    let good = d.path().join("good.docx");
    docx(&good, |z| {
        z.write_all(w(&r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>One</w:t></w:r></w:p><w:p><w:ins w:author="E"><w:r><w:t>Some words here.</w:t></w:r></w:ins></w:p>"#.repeat(40)).as_bytes()).unwrap()
    });
    let rtf =
        b"{\\rtf1\\ansi{\\fonttbl{\\f0 Times;}}\\pard Some {\\i words} here \\'e9\\u8217 ?.\\par More.\\par}".to_vec();
    let bytes = std::fs::read(&good).unwrap();
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for (ext, src) in [("docx", &bytes), ("rtf", &rtf)] {
        for i in 0..300 {
            let mut b = src.clone();
            for _ in 0..1 + i % 5 {
                let k = next(b.len());
                b[k] = next(256) as u8;
            }
            if i % 4 == 0 {
                b.truncate(1 + next(src.len()));
            }
            let p = d.path().join(format!("x.{ext}"));
            std::fs::write(&p, &b).unwrap();
            let _ = within(&p, 5);
        }
    }
}

#[test]
fn names_and_paths_cannot_escape() {
    for p in ["relative.docx", "C:\\a\\..\\b.docx", "C:\\a\nb.docx", ""] {
        assert!(checked(p).is_err(), "{p:?}");
    }
    for t in ["..\\..\\evil", "CON", "a/b:c*?", "   ", "..."] {
        let n = file_name(t);
        assert!(
            !n.contains(['\\', '/', ':', '*', '?']) && !n.starts_with('.') && n != "CON" && !n.is_empty(),
            "{t:?} became {n:?}"
        );
    }
}

#[test]
fn a_hundred_thousand_empty_paragraphs() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("flat.docx");
    docx(&p, |z| {
        z.write_all(
            w(&format!("{}<w:p><w:r><w:t>End.</w:t></w:r></w:p>", "<w:p><w:r></w:r></w:p>".repeat(100_000))).as_bytes(),
        )
        .unwrap()
    });
    within(&p, 15).unwrap();
}
