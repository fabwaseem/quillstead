// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Turns a manuscript into a Typst program that sets the printed page.
//! All text goes in as quoted strings, so nothing a writer types can be read as markup.
use super::doc::{Align, Block, Inline, Marks, note_runs};
use super::manuscript::{Chapter, Item, Manuscript, Matter, in_words, roman};
use super::theme::{Case, Design, Folio, Number, Opening, Theme, has_small_caps, ornament};
use std::fmt::Write;

pub fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\t' => o.push(' '),
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn styled(t: &str, m: &Marks) -> String {
    let mut s = quote(t);
    let mut wrap = |on: bool, f: &str| {
        if on {
            s = format!("{f}({s})");
        }
    };
    wrap(m.caps, "sc");
    wrap(m.strike, "strike");
    wrap(m.underline, "underline");
    wrap(m.strong, "strong");
    wrap(m.em, "emph");
    format!("#{s}")
}

fn inline(r: &Inline) -> String {
    match r {
        Inline::Text(t, m) => styled(t, m),
        Inline::Break => "#linebreak()".into(),
        Inline::Footnote(t, _) => format!("#footnote[{}]", note_runs(t).iter().map(inline).collect::<String>()),
    }
}
fn inlines(r: &[Inline]) -> String {
    r.iter().map(inline).collect()
}

fn block(b: &Block, o: &mut String) {
    let _ = match b {
        Block::Rule => writeln!(o, "#ornament"),
        Block::Heading { runs, .. } => writeln!(o, "#subhead[{}]", inlines(runs)),
        Block::Para { align, quote, runs } => {
            let t = inlines(runs);
            match (quote, align) {
                (true, Align::Start) => writeln!(o, "#extract[{t}]"),
                (q, a) => {
                    let a = match a {
                        Align::Center => "center",
                        Align::End => "right",
                        Align::Start => "left",
                    };
                    if *q {
                        writeln!(o, "#extract(align({a})[{t}])")
                    } else if a == "left" {
                        writeln!(o, "#par[{t}]")
                    } else {
                        writeln!(o, "#set-apart({a})[{t}]")
                    }
                }
            }
        }
    };
}

