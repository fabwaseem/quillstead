// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Book making: themes, preview and every kind of export.
use super::{State, checked};
use crate::core::manuscript::{self, Manuscript};
use crate::core::theme::{Design, ORNAMENTS, THEMES, TRIMS, Theme};
use crate::core::{out_docx, out_epub, out_text, out_typst};
use crate::engine::press::{Set, write_whole};
use crate::error::{AppError, Res};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize)]
pub struct Shelf {
    pub themes: Vec<Theme>,
    pub trims: Vec<(&'static str, f64, f64, &'static str)>,
    pub ornaments: Vec<(&'static str, f64, f64, &'static str)>,
}
#[tauri::command]
pub fn themes() -> Shelf {
    Shelf { themes: THEMES.to_vec(), trims: TRIMS.to_vec(), ornaments: ORNAMENTS.to_vec() }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Laid {
    pub key: u64,
    pub pages: usize,
    pub width: f64,
    pub height: f64,
    /// First page of every chapter: node and zero-based page.
    pub chapters: Vec<(i64, usize)>,
    pub body_start: usize,
    /// Spine width in millimetres on usual cream paper.
    pub spine: f64,
    pub ms: u128,
}

/// 0.0025 in a page: the figure the large print-on-demand services publish for cream paper.
pub fn spine(pages: usize) -> f64 {
    (pages as f64 * 0.0025 * 25.4 * 10.0).round() / 10.0
}

/// The gutter depends on the page count, and the page count on the gutter. Two rounds settle it.
fn lay(app: &super::App, m: &Manuscript, d: &Design) -> Res<Arc<Set>> {
    manuscript::require_text(m)?;
    let (w, h) = d.trim();
    let guess = (m.words as f64 / (w * h * 6.6)) as usize + 12;
    let set = app.press.set(out_typst::book(m, d, guess))?;
    if out_typst::margins(d, guess) == out_typst::margins(d, set.pages()) {
        Ok(set)
    } else {
        app.press.set(out_typst::book(m, d, set.pages()))
    }
}

fn starts(m: &Manuscript, set: &Set) -> (Vec<(i64, usize)>, usize) {
    use typst::foundations::{Label, Selector};
    use typst::utils::PicoStr;
    let intro = set.doc.introspector();
    let find = |l: &str| -> Vec<usize> {
        use typst::introspection::Introspector;
        let Some(l) = Label::new(PicoStr::intern(l)) else { return vec![] };
        intro
            .query(&Selector::Label(l))
            .iter()
            .filter_map(|c| c.location())
            .filter_map(|l| intro.page(l))
            .map(|p| p.get() - 1)
            .collect()
    };
    (m.chapters().map(|c| c.id).zip(find("chapter")).collect(), find("body-start").first().copied().unwrap_or(0))
}

#[tauri::command(async)]
pub fn book_lay(app: State, design: Design) -> Res<Laid> {
    let t = std::time::Instant::now();
    let m = app.with(|p| manuscript::gather(p, false))?;
    let set = lay(&app, &m, &design)?;
    let (w, h) = design.trim();
    let (chapters, body_start) = starts(&m, &set);
    Ok(Laid {
        key: set.key,
        pages: set.pages(),
        width: w,
        height: h,
        chapters,
        body_start,
        spine: spine(set.pages()),
        ms: t.elapsed().as_millis(),
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Job {
    Epub {
        design: Design,
    },
    Pdf {
        design: Design,
    },
    Docx {
        options: out_docx::Options,
    },
    /// The double-spaced manuscript as a PDF, for printing.
    Submission {
        a4: bool,
    },
    Markdown,
    Text,
}

#[derive(Serialize)]
pub struct Exported {
    pub path: String,
    pub bytes: usize,
    pub pages: Option<usize>,
    pub notes: Vec<String>,
}

fn remember_sent(p: &crate::db::project::Project, m: &Manuscript) -> Res<()> {
    let mut sent: Vec<u64> = p.meta("sent")?.unwrap_or_default();
    let have: std::collections::HashSet<u64> = sent.iter().copied().collect();
    let new: std::collections::HashSet<u64> = m
        .chapters()
        .flat_map(|c| c.scenes.iter().flatten())
        .map(crate::core::returned::mark)
        .filter(|h| !have.contains(h))
        .collect();
    sent.extend(new);
    // Twenty novels' worth is plenty; the oldest go first.
    let over = sent.len().saturating_sub(200_000);
    sent.drain(..over);
    p.set_meta("sent", &sent)
}

#[tauri::command(async)]
pub fn export(app: State, path: String, job: Job, id: u32) -> Res<Exported> {
    let stop = app.stop_flag(id);
    let done = run(&app, &path, job, &stop);
    app.stops.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
    done
}
#[tauri::command]
pub fn stop_job(app: State, id: u32) {
    if let Some(f) = app.stops.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
        f.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

fn run(app: &super::App, path: &str, job: Job, stop: &std::sync::atomic::AtomicBool) -> Res<Exported> {
    let path = checked(path)?;
    let raw = matches!(&job, Job::Docx { options } if options.markup);
    let (m, uid, cover) = app.with(|p| Ok((manuscript::gather(p, raw)?, p.uid()?, p.cover()?)))?;
    manuscript::require_text(&m)?;
    let mut notes = vec![];
    let mut pages = None;
    let date = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let word = matches!(job, Job::Docx { .. });
    let data = match job {
        Job::Epub { design } => {
            let d = design;
            if cover.is_none() {
                notes.push("There is no cover picture. Most shops ask for one.".into());
            }
            let x = out_epub::Extras {
                cover: cover.as_ref().map(|(m, d)| (m.as_str(), d.as_slice())),
                uid: &uid,
                modified: &date,
            };
            out_epub::epub(&m, &d, &x, |f| Ok(std::fs::read(app.resource_dir.join("fonts").join(f))?))?
        }
        Job::Pdf { design } => {
            let d = design;
            let set = lay(app, &m, &d)?;
            pages = Some(set.pages());
            notes.extend(set.font_notes());
            if set.pages() < 24 {
                notes.push(format!(
                    "{} pages is less than the 24 most print services need for a paperback.",
                    set.pages()
                ));
            }
            set.pdf(&uid)?
        }
        Job::Submission { a4 } => {
            let set = app.press.set(out_typst::submission(&m, a4))?;
            pages = Some(set.pages());
            notes.extend(set.font_notes());
            set.pdf(&format!("{uid}-manuscript"))?
        }
        Job::Docx { options } => out_docx::docx(&m, &options, &date)?,
        Job::Markdown => out_text::markdown(&m).into_bytes(),
        Job::Text => out_text::text(&m).into_bytes(),
    };
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(AppError::cancelled());
    }
    write_whole(&path, &data)?;
    if word {
        // Known when the file comes back from an editor. The export is good without it.
        let _ = app.with(|p| remember_sent(p, &m));
    }
    let path = path.to_string_lossy().into_owned();
    app.db.set("lastExport", Some(&path))?;
    Ok(Exported { path, bytes: data.len(), pages, notes })
}

/// Any picture becomes a JPEG or PNG of a size every shop accepts.
#[tauri::command(async)]
pub fn cover_set(app: State, path: Option<String>) -> Res<Option<(u32, u32)>> {
    let Some(path) = path else {
        app.with(|p| p.set_cover(None))?;
        return Ok(None);
    };
    let bad = || AppError::new("cover", "That picture could not be read.", "Use a JPEG, PNG or WebP file.");
    let data = std::fs::read(checked(&path)?)?;
    let r = image::ImageReader::new(std::io::Cursor::new(&data)).with_guessed_format()?;
    let png = r.format() == Some(image::ImageFormat::Png);
    let img = r.decode().map_err(|_| bad())?;
    let (w, h) = (img.width(), img.height());
    let img = if w.max(h) > 2560 { img.resize(2560, 2560, image::imageops::FilterType::Lanczos3) } else { img };
    let mut out = std::io::Cursor::new(vec![]);
    let mime = if png && img.color().has_alpha() {
        img.write_to(&mut out, image::ImageFormat::Png).map_err(|_| bad())?;
        "image/png"
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
            .encode_image(&img.to_rgb8())
            .map_err(|_| bad())?;
        "image/jpeg"
    };
    app.with(|p| p.set_cover(Some((mime, out.get_ref()))))?;
    Ok(Some((w, h)))
}
