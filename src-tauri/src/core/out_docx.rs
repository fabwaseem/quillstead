// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Standard manuscript format as a Word file: Times or Courier, double spaced, running header.
use super::doc::{Align, Block, Inline, Marks, note_runs};
use super::manuscript::{Item, Manuscript, in_words};
use super::out_typst::{about_words, submission_title};
use super::xml::esc;
use crate::error::Res;
use serde::Deserialize;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use zip::write::SimpleFileOptions;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub courier: bool,
    pub a4: bool,
    pub single: bool,
    /// Keep comments and revision marks, as real Word comments and tracked changes.
    pub markup: bool,
    pub title_page: bool,
}

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";

struct Out<'a> {
    body: String,
    notes: Vec<Vec<Inline>>,
    comments: Vec<(String, String, i64)>,
    ids: u32,
    author: String,
    markup: bool,
    date: &'a str,
}

fn props(m: &Marks) -> String {
    let mut s = String::new();
    for (on, t) in [
        (m.strong, "<w:b/>"),
        (m.em, "<w:i/>"),
        (m.caps, "<w:smallCaps/>"),
        (m.strike, "<w:strike/>"),
        (m.underline, "<w:u w:val=\"single\"/>"),
    ] {
        if on {
            s.push_str(t);
        }
    }
    if s.is_empty() { s } else { format!("<w:rPr>{s}</w:rPr>") }
}