/// The first paragraph as separate words, so the setter can flow them round a large letter.
fn words(runs: &[Inline]) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    for r in runs {
        if let Inline::Text(t, m) = r {
            let mut rest = t.as_str();
            while let Some(i) = rest.find(' ') {
                if let Some(l) = out.last_mut() {
                    l.push_str(&styled(&rest[..i], m));
                }
                out.push(String::new());
                rest = &rest[i + 1..];
            }
            if !rest.is_empty()
                && let Some(l) = out.last_mut()
            {
                l.push_str(&styled(rest, m));
            }
        } else if let Some(l) = out.last_mut() {
            l.push_str(&inline(r));
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// Split off what the opening treats specially. `None` when the paragraph does not suit it.
fn opening(b: &Block, kind: Opening) -> Option<String> {
    let Block::Para { align: Align::Start, quote: false, runs } = b else { return None };
    let Some(Inline::Text(first, m)) = runs.first() else { return None };
    match kind {
        Opening::Plain => None,
        Opening::Drop => {
            let c = first.chars().next().filter(|c| c.is_alphabetic())?;
            let total: usize =
                runs.iter().map(|r| if let Inline::Text(t, _) = r { t.chars().count() } else { 0 }).sum();
            // A letter three lines deep needs at least three lines beside it.
            if total < 170 || runs.iter().any(|r| matches!(r, Inline::Break)) {
                return None;
            }
            let mut rest = runs.clone();
            rest[0] = Inline::Text(first[c.len_utf8()..].into(), m.clone());
            Some(format!(
                "#dropcap({}, ({},))",
                quote(&c.to_uppercase().to_string()),
                words(&rest).iter().map(|w| format!("[{w}]")).collect::<Vec<_>>().join(",")
            ))
        }
        Opening::Caps => {
            // The first few words in small capitals, stopping at the first pause.
            let mut end = 0;
            let mut n = 0;
            for (i, c) in first.char_indices() {
                if c == ' ' {
                    n += 1;
                    if n == 4 {
                        break;
                    }
                }
                if matches!(c, ',' | '.' | ';' | ':' | '—' | '?' | '!' | '”') {
                    break;
                }
                end = i + c.len_utf8();
            }
            let (a, b) = first.split_at(end);
            let mut rest = runs.clone();
            rest[0] = Inline::Text(b.into(), m.clone());
            Some(format!("#par[#sc({}){}]", quote(a), inlines(&rest)))
        }
    }
}

fn number(t: &Theme, n: Option<usize>) -> Option<String> {
    let n = n?;
    match t.number {
        Number::None => None,
        Number::Digit => Some(n.to_string()),
        Number::Word => Some(in_words(n)),
        Number::Roman => Some(roman(n)),
    }
}

/// How a chapter is called in the contents and the running head.
pub fn chapter_name(t: &Theme, c: &Chapter) -> String {
    match (c.title.trim(), number(t, c.number)) {
        ("", Some(n)) => format!("Chapter {n}"),
        ("", None) => c.number.map_or("Untitled".into(), |n| format!("Chapter {n}")),
        (t, _) => t.into(),
    }
}

pub fn margins(d: &Design, pages: usize) -> (f64, f64, f64, f64) {
    let (w, h) = d.trim();
    // The gutter grows with the book: a thick one hides more of the inner margin.
    let inside = match pages {
        0..=150 => 0.625,
        151..=300 => 0.75,
        301..=500 => 0.8125,
        501..=700 => 0.875,
        _ => 0.95,
    };
    let clamp = |v: Option<f64>, or: f64| v.unwrap_or(or).clamp(0.25, w / 3.0);
    (
        clamp(d.inside, inside),
        clamp(d.outside, if w < 5.0 { 0.45 } else { 0.6 }),
        clamp(d.top, h * 0.09),
        clamp(d.bottom, h * 0.095),
    )
}

pub fn book(m: &Manuscript, d: &Design, pages: usize) -> String {
    let t = d.theme();
    let (w, h) = d.trim();
    let (inside, outside, top, bottom) = margins(d, pages);
    let size = d
        .size
        .unwrap_or_else(|| if t.id == "schoolroom" { t.size } else { t.size * (w / 5.5).clamp(0.93, 1.04) })
        .clamp(7.0, 24.0);
    let lead = d.leading.unwrap_or(t.leading).clamp(1.0, 2.2);
    let mut o = String::with_capacity(m.words as usize * 7 + 4000);
    let lang: Vec<&str> = m.book.language.split('-').collect();
    let mut meta = format!("title: {}", quote(&m.book.title));
    if !m.book.author.trim().is_empty() {
        let _ = write!(meta, ", author: {}", quote(&m.book.author));
    }
    let heads = d.running_heads.unwrap_or(true);
    let (ow, oh, svg) = {
        let x = ornament(t.ornament);
        (x.1, x.2, x.3)
    };
    let art = match t.ornament {
        "asterisks" => "text(size: 1em, tracking: 0.9em)[\\*\\*#text(tracking: 0pt)[\\*]]".to_string(),
        "space" => "none".into(),
        _ => format!(
            "image(bytes({}), width: {ow}pt)",
            quote(&format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {ow} {oh}">{}</svg>"##,
                svg.replace("currentColor", "#000")
            ))
        ),
    };
    let sc = |f: &str| {
        if has_small_caps(f) {
            "smallcaps(all: true, s)".to_string()
        } else {
            "text(size: 0.8em, tracking: 0.06em, upper(s))".to_string()
        }
    };
    let case = |c: Case, s: &str| match c {
        Case::Plain => s.to_string(),
        Case::Upper => format!("text(tracking: 0.05em, upper({s}))"),
        Case::Small => format!("dsc({s})"),
    };
    let _ = writeln!(
        o,
        r##"#set document({meta})
#let size = {size}pt
#let pitch = {lead} * size
#let lead = pitch - size
#let display = {display}
#let sc(s) = {sc_body}
#let dsc(s) = {sc_disp}
#set text(font: {body}, size: size, lang: {lang}{region}, fill: luma(0), hyphenate: {hyph}, top-edge: 0.8em, bottom-edge: -0.2em, number-type: "old-style", overhang: true)
#set par(justify: {just}, leading: lead, spacing: lead, first-line-indent: 1.3em, linebreaks: "optimized")
#show footnote.entry: set text(size: 0.82em, number-type: "lining")
#set footnote.entry(separator: line(length: 22%, stroke: 0.4pt), gap: 0.35em, clearance: 0.8em)
#let marks = <chapter-start>
#let bare() = {{
  // Openings and the empty pages before them carry nothing.
  let p = here().page()
  let starts = query(<opening>).map(m => m.location().page())
  if p in starts {{ return true }}
  let ends = query(<closing>).map(m => m.location().page())
  ends.any(e => e < p and starts.any(s => s > p and not ends.any(x => x > e and x < s))) and not query(<body-start>).all(b => b.location().page() > p) or query(<body-start>).all(b => b.location().page() > p)
}}
#let folio = context counter(page).display("1")
#let running = context {{
  if bare() {{ return }}
  let odd = calc.odd(here().page())
  let last = query(selector(<running>).before(here()))
  let words = if odd and last.len() > 0 {{ last.last().value }} else {{ {left_head} }}
  {head}
}}
#let foot = context {{
  if not query(<body-start>).all(b => b.location().page() > here().page()) {{
    let p = here().page()
    let starts = query(<opening>).map(m => m.location().page())
    let opening = p in starts
    if opening or not bare() {{ {foot} }}
  }}
}}
#set page(width: {w}in, height: {h}in, margin: (inside: {inside}in, outside: {outside}in, top: {top}in, bottom: {bottom}in), header: running, footer: foot, header-ascent: 35%, footer-descent: 38%)
#let ornament = block(width: 100%, height: 3 * pitch - lead, above: lead, below: lead, breakable: false, sticky: true, align(center + horizon, {art}))
#let subhead(b) = block(width: 100%, above: pitch + lead, below: lead, sticky: true, align(center, sc(b)))
#let extract(b) = block(width: 100%, inset: (x: 1.4em), above: lead, below: lead, {{ set par(first-line-indent: 0pt); par(b) }})
#let set-apart(a, b) = block(width: 100%, above: lead, below: lead, align(a, {{ set par(first-line-indent: 0pt, justify: false); b }}))
#let capratio(f) = measure(text(font: f, size: 100pt, top-edge: "cap-height", bottom-edge: "baseline", number-type: "lining")[H]).height / 100pt
#let dropcap(letter, words, lines: 3) = layout(area => {{
  let deep = (lines - 1) * pitch + capratio({body}) * size
  let cap = text(font: display, size: deep / capratio(display), top-edge: "cap-height", bottom-edge: "baseline", letter)
  let wide = measure(cap).width + 0.14em.to-absolute()
  let room = area.width - wide
  let beside(n) = {{ set par(first-line-indent: 0pt); words.slice(0, n).join([ ]) }}
  let fits(n) = measure(block(width: room, beside(n))).height <= lines * pitch - lead + 0.1pt
  let (lo, hi) = (1, words.len())
  if fits(hi) {{ par(first-line-indent: 0pt, [#letter] + words.join([ ])); return }}
  while hi - lo > 1 {{ let mid = calc.quo(lo + hi, 2); if fits(mid) {{ lo = mid }} else {{ hi = mid }} }}
  block(above: 0pt, below: lead, breakable: false, grid(columns: (wide, room), rows: lines * pitch - lead, move(dy: (0.8em.to-absolute() - capratio({body}) * size), cap), beside(lo) + if {just} {{ linebreak(justify: true) }}))
  par(first-line-indent: 0pt, words.slice(lo).join([ ]))
}})
"##,
        display = quote(t.display),
        body = quote(t.body),
        sc_body = sc(t.body),
        sc_disp = sc(t.display),
        lang = quote(if lang[0].len() == 2 { lang[0] } else { "en" }),
        region = lang.get(1).filter(|r| r.len() == 2).map(|r| format!(", region: {}", quote(r))).unwrap_or_default(),
        hyph = d.hyphenate.unwrap_or(!t.ragged),
        just = !t.ragged,
        left_head = quote(if m.book.author.trim().is_empty() { &m.book.title } else { &m.book.author }),
        head = if !heads {
            "none".to_string()
        } else {
            let w = if t.head_italic { "emph(words)" } else { "sc(words)" };
            match t.folio {
                Folio::HeadOuter => format!(
                    "set text(size: 0.84em, number-type: \"lining\"); if odd {{ [#{w} #h(1fr) #folio] }} else {{ [#folio #h(1fr) #{w}] }}"
                ),
                _ => format!("set text(size: 0.84em); align(center, {w})"),
            }
        },
        foot = match (t.folio, heads) {
            (Folio::HeadOuter, true) =>
                "if opening { set text(size: 0.84em, number-type: \"lining\"); align(center, folio) }".to_string(),
            (Folio::FootOuter, _) =>
                "set text(size: 0.9em, number-type: \"lining\"); align(if calc.odd(p) { right } else { left }, folio)"
                    .into(),
            _ => "set text(size: 0.9em); align(center, folio)".into(),
        },
    );
    // Chapter opening, shaped by the theme.
    let align = if t.left { "left" } else { "center" };
    let _ = writeln!(
        o,
        r##"#let chapter-head(num, title) = {{
  set par(justify: false, first-line-indent: 0pt, leading: 0.25em, spacing: 0pt)
  set text(font: display, hyphenate: false, number-type: "lining", top-edge: "cap-height", bottom-edge: "baseline")
  v({sink}in, weak: false)
  align({align}, {{
    if num != none {{ text(size: {ns}em{light}, {num}) }}
    if num != none and {rule} > 0 {{ v(0.85em); line(length: {rl}, stroke: {rule}pt) }}
    if title != none {{
      if num != none {{ v({gap}em) }}
      text(size: {ts}em{style}{weight}, {title})
    }}
  }})
  v({below}em, weak: false)
}}"##,
        sink = h * t.sink,
        ns = t.number_size,
        light = if t.number_size > 3.0 { ", weight: 300" } else { "" },
        num = case(t.number_case, "num"),
        rule = t.rule,
        rl = if t.left { "100%" } else { "2.2em" },
        gap = if t.number_size > 2.0 { 1.3 } else { 1.0 },
        ts = t.title_size,
        style = if t.title_italic { ", style: \"italic\"" } else { "" },
        weight = if t.title_bold { ", weight: 700" } else { "" },
        title = case(t.title_case, "title"),
        below = if t.left { 2.6 } else { 3.0 },
    );
    let to = if d.right_page.unwrap_or(false) { "\"odd\"" } else { "none" };
    for p in &m.front {
        matter(m, &t, p, &mut o, true);
    }
    let mut first = true;
    let mut after_part = false;
    for it in &m.body {
        let brk = if first || after_part { "\"odd\"" } else { to };
        match it {
            Item::Part { number, title } => {
                let _ = writeln!(o, "#pagebreak(weak: true, to: \"odd\")");
                start(&mut o, &mut first);
                let _ = writeln!(
                    o,
                    "#[#metadata(none)<opening>#v(1fr)#align({align}, {{set text(font: display, hyphenate: false); set par(justify: false, first-line-indent: 0pt); text(size: 1.2em, {}); v(1.1em); text(size: 2.2em{}, {})}})#v(1.8fr)#metadata(none)<closing>]",
                    if m.body.iter().filter(|i| matches!(i, Item::Part { .. })).count() > 1 {
                        format!("dsc({})", quote(&format!("Part {}", in_words(*number))))
                    } else {
                        "none".into()
                    },
                    if t.title_italic { ", style: \"italic\"" } else { "" },
                    quote(title)
                );
                after_part = true;
            }
            Item::Chapter(c) => {
                let _ = writeln!(o, "#pagebreak(weak: true, to: {brk})");
                start(&mut o, &mut first);
                after_part = false;
                let name = quote(&chapter_name(&t, c));
                let opt = |s: Option<String>| s.map_or("none".into(), |s| quote(&s));
                let num = number(&t, c.number).or_else(|| {
                    (c.title.trim().is_empty()).then(|| c.number.map_or("Untitled".into(), |n| n.to_string()))
                });
                let title = Some(c.title.trim().to_string()).filter(|s| !s.is_empty());
                let _ = writeln!(
                    o,
                    "#[#metadata((title: {name}, number: {}))<chapter>#metadata(none)<opening>#metadata({name})<running>]",
                    opt(number(&t, c.number))
                );
                let _ = writeln!(o, "#chapter-head({}, {})", opt(num), opt(title));
                for (i, s) in c.scenes.iter().enumerate() {
                    if i > 0 {
                        let _ = writeln!(o, "#ornament");
                    }
                    let mut after_cap = false;
                    for (j, b) in s.iter().enumerate() {
                        match (i, j).eq(&(0, 0)).then(|| opening(b, t.opening)).flatten() {
                            Some(x) => {
                                let _ = writeln!(o, "{x}");
                                after_cap = t.opening == Opening::Drop;
                                continue;
                            }
                            // The setter takes the opening for a figure and would not indent what follows it.
                            None if after_cap && matches!(b, Block::Para { align: Align::Start, quote: false, .. }) => {
                                o.push_str("#[#set par(first-line-indent: (amount: 1.3em, all: true))\n");
                                block(b, &mut o);
                                o.push_str("]\n");
                            }
                            None => block(b, &mut o),
                        }
                        after_cap = false;
                    }
                }
                let _ = writeln!(o, "#[#metadata(none)<closing>]");
            }
        }
    }
    for p in &m.back {
        matter(m, &t, p, &mut o, false);
    }
    o
}

