// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! EPUB 3 with an EPUB 2 table of contents for old readers. Checked with EPUBCheck.
use super::doc::{Align, Block, Inline, Marks, note_runs};
use super::manuscript::{Chapter, Item, Manuscript, Matter, in_words, roman};
use super::out_typst::{chapter_name, copyright_lines, series_line};
use super::theme::{Case, Design, Number, Opening, Theme, font_files, has_small_caps, ornament};
use super::xml::esc;
use crate::error::{AppError, Res};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use zip::write::SimpleFileOptions;

struct Page {
    file: String,
    title: String,
    /// Shown in the contents, and how deep.
    toc: Option<u8>,
    body: String,
    kind: &'static str,
    svg: bool,
}

struct Ctx<'a> {
    t: &'a Theme,
    notes: Vec<String>,
    svg: bool,
}

fn marked(t: &str, m: &Marks) -> String {
    let mut s = esc(t);
    for (on, a, b) in [
        (m.caps, "<span class=\"sc\">", "</span>"),
        (m.strike, "<s>", "</s>"),
        (m.underline, "<span class=\"u\">", "</span>"),
        (m.strong, "<strong>", "</strong>"),
        (m.em, "<em>", "</em>"),
    ] {
        if on {
            s = format!("{a}{s}{b}");
        }
    }
    s
}

impl Ctx<'_> {
    fn runs(&mut self, r: &[Inline]) -> String {
        r.iter()
            .map(|r| match r {
                Inline::Text(t, m) => marked(t, m),
                Inline::Break => "<br/>".into(),
                Inline::Footnote(t, _) => {
                    let note = note_runs(t)
                        .iter()
                        .map(|r| if let Inline::Text(t, m) = r { marked(t, m) } else { String::new() })
                        .collect::<String>();
                    self.notes.push(note);
                    let n = self.notes.len();
                    format!(
                        "<a class=\"ref\" epub:type=\"noteref\" role=\"doc-noteref\" id=\"r{n}\" href=\"#n{n}\">{n}</a>"
                    )
                }
            })
            .collect()
    }
    fn ornament(&mut self) -> String {
        let (id, w, h, svg) = ornament(self.t.ornament);
        match *id {
            "asterisks" => "<div class=\"brk\" role=\"separator\">* * *</div>\n".into(),
            "space" => "<div class=\"gap\" role=\"separator\">\u{a0}</div>\n".into(),
            _ => {
                self.svg = true;
                format!(
                    "<div class=\"brk\" role=\"separator\"><svg xmlns=\"http://www.w3.org/2000/svg\" aria-hidden=\"true\" width=\"{}em\" height=\"{}em\" viewBox=\"0 0 {w} {h}\">{svg}</svg></div>\n",
                    w / 12.0,
                    h / 12.0
                )
            }
        }
    }
    fn blocks(&mut self, bs: &[Block], first: bool) -> String {
        let mut o = String::new();
        let mut fresh = true;
        let mut quote = false;
        for (i, b) in bs.iter().enumerate() {
            let q = matches!(b, Block::Para { quote: true, .. });
            if q != quote {
                o.push_str(if q { "<blockquote>\n" } else { "</blockquote>\n" });
                quote = q;
                fresh = true;
            }
            match b {
                Block::Rule => {
                    o.push_str(&self.ornament());
                    fresh = true;
                }
                Block::Heading { runs, .. } => {
                    let r = self.runs(runs);
                    let _ = writeln!(o, "<p class=\"sub\">{r}</p>");
                    fresh = true;
                }
                Block::Para { align, runs, .. } => {
                    let open = i == 0 && first && !q && *align == Align::Start;
                    let start = match runs.first() {
                        Some(Inline::Text(t, _)) => t.chars().next().is_some_and(char::is_alphabetic),
                        _ => false,
                    };
                    let long =
                        runs.iter().map(|r| if let Inline::Text(t, _) = r { t.len() } else { 0 }).sum::<usize>() > 170;
                    let class = match (open.then_some(self.t.opening), align) {
                        (_, Align::Center) => "mid",
                        (_, Align::End) => "end",
                        (Some(Opening::Drop), _) if start && long => "first drop",
                        (Some(Opening::Caps), _) => "first line",
                        _ if fresh => "first",
                        _ => "",
                    };
                    let r = self.runs(runs);
                    let _ = if class.is_empty() {
                        writeln!(o, "<p>{r}</p>")
                    } else {
                        writeln!(o, "<p class=\"{class}\">{r}</p>")
                    };
                    fresh = false;
                }
            }
        }
        if quote {
            o.push_str("</blockquote>\n");
        }
        o
    }
    fn end_notes(&mut self) -> String {
        let mut o = String::new();
        if !self.notes.is_empty() {
            o.push_str(
                "<section class=\"notes\" epub:type=\"footnotes\" role=\"doc-endnotes\" aria-label=\"Notes\">\n",
            );
            for (i, n) in self.notes.iter().enumerate() {
                let k = i + 1;
                let _ = writeln!(
                    o,
                    "<aside epub:type=\"footnote\" id=\"n{k}\"><p><a href=\"#r{k}\" role=\"doc-backlink\" aria-label=\"Back to the text\">{k}</a> {n}</p></aside>"
                );
            }
            o.push_str("</section>\n");
        }
        o
    }
}