fn iso(ms: i64, fallback: &str) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .filter(|_| ms > 0)
        .map_or(fallback.to_string(), |d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

impl Out<'_> {
    fn run(&mut self, r: &Inline) -> String {
        let (inner, m) = match r {
            Inline::Break => return "<w:r><w:br/></w:r>".into(),
            Inline::Text(t, m) => {
                let tag = if m.del && self.markup { "w:delText" } else { "w:t" };
                (format!("<w:r>{}<{tag} xml:space=\"preserve\">{}</{tag}></w:r>", props(m), esc(t)), m)
            }
            Inline::Footnote(t, m) => {
                self.notes.push(note_runs(t));
                (
                    format!(
                        "<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteReference w:id=\"{}\"/></w:r>",
                        self.notes.len()
                    ),
                    m,
                )
            }
        };
        if !self.markup || !(m.ins || m.del) {
            return inner;
        }
        self.ids += 1;
        let tag = if m.del { "w:del" } else { "w:ins" };
        format!(
            "<{tag} w:id=\"{}\" w:author=\"{}\" w:date=\"{}\">{inner}</{tag}>",
            self.ids,
            esc(&self.author),
            self.date
        )
    }

    fn runs(&mut self, rs: &[Inline]) -> String {
        let mut s = String::new();
        let mut open: Option<(String, usize)> = None;
        let close = |s: &mut String, o: &mut Option<(String, usize)>| {
            if let Some((_, n)) = o.take() {
                let _ = write!(s, "<w:commentRangeEnd w:id=\"{n}\"/><w:r><w:commentReference w:id=\"{n}\"/></w:r>");
            }
        };
        for r in rs {
            let c = if let Inline::Text(_, m) | Inline::Footnote(_, m) = r {
                m.comment.as_ref().filter(|_| self.markup)
            } else {
                None
            };
            if open.as_ref().map(|o| &o.0) != c.map(|c| &c.id) {
                close(&mut s, &mut open);
                if let Some(c) = c {
                    let n = self.comments.len();
                    self.comments.push((c.id.clone(), c.text.clone(), c.at));
                    let _ = write!(s, "<w:commentRangeStart w:id=\"{n}\"/>");
                    open = Some((c.id.clone(), n));
                }
            }
            let x = self.run(r);
            s.push_str(&x);
        }
        close(&mut s, &mut open);
        s
    }

    fn p(&mut self, style: &str, extra: &str, runs: &str) {
        let _ = writeln!(self.body, "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{extra}</w:pPr>{runs}</w:p>");
    }
    fn line(&mut self, style: &str, text: &str) {
        self.p(style, "", &format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", esc(text)));
    }

    fn blocks(&mut self, bs: &[Block], mut first: bool) {
        for b in bs {
            match b {
                Block::Rule => {
                    self.line("SceneBreak", "#");
                    first = true;
                }
                Block::Heading { runs, .. } => {
                    let r = self.runs(runs);
                    self.p("Heading3", "", &r);
                    first = true;
                }
                Block::Para { align, quote, runs } => {
                    let r = self.runs(runs);
                    let style = if *quote {
                        "Quote"
                    } else if first || *align != Align::Start {
                        "FirstParagraph"
                    } else {
                        "BodyText"
                    };
                    let jc = match align {
                        Align::Start => "",
                        Align::Center => "<w:jc w:val=\"center\"/>",
                        Align::End => "<w:jc w:val=\"right\"/>",
                    };
                    self.p(style, jc, &r);
                    first = false;
                }
            }
        }
    }
}

pub fn docx(m: &Manuscript, o: &Options, date: &str) -> Res<Vec<u8>> {
    let b = &m.book;
    let author = if b.author.trim().is_empty() { "Author".to_string() } else { b.author.trim().to_string() };
    let mut x = Out {
        body: String::new(),
        notes: vec![],
        comments: vec![],
        ids: 1000,
        author: author.clone(),
        markup: o.markup,
        date,
    };
    if o.title_page {
        let contact: Vec<&str> =
            std::iter::once(if b.legal_name.trim().is_empty() { author.as_str() } else { b.legal_name.trim() })
                .chain(b.contact.lines().map(str::trim).filter(|l| !l.is_empty()))
                .collect();
        for (i, l) in contact.iter().enumerate() {
            let right = if i == 0 {
                format!("<w:r><w:tab/><w:t>{}</w:t></w:r>", esc(&about_words(m.words)))
            } else {
                String::new()
            };
            x.p("Contact", "", &format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>{right}", esc(l)));
        }
        x.line("Title", &b.title);
        if !b.subtitle.trim().is_empty() {
            x.line("Subtitle", b.subtitle.trim());
        }
        x.line("Subtitle", &format!("by {author}"));
    }
    let mut opened = !o.title_page;
    for it in &m.body {
        match it {
            Item::Part { number, title } => {
                x.line(
                    if std::mem::take(&mut opened) { "Heading1First" } else { "Heading1" },
                    format!("Part {} {}", in_words(*number), title).trim(),
                );
            }
            Item::Chapter(c) => {
                x.line(if std::mem::take(&mut opened) { "Heading2First" } else { "Heading2" }, &submission_title(c));
                for (i, s) in c.scenes.iter().enumerate() {
                    if i > 0 {
                        x.line("SceneBreak", "#");
                    }
                    x.blocks(s, true);
                }
            }
        }
    }
    x.line("SceneBreak", "THE END");
    let (pw, ph) = if o.a4 { (11906, 16838) } else { (12240, 15840) };
    let sur = author.split_whitespace().last().unwrap_or("").to_string();
    let doc = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document {W}><w:body>\n{}<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId10\"/><w:pgSz w:w=\"{pw}\" w:h=\"{ph}\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>{}{}</w:sectPr></w:body></w:document>",
        x.body,
        if o.title_page { "<w:pgNumType w:start=\"0\"/>" } else { "" },
        if o.title_page { "<w:titlePg/>" } else { "" },
    );
    let header = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:hdr {W}><w:p><w:pPr><w:pStyle w:val=\"Header\"/><w:jc w:val=\"right\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{} / {} / </w:t></w:r><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:hdr>",
        esc(&sur),
        esc(&b.title.to_uppercase())
    );
    let mut notes = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:footnotes {W}><w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"
    );
    for (i, n) in std::mem::take(&mut x.notes).iter().enumerate() {
        let r: String = n.iter().map(|r| x.run(r)).collect();
        let _ = write!(
            notes,
            "<w:footnote w:id=\"{}\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/></w:pPr><w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{r}</w:p></w:footnote>",
            i + 1
        );
    }
    notes.push_str("</w:footnotes>");
    let initials: String = author.split_whitespace().filter_map(|w| w.chars().next()).collect();
    let mut comments = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:comments {W}>");
    for (i, (_, t, at)) in x.comments.iter().enumerate() {
        let ps: String =
            t.lines().map(|l| format!("<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(l))).collect();
        let _ = write!(
            comments,
            "<w:comment w:id=\"{i}\" w:author=\"{}\" w:date=\"{}\" w:initials=\"{}\">{}</w:comment>",
            esc(&author),
            iso(*at, date),
            esc(&initials),
            if ps.is_empty() { "<w:p/>".into() } else { ps }
        );
    }
    comments.push_str("</w:comments>");

    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, data: &str| -> Res<()> {
        z.start_file(name, SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated))?;
        Ok(z.write_all(data.as_bytes())?)
    };
    let types = ["document.main:document", "styles:styles", "settings:settings", "header:header1", "footnotes:footnotes", "comments:comments", "fontTable:fontTable"].map(|s| {
        let (t, f) = s.split_once(':').unwrap_or((s, s));
        format!("<Override PartName=\"/word/{f}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{t}+xml\"/>")
    });
    add(
        "[Content_Types].xml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>",
            types.concat()
        ),
    )?;
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    add(
        "_rels/.rels",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>"
        ),
    )?;
    let rels: String =
        [("rId1", "styles"), ("rId2", "settings"), ("rId3", "footnotes"), ("rId4", "comments"), ("rId5", "fontTable")]
            .iter()
            .map(|(i, n)| format!("<Relationship Id=\"{i}\" Type=\"{REL}/{n}\" Target=\"{n}.xml\"/>"))
            .collect();
    add(
        "word/_rels/document.xml.rels",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}<Relationship Id=\"rId10\" Type=\"{REL}/header\" Target=\"header1.xml\"/></Relationships>"
        ),
    )?;
    add(
        "docProps/core.xml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dcterms:created xsi:type=\"dcterms:W3CDTF\">{date}</dcterms:created><dcterms:modified xsi:type=\"dcterms:W3CDTF\">{date}</dcterms:modified></cp:coreProperties>",
            esc(&b.title),
            esc(&author)
        ),
    )?;
    let font = if o.courier { "Courier New" } else { "Times New Roman" };
    add(
        "word/fontTable.xml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:fonts {W}><w:font w:name=\"{font}\"><w:pitch w:val=\"{}\"/></w:font></w:fonts>",
            if o.courier { "fixed" } else { "variable" }
        ),
    )?;
    add(
        "word/settings.xml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings {W}><w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>"
        ),
    )?;
    add(
        "word/styles.xml",
        &styles(font, if o.single { 276 } else { 480 }, if b.language.is_empty() { "en-GB" } else { &b.language }),
    )?;
    add("word/header1.xml", &header)?;
    add("word/footnotes.xml", &notes)?;
    add("word/comments.xml", &comments)?;
    add("word/document.xml", &doc)?;
    Ok(z.finish()?.into_inner())
}

