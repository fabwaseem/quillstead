// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Typst inside the program: compiles a book, keeps the pages for the preview, writes the PDF.
use crate::error::{AppError, Res};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, Timestamp};

struct Fonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    library: LazyHash<Library>,
    borrowed: Vec<String>,
    unset: Vec<char>,
}

/// Joiners, marks of direction and variation selectors have no shape of their own.
fn invisible(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0xFE00..=0xFE0F | 0xFEFF | 0xE0000..=0xE0FFF)
        || c.is_whitespace()
}

pub struct Set {
    pub doc: PagedDocument,
    pub key: u64,
    /// Families taken from this computer for letters the book fonts do not have.
    pub borrowed: Vec<String>,
    /// Characters no font here can draw.
    pub unset: Vec<char>,
}

/// Fonts of the system that cover other scripts, the bookish ones first.
#[cfg(windows)]
fn system_fonts() -> Vec<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    [
        "times.ttf",
        "yumin.ttf",
        "simsun.ttc",
        "YuGothM.ttc",
        "msgothic.ttc",
        "msyh.ttc",
        "malgun.ttf",
        "Nirmala.ttc",
        "Nirmala.ttf",
        "LeelawUI.ttf",
        "ebrima.ttf",
        "gadugi.ttf",
        "seguisym.ttf",
        "seguihis.ttf",
        "seguiemj.ttf",
    ]
    .iter()
    .map(|f| dir.join(f))
    .collect()
}
#[cfg(target_os = "macos")]
fn system_fonts() -> Vec<PathBuf> {
    let dir = Path::new("/System/Library/Fonts");
    [
        "Supplemental/Times New Roman.ttf",
        "ヒラギノ明朝 ProN.ttc",
        "Supplemental/Songti.ttc",
        "AppleSDGothicNeo.ttc",
        "Kohinoor.ttc",
        "Supplemental/Arial Unicode.ttf",
        "Apple Symbols.ttf",
        "Apple Color Emoji.ttc",
    ]
    .iter()
    .map(|f| dir.join(f))
    .collect()
}
/// Distributions keep fonts in different folders, so the usual places are searched by name.
#[cfg(not(any(windows, target_os = "macos")))]
fn system_fonts() -> Vec<PathBuf> {
    const WANTED: [&str; 8] = [
        "notoserif-regular",
        "dejavuserif.",
        "liberationserif-regular",
        "freeserif.",
        "notoserifcjk-regular",
        "notosanscjk-regular",
        "notosanssymbols",
        "notocoloremoji",
    ];
    let mut todo: Vec<(PathBuf, u8)> = vec![("/usr/share/fonts".into(), 0), ("/usr/local/share/fonts".into(), 0)];
    if let Some(home) = std::env::var_os("HOME") {
        todo.push((Path::new(&home).join(".local/share/fonts"), 0));
    }
    let mut found = vec![];
    while let Some((dir, depth)) = todo.pop() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 4 {
                    todo.push((p, depth + 1));
                }
                continue;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            if !name.ends_with(".ttf") && !name.ends_with(".otf") && !name.ends_with(".ttc") {
                continue;
            }
            if let Some(rank) = WANTED.iter().position(|w| name.starts_with(w)) {
                found.push((rank, p));
            } else if name.starts_with("noto") && name.contains("-regular") {
                found.push((WANTED.len(), p));
            }
        }
    }
    found.sort();
    found.into_iter().map(|f| f.1).collect()
}

#[derive(Default)]
pub struct Press {
    dir: PathBuf,
    fonts: OnceLock<Result<Arc<Fonts>, AppError>>,
    /// The book fonts plus what the last text with foreign letters needed.
    wide: Mutex<Option<(Vec<char>, Arc<Fonts>)>>,
    last: Mutex<Option<Arc<Set>>>,
    /// One book at a time: two at once would only take turns on memory.
    busy: Mutex<()>,
}

struct Desk {
    fonts: Arc<Fonts>,
    source: Source,
}

impl World for Desk {
    fn library(&self) -> &LazyHash<Library> {
        &self.fonts.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.fonts.book
    }
    fn main(&self) -> FileId {
        self.source.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() { Ok(self.source.clone()) } else { Err(FileError::AccessDenied) }
    }
    fn file(&self, _: FileId) -> FileResult<Bytes> {
        Err(FileError::AccessDenied)
    }
    fn font(&self, i: usize) -> Option<Font> {
        self.fonts.fonts.get(i).cloned()
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

impl Press {
    pub fn new(fonts: PathBuf) -> Self {
        Self { dir: fonts, ..Default::default() }
    }

    fn fonts(&self) -> Res<Arc<Fonts>> {
        self.fonts
            .get_or_init(|| {
                let mut fonts = vec![];
                let mut names: Vec<_> = std::fs::read_dir(&self.dir)?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "ttf"))
                    .collect();
                names.sort();
                for p in names {
                    fonts.extend(Font::iter(Bytes::new(std::fs::read(p)?)));
                }
                if fonts.is_empty() {
                    return Err(AppError::new(
                        "fonts",
                        "The book fonts are missing.",
                        "Reinstall Quillstead. Your books are not affected.",
                    ));
                }
                Ok(Arc::new(Fonts {
                    book: LazyHash::new(FontBook::from_fonts(&fonts)),
                    fonts,
                    library: LazyHash::new(Library::default()),
                    borrowed: vec![],
                    unset: vec![],
                }))
            })
            .clone()
    }

