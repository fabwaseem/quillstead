// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
use super::*;
use std::collections::HashMap;

fn who(id: i64, kind: &str, name: &str, aliases: &[&str]) -> Who {
    Who {
        id,
        kind: kind.into(),
        name: name.into(),
        aliases: aliases.iter().map(|s| s.to_string()).collect(),
        fields: vec![],
    }
}
fn cast() -> Vec<Who> {
    vec![
        who(1, "character", "Anna Reeve", &[]),
        who(2, "character", "Tom Hale", &[]),
        who(3, "character", "Clara Moss", &[]),
    ]
}
fn scene(id: i64, date: &str, text: &str) -> Scene {
    Scene { id, text: text.into(), date: date.parse().ok(), pov: None }
}
fn run(s: &[Scene], c: &[Who]) -> Vec<Finding> {
    check(s, c, &HashMap::new()).findings
}
fn titles(texts: &[&str]) -> Vec<String> {
    let s: Vec<Scene> = texts.iter().enumerate().map(|(i, t)| scene(i as i64 + 1, "", t)).collect();
    run(&s, &cast()).into_iter().map(|f| f.title).collect()
}

#[test]
fn eyes_and_hair() {
    assert_eq!(
        titles(&["Anna’s large blue eyes shone.", "Anna sat down. Her eyes were a deep brown."]),
        ["Anna Reeve’s eyes are blue, then brown"]
    );
    assert_eq!(
        titles(&["Anna had green eyes.", "Blue-eyed Anna laughed."]),
        ["Anna Reeve’s eyes are green, then blue"]
    );
    assert_eq!(titles(&["Tom's black hair was wet.", "Tom had red hair."]), ["Tom Hale’s hair is black, then red"]);
    // Shades that agree, age, other people, bruises, speech, wishes, dye.
    let quiet: [&[&str]; 10] = [
        &["Anna had hazel eyes.", "Anna’s green eyes narrowed."],
        &["Tom’s black hair.", "Tom’s grey hair."],
        &["Anna had blue eyes.", "Anna saw a man with brown eyes."],
        &["Anna had blue eyes.", "Anna met Clara. Her brown eyes were kind."],
        &["Anna had blue eyes.", "“Anna’s brown eyes,” said Tom."],
        &["Anna had blue eyes.", "Anna wished she had brown eyes."],
        &["Tom had blue eyes.", "Tom had a black eye."],
        &["Anna had blue eyes.", "Anna’s mother’s brown eyes watched."],
        &["Anna had blue eyes.", "Anna’s eyes were dark with anger."],
        &["Anna had brown hair.", "Anna wore a red dress, and her hair was wet."],
    ];
    for q in quiet {
        assert_eq!(titles(q), Vec::<String>::new(), "{q:?}");
    }
}

#[test]
fn notes_win() {
    let mut c = cast();
    c[0].fields.push(("Eyes".into(), "grey".into()));
    let f = run(&[scene(1, "", "Anna’s blue eyes.")], &c);
    assert_eq!(f[0].title, "Anna Reeve’s eyes are grey in your notes, but blue in the text");
}

#[test]
fn bodies() {
    assert_eq!(
        titles(&["Tom had a scar on his left cheek.", "The scar on Tom’s right cheek itched."]),
        ["Tom Hale’s scar is on the left cheek, then on the right cheek"]
    );
    let mut s =
        vec![scene(1, "", "I was struck on the shoulder by a bullet."), scene(2, "", "I sat nursing my wounded leg.")];
    for x in &mut s {
        x.pov = Some(2);
    }
    assert_eq!(run(&s, &cast())[0].title, "Tom Hale’s wound is on the shoulder, then on the leg");
}

