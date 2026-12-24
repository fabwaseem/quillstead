// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Reads a file from another program into parts, chapters and scenes.
use crate::core::bring::{self, Brought};
use crate::core::doc;
use crate::core::{in_docx, in_rtf, in_scriv};
use crate::db::structure::Piece;
use crate::error::{AppError, Res};
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// Leave breaks inside one scene instead of starting a new one.
    pub keep_breaks: bool,
    pub smarten: bool,
}

pub fn read(path: &Path, o: &Options) -> Res<Brought> {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mut b = if ext == "scriv" || ext == "scrivx" {
        in_scriv::read(path)?
    } else {
        let size = path.metadata()?.len();
        if size > 200 * 1024 * 1024 {
            return Err(AppError::new(
                "too_big",
                "This file is too large to be a manuscript.",
                "Save it again from its own program, without pictures.",
            ));
        }
        let data = std::fs::read(path)?;
        let mut b = Brought { title: stem.clone(), ..Default::default() };
        let lines = match ext.as_str() {
            "docx" => {
                let w = in_docx::read(std::io::Cursor::new(data))?;
                if !w.title.is_empty() {
                    b.title = w.title;
                }
                b.author = w.author;
                b.warnings = w.warnings;
                w.lines
            }
            "rtf" => in_rtf::read(&data)?,
            "md" | "markdown" => bring::from_markdown(&decode(&data)),
            "txt" => bring::from_text(&decode(&data)),
            "doc" => {
                return Err(AppError::new(
                    "old_word",
                    "Old .doc files cannot be read directly.",
                    "Open it in Word or LibreOffice, save it as .docx, and import that.",
                ));
            }
            _ => {
                return Err(AppError::new(
                    "kind",
                    "Quillstead cannot read that kind of file.",
                    "Use DOCX, RTF, Markdown, plain text or a Scrivener project.",
                ));
            }
        };
        b.pieces = bring::shape(lines, o.keep_breaks);
        b
    };
    // One part around everything is the book's own title, not a part.
    if b.pieces.len() == 1
        && b.pieces[0].kind == "part"
        && let Some(p) = b.pieces.pop()
    {
        if b.title == stem || b.title.is_empty() {
            b.title = p.title;
        }
        b.pieces = p.kids;
    }
    if o.smarten {
        fn walk(v: &mut [Piece]) {
            for p in v {
                doc::smarten(&mut p.blocks);
                walk(&mut p.kids);
            }
        }
        walk(&mut b.pieces);
    }
    if b.pieces.iter().map(Piece::words).sum::<i64>() == 0 {
        return Err(AppError::new("empty", "There is no text in that file.", "Check that it is the right one."));
    }
    Ok(b)
}

fn decode(b: &[u8]) -> String {
    match b {
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        [0xFF, 0xFE, r @ ..] => {
            String::from_utf16_lossy(&r.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
        }
        [0xFE, 0xFF, r @ ..] => {
            String::from_utf16_lossy(&r.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect::<Vec<_>>())
        }
        b => match std::str::from_utf8(b) {
            Ok(s) => s.into(),
            // Older Windows files are nearly always in code page 1252.
            Err(_) => b
                .iter()
                .map(|b| {
                    if (0x80..0xA0).contains(b) {
                        "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ"
                            .chars()
                            .nth((b - 0x80) as usize)
                            .unwrap_or(' ')
                    } else {
                        *b as char
                    }
                })
                .collect(),
        },
    }
}