/// Page one is the first page of the story, on the right.
fn start(o: &mut String, first: &mut bool) {
    if std::mem::take(first) {
        let _ = writeln!(o, "#[#metadata(none)<body-start>#counter(page).update(1)]");
    }
}

pub fn copyright_lines(m: &Manuscript, print: bool) -> Vec<String> {
    let b = &m.book;
    let mut v = vec![];
    let holder = if b.author.trim().is_empty() { "the author" } else { b.author.trim() };
    v.push(format!("Copyright © {}{}{holder}", b.year, if b.year.is_empty() { "" } else { " " }));
    if b.rights.trim().is_empty() {
        v.push("All rights reserved. No part of this book may be reproduced in any form without written permission, except for brief quotations in reviews.".into());
        v.push("This is a work of fiction. Names, characters, places and events are products of the author’s imagination or are used fictitiously.".into());
    } else {
        v.extend(b.rights.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from));
    }
    if !b.publisher.trim().is_empty() {
        v.push(format!("Published by {}", b.publisher.trim()));
    }
    let isbn = if print { &b.isbn_print } else { &b.isbn_ebook };
    if !isbn.trim().is_empty() {
        v.push(format!("ISBN {}", isbn.trim()));
    }
    v
}

pub fn series_line(m: &Manuscript) -> Option<String> {
    let b = &m.book;
    match (b.series.trim(), b.series_number.trim()) {
        ("", _) => None,
        (s, "") => Some(s.into()),
        (s, n) => Some(format!("{s}, Book {n}")),
    }
}