#[test]
fn age() {
    let f =
        run(&[scene(1, "1905-05-01", "Anna was thirty-two."), scene(2, "1906-05-01", "Anna was thirty-six.")], &cast());
    assert_eq!(f[0].title, "Anna Reeve is 32, then 36");
    assert!(
        run(&[scene(1, "1905-05-01", "Anna was thirty-two."), scene(2, "1909-05-01", "Anna was thirty-six.")], &cast())
            .is_empty()
    );
    assert!(titles(&["Anna was twelve.", "Anna was two hours late. When Anna was six, it burned."]).is_empty());
    let mut c = cast();
    c[1].fields.push(("Born".into(), "3 June 1870".into()));
    assert_eq!(
        run(&[scene(1, "1905-05-01", "Tom was forty.")], &c)[0].title,
        "Tom Hale is 40 here, but should be 34 or 35"
    );
}

#[test]
fn family() {
    assert_eq!(
        titles(&["Anna’s brother Tom came.", "Tom, Anna’s cousin, left."]),
        ["Tom Hale is Anna Reeve’s brother, then Tom Hale is Anna Reeve’s cousin"]
    );
    assert!(titles(&["Anna’s brother Tom came.", "Anna was Tom’s sister."]).is_empty());
    assert!(titles(&["Anna’s father Tom came.", "Anna, Tom’s daughter, left."]).is_empty());
}

#[test]
fn the_dead_stay_dead() {
    assert_eq!(titles(&["Tom died in the night.", "“Well,” said Tom."]), ["Tom Hale is dead, then acts again"]);
    assert!(titles(&["Tom nearly died.", "“Well,” said Tom."]).is_empty());
    assert!(
        run(&[scene(1, "1905-05-01", "Tom was dead."), scene(2, "1899-05-01", "Tom laughed.")], &cast()).is_empty()
    );
}

#[test]
fn calendar() {
    assert_eq!(
        titles(&["It happened on Tuesday, 14 March 1905.", "On Wednesday, 15 March 1905 it rained."]),
        [] as [&str; 0]
    );
    assert_eq!(titles(&["It happened on Monday, March 14, 1905."]), ["14 March 1905 was a Tuesday, not a Monday"]);
    assert_eq!(titles(&["He came on the 31st of June."]), ["There is no 31 June"]);
    assert_eq!(titles(&["29 February 1905"]), ["There is no 29 February 1905"]);
    assert_eq!(
        run(&[scene(1, "1905-05-01", "It was Tuesday.")], &cast())[0].title,
        "This scene is dated on a Monday, but the text says Tuesday"
    );
}

#[test]
fn names_and_spelling() {
    let mut t = vec!["Clara waited for Clara and Clara and Clara by the grey wall, the grey sea."; 3];
    t.push("They called Clarra under the gray sky. The Claras came.");
    assert_eq!(titles(&t), ["“Clarra” may be “Clara”", "Both “grey” and “gray”"]);
}

#[test]
fn loose_ends() {
    let mut c = cast();
    c.push(who(9, "thread", "The locked box", &[]));
    let s: Vec<Scene> = (0..12).map(|i| scene(i, "", "Nothing.")).collect();
    let p = HashMap::from([(9, vec![0, 3]), (1, vec![0, 1, 2, 3, 4]), (2, vec![0, 5, 9, 11])]);
    let f: Vec<String> = check(&s, &c, &p).findings.into_iter().map(|f| f.title).collect();
    assert_eq!(f, ["The thread “The locked box” is left hanging", "Anna Reeve disappears from the story"]);
}

#[test]
fn places_point_at_the_words() {
    let f = check(&[scene(4, "", "First.\nÉtienne saw it. Anna had 𝄞 blue eyes.")], &cast(), &HashMap::new()).known;
    let p = &f[0].place;
    let l: Vec<u16> = "Étienne saw it. Anna had 𝄞 blue eyes.".encode_utf16().collect();
    assert_eq!((p.node, p.line, String::from_utf16(&l[p.at..p.at + p.len]).unwrap()), (4, 1, "blue eyes".to_string()));
    assert_eq!(p.before, "Anna had 𝄞 ");
}