fn head_number(t: &Theme, n: Option<usize>) -> Option<String> {
    n.and_then(|n| match t.number {
        Number::None => None,
        Number::Digit => Some(n.to_string()),
        Number::Word => Some(in_words(n)),
        Number::Roman => Some(roman(n)),
    })
}

fn chapter(t: &Theme, c: &Chapter, file: String, deep: u8) -> Page {
    let mut x = Ctx { t, notes: vec![], svg: false };
    let name = chapter_name(t, c);
    let num = head_number(t, c.number);
    let title = c.title.trim();
    let mut b = String::from("<header class=\"open\"><h1>");
    match (&num, title) {
        (Some(n), "") => {
            let _ = write!(b, "<span class=\"num\">{}</span>", esc(n));
        }
        (Some(n), s) => {
            let _ = write!(b, "<span class=\"num\">{}</span> <span class=\"name\">{}</span>", esc(n), esc(s));
        }
        (None, _) => {
            let _ = write!(b, "<span class=\"name\">{}</span>", esc(&name));
        }
    }
    b.push_str("</h1></header>\n");
    for (i, s) in c.scenes.iter().enumerate() {
        if i > 0 {
            b.push_str(&x.ornament());
        }
        b.push_str(&x.blocks(s, i == 0));
    }
    b.push_str(&x.end_notes());
    Page {
        file,
        title: match (&num, title.is_empty()) {
            (Some(n), false) => format!("{n}. {title}"),
            _ => name,
        },
        toc: Some(deep),
        body: b,
        kind: "bodymatter chapter",
        svg: x.svg,
    }
}

fn matter(m: &Manuscript, t: &Theme, p: &Matter, file: String, front: bool) -> Option<Page> {
    let mut x = Ctx { t, notes: vec![], svg: false };
    let own = p.blocks.iter().any(|b| !b.runs().is_empty());
    let (kind, toc, body) = match p.role.as_str() {
        "contents" => return None,
        "half" => {
            ("halftitlepage", None, format!("<div class=\"page\"><p class=\"half\">{}</p></div>", esc(&m.book.title)))
        }
        "title" => {
            let mut b = format!("<div class=\"page\"><h1 class=\"book\">{}</h1>\n", esc(&m.book.title));
            if !m.book.subtitle.trim().is_empty() {
                let _ = writeln!(b, "<p class=\"subtitle\">{}</p>", esc(m.book.subtitle.trim()));
            }
            if let Some(s) = series_line(m) {
                let _ = writeln!(b, "<p class=\"series\">{}</p>", esc(&s));
            }
            b.push_str(&x.ornament());
            let _ = writeln!(b, "<p class=\"by\">{}</p>", esc(m.book.author.trim()));
            if !m.book.publisher.trim().is_empty() {
                let _ = writeln!(b, "<p class=\"house\">{}</p>", esc(m.book.publisher.trim()));
            }
            b.push_str("</div>");
            ("titlepage", None, b)
        }
        "copyright" if !own => (
            "copyright-page",
            None,
            format!(
                "<div class=\"legal\">{}</div>",
                copyright_lines(m, false).iter().map(|l| format!("<p>{}</p>", esc(l))).collect::<Vec<_>>().join("\n")
            ),
        ),
        "dedication" | "epigraph" => (
            if p.role == "dedication" { "dedication" } else { "epigraph" },
            None,
            format!("<div class=\"page quiet\">{}</div>", x.blocks(&p.blocks, false)),
        ),
        role => {
            let b = format!(
                "<header class=\"open\"><h1><span class=\"name\">{}</span></h1></header>\n{}{}",
                esc(p.title.trim()),
                x.blocks(&p.blocks, false),
                x.end_notes()
            );
            let kind = match role {
                "acknowledgements" => "acknowledgments",
                "foreword" => "foreword",
                "preface" => "preface",
                "afterword" => "afterword",
                "copyright" => "copyright-page",
                _ => "",
            };
            (kind, Some(1), b)
        }
    };
    let _ = front;
    Some(Page {
        file,
        title: if p.title.trim().is_empty() { "Untitled".into() } else { p.title.trim().into() },
        toc,
        body,
        kind,
        svg: x.svg,
    })
}