fn matter(m: &Manuscript, t: &Theme, p: &Matter, o: &mut String, front: bool) {
    let right =
        matches!(p.role.as_str(), "title" | "half" | "dedication" | "epigraph" | "contents" | "foreword" | "preface");
    let _ = writeln!(o, "#pagebreak(weak: true, to: {})", if front && right { "\"odd\"" } else { "none" });
    let b = &m.book;
    let it = if t.title_italic { ", style: \"italic\"" } else { "" };
    let centred = |o: &mut String, inner: String| {
        let _ = writeln!(
            o,
            "#[#metadata(none)<opening>#set text(font: display, hyphenate: false)\n#set par(justify: false, first-line-indent: 0pt)\n#align(center, {{{inner}}})#metadata(none)<closing>]"
        );
    };
    let own = p.blocks.iter().any(|b| !b.runs().is_empty());
    match p.role.as_str() {
        "half" => centred(o, format!("v(1fr); text(size: 1.5em{it}, {}); v(2fr)", quote(&b.title))),
        "title" => {
            let mut s = format!("v(0.7fr); text(size: 2.9em{it}, par(leading: 0.15em, {})); ", quote(&b.title));
            if !b.subtitle.trim().is_empty() {
                let _ = write!(s, "v(0.9em); text(size: 1.3em, {}); ", quote(b.subtitle.trim()));
            }
            if let Some(x) = series_line(m) {
                let _ = write!(s, "v(1em); text(size: 1.05em, emph({})); ", quote(&x));
            }
            let _ = write!(s, "v(2.6em); ornament; v(1.2em); text(size: 1.5em, {}); v(2fr); ", quote(b.author.trim()));
            if !b.publisher.trim().is_empty() {
                let _ = write!(s, "text(size: 1em, dsc({}))", quote(b.publisher.trim()));
            }
            centred(o, s);
        }
        "copyright" if !own => {
            let lines =
                copyright_lines(m, true).iter().map(|l| format!("#par[#{}]", quote(l))).collect::<Vec<_>>().join("\n");
            let _ = writeln!(
                o,
                "#[#metadata(none)<opening>#set text(size: 0.8em, hyphenate: false)\n#set par(justify: false, first-line-indent: 0pt, spacing: 1.1em, leading: 0.35em)\n#v(1fr)\n{lines}\n#metadata(none)<closing>]"
            );
        }
        "contents" => {
            let _ = writeln!(
                o,
                r##"#[#metadata(none)<opening>#chapter-head(none, {})
#set par(first-line-indent: 0pt, justify: false)
#context {{
  let all = query(<chapter>)
  let has = all.any(c => c.value.number != none and not c.value.title.starts-with("Chapter "))
  grid(columns: (if has {{ auto }} else {{ 0pt }}, 1fr, auto), column-gutter: 0.8em, row-gutter: {},
    ..all.map(c => (
      if has and c.value.number != none {{ align(right, text(number-type: "lining", c.value.number)) }} else {{ none }},
      link(c.location(), c.value.title),
      align(right + bottom, text(number-type: "lining", number-width: "tabular", counter(page).at(c.location()).map(str).at(0))),
    )).flatten())
}}
#metadata(none)<closing>]"##,
                quote(if p.title.is_empty() { "Contents" } else { &p.title }),
                if m.chapters().count() > 26 { "lead + 0.1em" } else { "0.95em" }
            );
        }
        "dedication" | "epigraph" => {
            let mut s = String::new();
            for x in &p.blocks {
                let _ = writeln!(s, "#par[{}]", inlines(x.runs()));
            }
            let _ = writeln!(
                o,
                "#[#metadata(none)<opening>#v(1fr)\n#set par(justify: false, first-line-indent: 0pt, spacing: 0.9em)\n#set text(style: \"italic\", hyphenate: false)\n#align(center, block(width: 78%)[{s}])\n#v(2fr)#metadata(none)<closing>]"
            );
        }
        _ => {
            let title = quote(p.title.trim());
            let _ = writeln!(o, "#[#metadata(none)<opening>#metadata({title})<running>]\n#chapter-head(none, {title})");
            for x in &p.blocks {
                block(x, o);
            }
            let _ = writeln!(o, "#[#metadata(none)<closing>]");
        }
    }
}