fn styles(font: &str, line: u32, lang: &str) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\" w:eastAsia=\"{font}\"/><w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/><w:lang w:val=\"{}\"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>",
        esc(lang)
    );
    let mut st = |id: &str, name: &str, p: &str, r: &str| {
        let _ = write!(
            s,
            "<w:style w:type=\"paragraph\"{} w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr>{p}</w:pPr>{}</w:style>",
            if name.starts_with(char::is_uppercase) && !matches!(id, "Title" | "Subtitle" | "Quote" | "BodyText") {
                " w:customStyle=\"1\""
            } else {
                ""
            },
            if r.is_empty() { String::new() } else { format!("<w:rPr>{r}</w:rPr>") }
        );
    };
    let dbl = format!("<w:spacing w:line=\"{line}\" w:lineRule=\"auto\"/>");
    st("BodyText", "Body Text", &format!("<w:widowControl w:val=\"0\"/>{dbl}<w:ind w:firstLine=\"720\"/>"), "");
    st(
        "FirstParagraph",
        "First Paragraph",
        &format!("<w:widowControl w:val=\"0\"/>{dbl}<w:ind w:firstLine=\"720\"/>"),
        "",
    );
    st("Quote", "Quote", &format!("{dbl}<w:ind w:left=\"720\" w:right=\"720\"/>"), "");
    st("SceneBreak", "Scene Break", &format!("<w:keepNext/>{dbl}<w:jc w:val=\"center\"/>"), "");
    st("Contact", "Contact", "<w:tabs><w:tab w:val=\"right\" w:pos=\"9360\"/></w:tabs>", "");
    st(
        "Title",
        "Title",
        "<w:spacing w:before=\"4800\" w:after=\"240\"/><w:jc w:val=\"center\"/>",
        "<w:sz w:val=\"32\"/>",
    );
    st("Subtitle", "Subtitle", &format!("{dbl}<w:jc w:val=\"center\"/>"), "");
    let ch = format!(
        "<w:keepNext/><w:pageBreakBefore/><w:spacing w:before=\"3600\" w:after=\"480\" w:line=\"{line}\" w:lineRule=\"auto\"/><w:jc w:val=\"center\"/>"
    );
    st("Heading1", "heading 1", &format!("{ch}<w:outlineLvl w:val=\"0\"/>"), "<w:b/>");
    st("Heading2", "heading 2", &format!("{ch}<w:outlineLvl w:val=\"1\"/>"), "");
    st(
        "Heading1First",
        "Heading 1 First",
        &format!("{}<w:outlineLvl w:val=\"0\"/>", ch.replace("<w:pageBreakBefore/>", "")),
        "<w:b/>",
    );
    st(
        "Heading2First",
        "Heading 2 First",
        &format!("{}<w:outlineLvl w:val=\"1\"/>", ch.replace("<w:pageBreakBefore/>", "")),
        "",
    );
    st(
        "Heading3",
        "heading 3",
        &format!("<w:keepNext/>{dbl}<w:jc w:val=\"center\"/><w:outlineLvl w:val=\"2\"/>"),
        "<w:i/>",
    );
    st("Header", "header", "", "");
    st("FootnoteText", "footnote text", "", "<w:sz w:val=\"20\"/>");
    s.push_str("<w:style w:type=\"character\" w:styleId=\"FootnoteReference\"><w:name w:val=\"footnote reference\"/><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style></w:styles>");
    s
}