fn css(t: &Theme, d: &Design) -> String {
    let mut o = String::new();
    let fam = |f: &str| if f == "Alegreya Sans" { format!("\"{f}\", sans-serif") } else { format!("\"{f}\", serif") };
    if !d.no_fonts {
        for f in BTreeSet::from([t.body, t.display]) {
            for (file, w, i) in font_files(f) {
                let _ = writeln!(
                    o,
                    "@font-face {{ font-family: \"{f}\"; font-weight: {}; font-style: {}; src: url(\"fonts/{file}\"); }}",
                    if w == 500 { 400 } else { w },
                    if i { "italic" } else { "normal" }
                );
            }
        }
        let _ = writeln!(
            o,
            "body {{ font-family: {}; }}\nh1, .num, .name, .book, .half {{ font-family: {}; }}",
            fam(t.body),
            fam(t.display)
        );
    }
    let sc = |f: &str| {
        if has_small_caps(f) || d.no_fonts {
            "font-variant: small-caps; text-transform: lowercase;"
        } else {
            "text-transform: uppercase; font-size: 0.8em; letter-spacing: 0.06em;"
        }
    };
    let case = |c: Case| match c {
        Case::Plain => String::new(),
        Case::Upper => "text-transform: uppercase; letter-spacing: 0.05em;".into(),
        Case::Small => format!("{} letter-spacing: 0.06em;", sc(t.display)),
    };
    let side = if t.left { "left" } else { "center" };
    let _ = write!(
        o,
        r#"
body {{ margin: 0 5%; line-height: {lead}; }}
p {{ margin: 0; text-indent: 1.3em; text-align: {al}; {hy} widows: 2; orphans: 2; }}
p.first, p.mid, p.end, p.sub, .page p, .legal p, .notes p {{ text-indent: 0; }}
p.mid, p.sub {{ text-align: center; }}
p.end {{ text-align: right; }}
p.sub {{ margin: 1.4em 0 0.6em; {scb} break-after: avoid; }}
blockquote {{ margin: 1em 1.4em; }}
.sc {{ {scb} }}
.u {{ text-decoration: underline; }}
p.drop::first-letter {{ float: left; font-family: {disp}; font-size: 3.4em; line-height: 0.8; padding: 0.08em 0.06em 0 0; }}
p.line::first-line {{ font-variant: small-caps; }}
.open {{ margin: 15% 0 2.4em; text-align: {side}; break-inside: avoid; }}
h1 {{ margin: 0; font-weight: normal; font-size: 1em; line-height: 1.15; hyphens: none; }}
.num, .name {{ display: block; }}
.num {{ font-size: {ns}em; {nc} }}
.name {{ font-size: {ts}em; {ti} {tb} {tc} }}
.num + .name {{ margin-top: 0.45em; {rule} }}
.brk {{ text-align: center; margin: 1.3em 0; break-after: avoid; }}
.gap {{ margin: 0.6em 0; }}
.page {{ text-align: center; margin-top: 28%; }}
.page p {{ text-align: center; }}
.quiet {{ font-style: italic; margin-left: 10%; margin-right: 10%; }}
.quiet p {{ margin-bottom: 0.8em; }}
.book, .half {{ font-size: 2.2em; {ti} }}
.half {{ font-size: 1.5em; }}
.subtitle {{ font-size: 1.2em; margin-top: 0.8em; }}
.series {{ font-style: italic; margin-top: 0.8em; }}
.by {{ font-size: 1.3em; margin-top: 1.6em; }}
.house {{ margin-top: 5em; {scb} }}
.legal {{ margin-top: 20%; font-size: 0.85em; }}
.legal p {{ text-align: left; margin-bottom: 1em; }}
.part {{ margin-top: 32%; text-align: center; }}
a.ref {{ font-size: 0.7em; vertical-align: super; line-height: 0; text-decoration: none; }}
.notes {{ margin-top: 2.5em; padding-top: 0.8em; border-top: 1px solid; font-size: 0.85em; }}
.notes p {{ margin-bottom: 0.5em; }}
nav ol {{ list-style: none; padding: 0; margin: 0; }}
nav ol ol {{ padding-left: 1.4em; }}
nav li {{ margin: 0.5em 0; }}
nav a {{ text-decoration: none; }}
"#,
        lead = t.leading + 0.12,
        al = if t.ragged { "left" } else { "justify" },
        hy = if t.ragged { "hyphens: manual;" } else { "hyphens: auto;" },
        scb = sc(t.body),
        disp = if d.no_fonts { "inherit".into() } else { fam(t.display) },
        ns = t.number_size,
        nc = case(t.number_case),
        ts = t.title_size.min(2.2),
        ti = if t.title_italic { "font-style: italic;" } else { "" },
        tb = if t.title_bold { "font-weight: bold;" } else { "" },
        tc = case(t.title_case),
        rule = if t.rule > 0.0 {
            format!("border-top: {}px solid; padding-top: 0.5em;", t.rule.max(1.0))
        } else {
            String::new()
        },
    );
    o
}