/// A plain double-spaced manuscript for printing and marking up by hand.
pub fn submission(m: &Manuscript, a4: bool) -> String {
    let mut o = String::with_capacity(m.words as usize * 7 + 2000);
    let b = &m.book;
    let sur = b.author.split_whitespace().last().unwrap_or("").to_string();
    let _ = writeln!(
        o,
        r##"#set document(title: {title})
#set text(font: "EB Garamond", size: 12pt, hyphenate: false, top-edge: 0.8em, bottom-edge: -0.2em, number-type: "lining", lang: "en")
#set par(justify: false, leading: 12pt, spacing: 12pt, first-line-indent: 0.5in)
#set page(paper: {paper}, margin: 1in, header: context if here().page() > 1 {{ align(right, {head} + str(here().page() - 1)) }})
#let sc(s) = smallcaps(s)
#let ornament = block(width: 100%, align(center)[\#])
#let subhead(b) = block(width: 100%, sticky: true, align(center, b))
#let extract(b) = block(inset: (left: 0.5in, right: 0.5in), {{ set par(first-line-indent: 0pt); b }})
#let set-apart(a, b) = block(width: 100%, align(a, b))
#[#set par(leading: 4pt, spacing: 4pt, first-line-indent: 0pt)
#grid(columns: (1fr, auto), [{contact}], [#{words}])]
#align(center)[#v(2.6in)#text(size: 16pt, {title})\ #v(6pt)#{by}]"##,
        title = quote(&b.title),
        paper = if a4 { "\"a4\"" } else { "\"us-letter\"" },
        head = quote(&format!(
            "{}{} / ",
            if sur.is_empty() { String::new() } else { format!("{sur} / ") },
            b.title.to_uppercase()
        )),
        contact = std::iter::once(if b.legal_name.is_empty() { &b.author } else { &b.legal_name }.as_str())
            .chain(b.contact.lines())
            .map(|l| format!("#{}\\ ", quote(l)))
            .collect::<String>(),
        words = quote(&about_words(m.words)),
        by = quote(&format!("by {}", b.author)),
    );
    for it in &m.body {
        match it {
            Item::Part { number, title } => {
                let _ = writeln!(
                    o,
                    "#pagebreak()\n#align(center + horizon, {})",
                    quote(&format!("PART {} {}", in_words(*number).to_uppercase(), title.to_uppercase()))
                );
            }
            Item::Chapter(c) => {
                let _ = writeln!(o, "#pagebreak()\n#v(2in)\n#align(center, {})\n#v(24pt)", quote(&submission_title(c)));
                for (i, s) in c.scenes.iter().enumerate() {
                    if i > 0 {
                        let _ = writeln!(o, "#ornament");
                    }
                    for b in s {
                        block(b, &mut o);
                    }
                }
            }
        }
    }
    let _ = writeln!(o, "#align(center)[THE END]");
    o
}