#[test]
fn finds_the_cast() {
    let t = "She met Emma Bovary at the gate. Then Emma laughed. He saw Emma and her dog. They went to Yonville. She left Yonville for Yonville near Yonville. But Emma Bovary said no. The Rain fell. And then the rain fell on Emma.";
    let n = discover(&[t], &[]);
    assert_eq!(
        (n[0].name.as_str(), n[0].aliases.clone(), n[0].kind),
        ("Emma Bovary", vec!["Emma".to_string()], "character")
    );
    assert!(n.iter().any(|x| x.name == "Yonville" && x.kind == "place"));
    assert_eq!(n.len(), 2);
}

/// Real novels, kept out of the repository. Run by hand: cargo test real_novels -- --ignored --nocapture
#[test]
#[ignore]
fn real_novels() {
    let at = |n: &str| {
        std::fs::read_to_string(format!("{}/../.fixtures/gutenberg/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
    };
    let chapters = |n: &str| -> Vec<String> {
        let t = at(n).replace('\r', "");
        let t = t.split("*** START").nth(1).unwrap().split("*** END").next().unwrap().to_string();
        let mut out = vec![String::new()];
        for p in t.split("\n\n") {
            let p = p.replace('\n', " ").trim().to_string();
            if p.to_lowercase().starts_with("chapter") {
                out.push(String::new());
            }
            let l = out.last_mut().unwrap();
            l.push_str(&p);
            l.push('\n');
        }
        out
    };
    for books in [vec!["2413"], vec!["244", "2097"]] {
        let texts: Vec<String> = books.iter().flat_map(|b| chapters(b)).collect();
        let refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
        let start = std::time::Instant::now();
        let found = discover(&refs, &[]);
        println!("== {books:?} {} scenes, names in {:?}", texts.len(), start.elapsed());
        for n in found.iter().take(25) {
            println!("  {n:?}");
        }
        let c: Vec<Who> = found
            .iter()
            .enumerate()
            .map(|(i, n)| Who {
                id: i as i64 + 1,
                kind: n.kind.into(),
                name: n.name.clone(),
                aliases: n.aliases.clone(),
                fields: vec![],
            })
            .collect();
        let s: Vec<Scene> = texts
            .iter()
            .enumerate()
            .map(|(i, t)| Scene { id: i as i64, text: t.clone(), date: None, pov: None })
            .collect();
        let start = std::time::Instant::now();
        let o = check(&s, &c, &HashMap::new());
        println!("  checked in {:?}, {} facts", start.elapsed(), o.known.len());
        for k in &o.known {
            println!(
                "    . {} {} = {}{}: {}[{}]{}",
                c.iter().find(|w| w.id == k.who).map_or("", |w| &w.name),
                k.topic,
                k.value,
                if k.guessed { "?" } else { "" },
                k.place.before,
                k.place.hit,
                k.place.after
            );
        }
        for f in &o.findings {
            println!("  [{}{}] {} | {}", f.kind, if f.guessed { "?" } else { "" }, f.title, f.why);
            for p in &f.places {
                println!("       {}: {}[{}]{}", p.node, p.before, p.hit, p.after);
            }
        }
    }
}

#[test]
fn lashes_and_short_forms() {
    use super::words::{colour, eye};
    assert_eq!(colour("black-lashed", eye), None);
    assert_eq!(colour("red-rimmed", eye), None);
    assert!(colour("blue-grey", eye).is_some());
    let t = "She saw I’m there and Tom O’Brien laughed. Then I’m gone, he said, and I’m glad. Later Tom O’Brien stayed, and old Tom O’Brien said I’m here, and then Tom O’Brien left with Tom O’Brien, and I’m late.";
    let names: Vec<String> = super::names::discover(&[t], &[]).into_iter().map(|n| n.name).collect();
    assert!(names.iter().any(|n| n.contains("Brien")) && !names.iter().any(|n| n.starts_with("I")), "{names:?}");
}