fn xhtml(lang: &str, title: &str, kind: &str, body: &str) -> String {
    let ty = if kind.is_empty() { String::new() } else { format!(" epub:type=\"{kind}\"") };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{lang}\" xml:lang=\"{lang}\">\n<head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/></head>\n<body{ty}>\n{body}\n</body>\n</html>\n",
        esc(title)
    )
}

pub struct Extras<'a> {
    pub cover: Option<(&'a str, &'a [u8])>,
    pub uid: &'a str,
    /// 2026-12-24T10:00:00Z
    pub modified: &'a str,
}

pub fn epub(m: &Manuscript, d: &Design, x: &Extras, font: impl Fn(&str) -> Res<Vec<u8>>) -> Res<Vec<u8>> {
    let t = d.theme();
    let lang = if m.book.language.is_empty() { "en" } else { &m.book.language };
    let mut pages: Vec<Page> = vec![];
    let mut contents = "Contents".to_string();
    let mut toc_at = None;
    for (i, p) in m.front.iter().enumerate() {
        if p.role == "contents" {
            contents = if p.title.is_empty() { contents } else { p.title.clone() };
            toc_at = Some(pages.len());
        }
        pages.extend(matter(m, &t, p, format!("front{}.xhtml", i + 1), true));
    }
    let start = pages.len();
    let (mut parts, mut deep, mut ch) = (0, 1, 0);
    let many = m.body.iter().filter(|i| matches!(i, Item::Part { .. })).count() > 1;
    for it in &m.body {
        match it {
            Item::Part { number, title } => {
                parts += 1;
                deep = 2;
                let label = format!("Part {}", in_words(*number));
                let name = if title.trim().is_empty() { label.clone() } else { title.trim().to_string() };
                let sub = if many && !title.trim().is_empty() {
                    format!("<span class=\"num\">{}</span> ", esc(&label))
                } else {
                    String::new()
                };
                pages.push(Page {
                    file: format!("part{parts}.xhtml"),
                    title: name.clone(),
                    toc: Some(1),
                    body: format!("<div class=\"part\"><h1>{sub}<span class=\"name\">{}</span></h1></div>", esc(&name)),
                    kind: "bodymatter part",
                    svg: false,
                });
            }
            Item::Chapter(c) => {
                ch += 1;
                pages.push(chapter(&t, c, format!("chapter{ch}.xhtml"), deep));
            }
        }
    }
    for (i, p) in m.back.iter().enumerate() {
        pages.extend(matter(m, &t, p, format!("back{}.xhtml", i + 1), false));
    }

    // Contents, as nested lists.
    let entries: Vec<(&Page, u8)> = pages.iter().filter_map(|p| p.toc.map(|d| (p, d))).collect();
    let mut nav = String::new();
    let mut ncx = String::new();
    for (i, (p, d)) in entries.iter().enumerate() {
        let kids = entries.get(i + 1).is_some_and(|n| n.1 > *d);
        let _ = write!(nav, "<li><a href=\"{}\">{}</a>", p.file, esc(&p.title));
        let _ = write!(
            ncx,
            "<navPoint id=\"p{0}\" playOrder=\"{0}\"><navLabel><text>{1}</text></navLabel><content src=\"{2}\"/>",
            i + 1,
            esc(&p.title),
            p.file
        );
        if kids {
            nav.push_str("<ol>\n");
        } else {
            nav.push_str("</li>\n");
            ncx.push_str("</navPoint>\n");
            let next = entries.get(i + 1).map_or(1, |n| n.1);
            for _ in next..*d {
                nav.push_str("</ol></li>\n");
                ncx.push_str("</navPoint>\n");
            }
        }
    }
    let first = pages.get(start).map_or("nav.xhtml", |p| p.file.as_str()).to_string();
    let nav = format!(
        "<nav epub:type=\"toc\" role=\"doc-toc\"><h1 class=\"open\"><span class=\"name\">{}</span></h1>\n<ol>\n{nav}</ol></nav>\n<nav epub:type=\"landmarks\" hidden=\"hidden\"><ol><li><a epub:type=\"toc\" href=\"nav.xhtml\">{}</a></li><li><a epub:type=\"bodymatter\" href=\"{first}\">Start of the story</a></li></ol></nav>",
        esc(&contents),
        esc(&contents)
    );

    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let plain = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let packed = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, o: SimpleFileOptions, data: &[u8]| -> Res<()> {
        z.start_file(name, o)?;
        z.write_all(data).map_err(AppError::from)
    };
    add("mimetype", plain, b"application/epub+zip")?;
    add("META-INF/container.xml", packed, b"<?xml version=\"1.0\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/package.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>")?;
    let mut manifest = String::from(
        "<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n<item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n<item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>\n",
    );
    let mut spine = String::new();
    let isbn: String = m.book.isbn_ebook.chars().filter(|c| c.is_ascii_digit() || *c == 'X').collect();
    let id = if isbn.len() == 13 { format!("urn:isbn:{isbn}") } else { format!("urn:uuid:{}", hyphenate(x.uid)) };
    if let Some((mime, data)) = x.cover {
        let ext = if mime == "image/png" { "png" } else { "jpg" };
        add(&format!("OEBPS/cover.{ext}"), plain, data)?;
        let _ = writeln!(
            manifest,
            "<item id=\"cover-image\" href=\"cover.{ext}\" media-type=\"{mime}\" properties=\"cover-image\"/>\n<item id=\"cover\" href=\"cover.xhtml\" media-type=\"application/xhtml+xml\"/>"
        );
        spine.push_str("<itemref idref=\"cover\"/>\n");
        let body = format!(
            "<div style=\"text-align:center\"><img src=\"cover.{ext}\" alt=\"Cover of {}\" style=\"max-width:100%;max-height:100%\"/></div>",
            esc(&m.book.title)
        );
        add("OEBPS/cover.xhtml", packed, xhtml(lang, "Cover", "cover", &body).as_bytes())?;
    }
    for (i, p) in pages.iter().enumerate() {
        if toc_at == Some(i) {
            spine.push_str("<itemref idref=\"nav\"/>\n");
        }
        add(&format!("OEBPS/{}", p.file), packed, xhtml(lang, &p.title, p.kind, &p.body).as_bytes())?;
        let _ = writeln!(
            manifest,
            "<item id=\"t{i}\" href=\"{}\" media-type=\"application/xhtml+xml\"{}/>",
            p.file,
            if p.svg { " properties=\"svg\"" } else { "" }
        );
        let _ = writeln!(spine, "<itemref idref=\"t{i}\"/>");
    }
    if toc_at.is_none() {
        spine.push_str("<itemref idref=\"nav\" linear=\"no\"/>\n");
    }
    add("OEBPS/nav.xhtml", packed, xhtml(lang, &contents, "", &nav).as_bytes())?;
    let depth = entries.iter().map(|e| e.1).max().unwrap_or(1);
    add(
        "OEBPS/toc.ncx",
        packed,
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\"><head><meta name=\"dtb:uid\" content=\"{}\"/><meta name=\"dtb:depth\" content=\"{depth}\"/><meta name=\"dtb:totalPageCount\" content=\"0\"/><meta name=\"dtb:maxPageNumber\" content=\"0\"/></head><docTitle><text>{}</text></docTitle><navMap>\n{ncx}</navMap></ncx>", esc(&id), esc(&m.book.title)).as_bytes(),
    )?;
    add("OEBPS/style.css", packed, css(&t, d).as_bytes())?;
    if !d.no_fonts {
        for f in BTreeSet::from([t.body, t.display]) {
            for (file, ..) in font_files(f) {
                add(&format!("OEBPS/fonts/{file}"), packed, &font(file)?)?;
                let _ = writeln!(
                    manifest,
                    "<item id=\"f-{}\" href=\"fonts/{file}\" media-type=\"font/ttf\"/>",
                    file.trim_end_matches(".ttf")
                );
            }
        }
    }
    let mut meta = format!(
        "<dc:identifier id=\"uid\">{}</dc:identifier>\n<dc:title>{}</dc:title>\n<dc:language>{}</dc:language>\n<meta property=\"dcterms:modified\">{}</meta>\n",
        esc(&id),
        esc(if m.book.title.trim().is_empty() { "Untitled" } else { &m.book.title }),
        esc(lang),
        x.modified
    );
    let mut put = |tag: &str, v: &str| {
        if !v.trim().is_empty() {
            let _ = writeln!(meta, "<{tag}>{}</{}>", esc(v.trim()), tag.split(' ').next().unwrap_or(tag));
        }
    };
    put("dc:creator id=\"author\"", &m.book.author);
    put("dc:publisher", &m.book.publisher);
    put("dc:description", &m.book.description);
    put("dc:date", &m.book.year);
    put("dc:rights", copyright_lines(m, false).first().map_or("", String::as_str));
    if !m.book.author.trim().is_empty() {
        meta.push_str("<meta refines=\"#author\" property=\"role\" scheme=\"marc:relators\">aut</meta>\n");
    }
    if !m.book.series.trim().is_empty() {
        let _ = writeln!(
            meta,
            "<meta property=\"belongs-to-collection\" id=\"series\">{}</meta>\n<meta refines=\"#series\" property=\"collection-type\">series</meta>",
            esc(m.book.series.trim())
        );
        if m.book.series_number.trim().parse::<f64>().is_ok() {
            let _ = writeln!(
                meta,
                "<meta refines=\"#series\" property=\"group-position\">{}</meta>",
                esc(m.book.series_number.trim())
            );
        }
    }
    if x.cover.is_some() {
        meta.push_str("<meta name=\"cover\" content=\"cover-image\"/>\n");
    }
    for (k, v) in [
        ("accessMode", "textual"),
        ("accessModeSufficient", "textual"),
        ("accessibilityFeature", "tableOfContents"),
        ("accessibilityFeature", "readingOrder"),
        ("accessibilityFeature", "structuralNavigation"),
        ("accessibilityHazard", "none"),
        (
            "accessibilitySummary",
            "A novel in reflowable text with a linked table of contents. Decorations are marked as such.",
        ),
    ] {
        let _ = writeln!(meta, "<meta property=\"schema:{k}\">{v}</meta>");
    }
    add(
        "OEBPS/package.opf",
        packed,
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\" xml:lang=\"{lang}\" prefix=\"schema: http://schema.org/\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n{meta}</metadata>\n<manifest>\n{manifest}</manifest>\n<spine toc=\"ncx\">\n{spine}</spine>\n</package>\n").as_bytes(),
    )?;
    Ok(z.finish()?.into_inner())
}

fn hyphenate(u: &str) -> String {
    if u.len() == 32 && u.is_ascii() {
        format!("{}-{}-{}-{}-{}", &u[..8], &u[8..12], &u[12..16], &u[16..20], &u[20..])
    } else {
        u.into()
    }
}