pub fn submission_title(c: &Chapter) -> String {
    match (c.number, c.title.trim()) {
        (Some(n), "") => format!("Chapter {}", in_words(n)),
        (Some(n), t) => format!("Chapter {}: {t}", in_words(n)),
        (None, "") => "Untitled".into(),
        (None, t) => t.into(),
    }
}

pub fn about_words(n: i64) -> String {
    let step = if n < 17_500 { 100 } else { 1000 };
    let r = ((n + step / 2) / step).max(1) * step;
    let s = r.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("about {out} words")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::doc::text;
    #[test]
    fn text_cannot_become_code() {
        assert_eq!(quote("a\"b\\c\u{7}#x"), r#""a\"b\\c#x""#);
        assert_eq!(inline(&text("#panic(\"x\")")), r##"#"#panic(\"x\")""##);
    }
    #[test]
    fn openings_step_aside_when_they_do_not_fit() {
        let p = |s: &str| Block::para(vec![text(s)]);
        assert!(opening(&p("Short."), Opening::Drop).is_none());
        assert!(opening(&p(&format!("“{}", "Quoted ".repeat(40))), Opening::Drop).is_none());
        assert!(
            opening(&p(&"Long enough ".repeat(40)), Opening::Drop).unwrap().starts_with("#dropcap(\"L\", ([#\"ong\"]")
        );
        assert_eq!(
            opening(&p("When Mary, at last"), Opening::Caps).unwrap(),
            r##"#par[#sc("When Mary")#", at last"]"##
        );
    }
    #[test]
    fn rounds_like_an_agent_expects() {
        assert_eq!(about_words(83_412), "about 83,000 words");
        assert_eq!(about_words(4_260), "about 4,300 words");
    }
}