    /// The book fonts, joined by fonts of this computer when the text needs letters they lack.
    fn fonts_for(&self, text: &str) -> Res<Arc<Fonts>> {
        let base = self.fonts()?;
        let covers = |f: &Font, c: char| f.info().coverage.contains(c as u32);
        let foreign: std::collections::BTreeSet<char> =
            text.chars().filter(|c| *c as u32 > 0x2FF && !invisible(*c)).collect();
        let mut missing: Vec<char> =
            foreign.into_iter().filter(|c| !base.fonts.iter().any(|f| covers(f, *c))).collect();
        if missing.is_empty() {
            return Ok(base);
        }
        let mut wide = self.wide.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((k, f)) = wide.as_ref()
            && *k == missing
        {
            return Ok(f.clone());
        }
        let key = missing.clone();
        let mut fonts = base.fonts.clone();
        let mut borrowed = vec![];
        for path in system_fonts() {
            if missing.is_empty() {
                break;
            }
            let Ok(data) = std::fs::read(path) else { continue };
            let Some(f) = Font::iter(Bytes::new(data)).next() else { continue };
            let before = missing.len();
            missing.retain(|c| !covers(&f, *c));
            if missing.len() < before {
                borrowed.push(f.info().family.clone());
                fonts.push(f);
            }
        }
        let made = Arc::new(Fonts {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            library: LazyHash::new(Library::default()),
            borrowed,
            unset: missing,
        });
        *wide = Some((key, made.clone()));
        Ok(made)
    }

    /// Set the text, or hand back the last result when nothing changed.
    pub fn set(&self, text: String) -> Res<Arc<Set>> {
        let mut h = DefaultHasher::new();
        text.hash(&mut h);
        // JavaScript reads this number, so it stays within 53 bits.
        let key = h.finish() >> 12;
        let _turn = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = self.last().filter(|s| s.key == key) {
            return Ok(s);
        }
        let path = VirtualPath::new("book.typ").map_err(|e| AppError::internal(format!("{e:?}")))?;
        let id = FileId::new(RootedPath::new(VirtualRoot::Project, path));
        let fonts = self.fonts_for(&text)?;
        let desk = Desk { fonts: fonts.clone(), source: Source::new(id, text) };
        let done = typst::compile::<PagedDocument>(&desk);
        for w in &done.warnings {
            tracing::warn!(message = %w.message, "typesetting");
        }
        let doc = done.output.map_err(|e| {
            for d in &e {
                let at = typst::WorldExt::range(&desk, d.span);
                let near = at
                    .clone()
                    .and_then(|r| {
                        desk.source.text().get(r.start.saturating_sub(60)..(r.end + 60).min(desk.source.text().len()))
                    })
                    .unwrap_or("")
                    .to_string();
                tracing::error!(message = %d.message, ?at, %near, "typesetting failed");
            }
            AppError::new(
                "typeset",
                "The book could not be laid out.",
                "Try another theme or larger page, and check for very long unbroken words.",
            )
        })?;
        let set = Arc::new(Set { doc, key, borrowed: fonts.borrowed.clone(), unset: fonts.unset.clone() });
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(set.clone());
        typst::comemo::evict(4);
        Ok(set)
    }

    pub fn last(&self) -> Option<Arc<Set>> {
        self.last.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn forget(&self) {
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
        typst::comemo::evict(0);
    }

    /// One page as a PNG, `width` pixels wide.
    pub fn picture(&self, key: u64, page: usize, width: u32) -> Option<Vec<u8>> {
        let set = self.last().filter(|s| s.key == key)?;
        let p = set.doc.pages().get(page)?;
        let scale = f64::from(width.clamp(40, 2400)) / p.frame.size().x.to_pt();
        typst_render::render(
            p,
            &typst_render::RenderOptions { pixel_per_pt: typst::utils::Scalar::new(scale), render_bleed: false },
        )
        .encode_png()
        .ok()
    }
}

impl Set {
    pub fn pages(&self) -> usize {
        self.doc.pages().len()
    }
    /// What the writer should know about letters outside the book fonts.
    pub fn font_notes(&self) -> Vec<String> {
        let mut v = vec![];
        if !self.borrowed.is_empty() {
            v.push(format!(
                "Some letters are not in the book fonts. They are set in {} from this computer.",
                self.borrowed.join(" and ")
            ));
        }
        if !self.unset.is_empty() {
            let c: Vec<String> = self.unset.iter().take(12).map(|c| c.to_string()).collect();
            v.push(format!("No font here can draw these characters, so they print as empty boxes: {}", c.join(" ")));
        }
        v
    }
    pub fn pdf(&self, id: &str) -> Res<Vec<u8>> {
        use chrono::{Datelike, Timelike};
        let n = chrono::Utc::now();
        let when = Datetime::from_ymd_hms(
            n.year(),
            n.month() as u8,
            n.day() as u8,
            n.hour() as u8,
            n.minute() as u8,
            n.second() as u8,
        );
        let o = PdfOptions {
            ident: Smart::Custom(id.to_string()),
            creator: Smart::Custom(Some("Quillstead".into())),
            timestamp: when.map(Timestamp::new_utc),
            ..Default::default()
        };
        typst_pdf::pdf(&self.doc, &o).map_err(|e| {
            tracing::error!(?e, "pdf");
            AppError::new("pdf", "The PDF could not be written.", "Try another theme, then report this if it stays.")
        })
    }
}

/// Write next to the target, then swap: a failed export never damages the previous one.
pub fn write_whole(path: &Path, data: &[u8]) -> Res<()> {
    let part = path.with_extension("quillstead-part");
    let done = (|| {
        let mut f = std::fs::File::create(&part)?;
        std::io::Write::write_all(&mut f, data)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&part, path)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    Ok(done?)
}
