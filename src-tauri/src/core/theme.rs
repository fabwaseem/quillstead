// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Designed interiors. One description drives both the print setting and the e-book style sheet.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Number {
    None,
    Digit,
    Word,
    Roman,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Opening {
    Plain,
    Caps,
    Drop,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Folio {
    Foot,
    FootOuter,
    HeadOuter,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Case {
    Plain,
    Upper,
    Small,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    pub body: &'static str,
    pub display: &'static str,
    /// Points at a 5.5 x 8.5 inch page.
    pub size: f64,
    pub leading: f64,
    pub left: bool,
    pub number: Number,
    pub number_size: f64,
    pub number_case: Case,
    pub title_size: f64,
    pub title_italic: bool,
    pub title_bold: bool,
    pub title_case: Case,
    /// A line between the number and the title, in points; 0 for none.
    pub rule: f64,
    /// White space above a chapter opening, as a share of the page height.
    pub sink: f64,
    pub opening: Opening,
    pub ornament: &'static str,
    pub folio: Folio,
    pub head_italic: bool,
    pub ragged: bool,
}

const BASE: Theme = Theme {
    id: "plain",
    name: "Plain",
    note: "Quiet and correct. Suits any novel.",
    body: "Crimson Pro",
    display: "Crimson Pro",
    size: 11.5,
    leading: 1.32,
    left: false,
    number: Number::Digit,
    number_size: 1.4,
    number_case: Case::Plain,
    title_size: 1.5,
    title_italic: false,
    title_bold: false,
    title_case: Case::Plain,
    rule: 0.0,
    sink: 0.14,
    opening: Opening::Plain,
    ornament: "asterisks",
    folio: Folio::Foot,
    head_italic: false,
    ragged: false,
};

pub const THEMES: [Theme; 8] = [
    BASE,
    Theme {
        id: "hearth",
        name: "Hearth",
        note: "Warm and literary, with an ivy leaf between scenes.",
        body: "Alegreya",
        display: "Alegreya",
        size: 11.0,
        leading: 1.34,
        number: Number::Word,
        number_size: 1.0,
        number_case: Case::Small,
        title_size: 1.9,
        sink: 0.16,
        opening: Opening::Drop,
        ornament: "leaf",
        ..BASE
    },
    Theme {
        id: "lamplight",
        name: "Lamplight",
        note: "A classic Garamond page for historical fiction.",
        body: "EB Garamond",
        display: "EB Garamond",
        size: 12.0,
        leading: 1.26,
        number: Number::Roman,
        number_size: 1.3,
        title_size: 1.55,
        title_italic: true,
        sink: 0.17,
        opening: Opening::Drop,
        ornament: "candle",
        head_italic: true,
        ..BASE
    },
    Theme {
        id: "moorland",
        name: "Moorland",
        note: "Open and modern. A light numeral and a fine line, set left.",
        left: true,
        number_size: 4.2,
        title_size: 1.35,
        rule: 0.5,
        sink: 0.1,
        opening: Opening::Caps,
        ornament: "rule",
        folio: Folio::FootOuter,
        ..BASE
    },
    Theme {
        id: "inquest",
        name: "Inquest",
        note: "Firm and dark, for crime and thrillers.",
        body: "Libre Baskerville",
        display: "Libre Baskerville",
        size: 9.6,
        leading: 1.5,
        left: true,
        number_size: 2.6,
        title_size: 1.15,
        title_bold: true,
        title_case: Case::Upper,
        rule: 2.2,
        sink: 0.08,
        opening: Opening::Caps,
        ornament: "bars",
        folio: Folio::HeadOuter,
        ..BASE
    },
    Theme {
        id: "orchard",
        name: "Orchard",
        note: "Tall italic titles and blossom, for romance.",
        body: "EB Garamond",
        display: "Cormorant Garamond",
        size: 12.0,
        leading: 1.28,
        number: Number::Word,
        number_size: 1.15,
        number_case: Case::Plain,
        title_size: 2.7,
        title_italic: true,
        sink: 0.15,
        opening: Opening::Drop,
        ornament: "blossom",
        head_italic: true,
        ..BASE
    },
    Theme {
        id: "observatory",
        name: "Observatory",
        note: "Clear sans titles over a book face, for speculative fiction.",
        display: "Alegreya Sans",
        number: Number::Digit,
        number_size: 1.0,
        title_size: 1.35,
        title_case: Case::Upper,
        rule: 0.7,
        sink: 0.12,
        opening: Opening::Caps,
        ornament: "star",
        folio: Folio::HeadOuter,
        ..BASE
    },
    Theme {
        id: "schoolroom",
        name: "Schoolroom",
        note: "Large open type, uneven right edge, for younger readers.",
        body: "Alegreya",
        display: "Alegreya",
        size: 14.0,
        leading: 1.45,
        number: Number::Word,
        number_size: 1.1,
        title_size: 1.9,
        title_bold: true,
        sink: 0.1,
        ornament: "wave",
        ragged: true,
        ..BASE
    },
];

/// Name, width and height in inches, and how thick a page is on usual cream paper.
pub const TRIMS: [(&str, f64, f64, &str); 9] = [
    ("4.25x6.87", 4.25, 6.87, "4.25 × 6.87 in, mass market"),
    ("5x8", 5.0, 8.0, "5 × 8 in"),
    ("5.06x7.81", 5.06, 7.81, "5.06 × 7.81 in, UK B-format"),
    ("5.25x8", 5.25, 8.0, "5.25 × 8 in"),
    ("5.5x8.5", 5.5, 8.5, "5.5 × 8.5 in, US trade"),
    ("6x9", 6.0, 9.0, "6 × 9 in, large trade"),
    ("a5", 5.827, 8.268, "A5, 148 × 210 mm"),
    ("6.14x9.21", 6.14, 9.21, "6.14 × 9.21 in, UK Royal"),
    ("6.69x9.61", 6.69, 9.61, "6.69 × 9.61 in, large print"),
];

/// The writer's choices on top of a theme. Empty means "as the theme has it".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Design {
    pub theme: String,
    pub trim: String,
    pub size: Option<f64>,
    pub leading: Option<f64>,
    pub inside: Option<f64>,
    pub outside: Option<f64>,
    pub top: Option<f64>,
    pub bottom: Option<f64>,
    /// plain, caps or drop
    pub opening: Option<String>,
    pub ornament: Option<String>,
    /// none, digit, word or roman
    pub number: Option<String>,
    pub right_page: Option<bool>,
    pub running_heads: Option<bool>,
    pub justify: Option<bool>,
    pub hyphenate: Option<bool>,
    /// Leave the fonts out of the e-book and let the reader choose.
    pub no_fonts: bool,
}

impl Design {
    pub fn theme(&self) -> Theme {
        let mut t = THEMES.iter().find(|t| t.id == self.theme).unwrap_or(&THEMES[0]).clone();
        match self.opening.as_deref() {
            Some("plain") => t.opening = Opening::Plain,
            Some("caps") => t.opening = Opening::Caps,
            Some("drop") => t.opening = Opening::Drop,
            _ => {}
        }
        match self.number.as_deref() {
            Some("none") => t.number = Number::None,
            Some("digit") => t.number = Number::Digit,
            Some("word") => t.number = Number::Word,
            Some("roman") => t.number = Number::Roman,
            _ => {}
        }
        if let Some(o) = self.ornament.as_deref().and_then(|o| ORNAMENTS.iter().find(|x| x.0 == o)) {
            t.ornament = o.0;
        }
        if let Some(j) = self.justify {
            t.ragged = !j;
        }
        t
    }
    pub fn trim(&self) -> (f64, f64) {
        TRIMS.iter().find(|t| t.0 == self.trim).map_or((5.5, 8.5), |t| (t.1, t.2))
    }
}

/// Drawn for Quillstead. Width, height, then SVG shapes in the current colour.
pub const ORNAMENTS: [(&str, f64, f64, &str); 9] = [
    ("asterisks", 0.0, 0.0, ""),
    ("space", 0.0, 0.0, ""),
    (
        "leaf",
        34.0,
        14.0,
        r#"<path d="M1 7.4C6 5.2 9.6 5.6 13 7.2c1.8.8 3 .9 4.4.3" fill="none" stroke="currentColor" stroke-width=".8" stroke-linecap="round"/><path d="M17 7.6C17.4 3 21.6.6 26.4 2.2c.6 1.9 2.6 2.8 6.4 4.8-3.8 2-5.8 2.9-6.4 4.8C21.6 13.4 17.4 12 17 7.6z" fill="currentColor"/><path d="M9.6 6c-.6-2 .2-3.6 1.8-4.4.9 1.6.6 3.4-1 4.6z" fill="currentColor"/>"#,
    ),
    (
        "candle",
        12.0,
        22.0,
        r#"<path d="M6 .6c2.2 2.5 3 4 3 5.4A3 3 0 0 1 3 6C3 4.6 3.8 3.100 6 .6z" fill="currentColor"/><path d="M6 8.800v2" stroke="currentColor" stroke-width=".7"/><path d="M4 11h4v8H4z" fill="currentColor"/><path d="M1 19.600h10v1.200H1z" fill="currentColor"/>"#,
    ),
    ("rule", 40.0, 4.0, r#"<path d="M0 2h40" stroke="currentColor" stroke-width=".6"/>"#),
    ("bars", 26.0, 6.0, r#"<path d="M0 1h26v1.700H0zM8 4.300h10V6H8z" fill="currentColor"/>"#),
    (
        "blossom",
        40.0,
        14.0,
        r#"<path d="M0 7h12M28 7h12" stroke="currentColor" stroke-width=".6"/><g fill="currentColor"><circle cx="20" cy="3.600" r="2.500"/><circle cx="23.300" cy="6" r="2.500"/><circle cx="22" cy="9.900" r="2.500"/><circle cx="18" cy="9.900" r="2.500"/><circle cx="16.700" cy="6" r="2.500"/></g>"#,
    ),
    ("star", 12.0, 12.0, r#"<path d="M6 0l1 4.800L12 6l-5 1.200L6 12 5 7.200 0 6l5-1.200z" fill="currentColor"/>"#),
    (
        "wave",
        44.0,
        8.0,
        r#"<path d="M1 5c3.500-4 7-4 10.500 0s7 4 10.500 0 7-4 10.500 0 7 4 10.500 0" fill="none" stroke="currentColor" stroke-width="1.100" stroke-linecap="round"/>"#,
    ),
];

pub fn ornament(id: &str) -> &'static (&'static str, f64, f64, &'static str) {
    ORNAMENTS.iter().find(|o| o.0 == id).unwrap_or(&ORNAMENTS[0])
}

/// These faces carry their own small capitals; the others get scaled ones.
pub fn has_small_caps(font: &str) -> bool {
    SMALL_CAPS.contains(&font)
}
const SMALL_CAPS: [&str; 4] = ["Alegreya", "Alegreya Sans", "EB Garamond", "Cormorant Garamond"];

/// File names in `resources/fonts`, with weight and slant, for the e-book.
pub fn font_files(family: &str) -> Vec<(&'static str, u16, bool)> {
    match family {
        "Alegreya" => vec![
            ("Alegreya_400Regular.ttf", 400, false),
            ("Alegreya_400Regular_Italic.ttf", 400, true),
            ("Alegreya_700Bold.ttf", 700, false),
        ],
        "Alegreya Sans" => vec![("AlegreyaSans_400Regular.ttf", 400, false), ("AlegreyaSans_700Bold.ttf", 700, false)],
        "EB Garamond" => vec![
            ("EBGaramond_400Regular.ttf", 400, false),
            ("EBGaramond_400Regular_Italic.ttf", 400, true),
            ("EBGaramond_700Bold.ttf", 700, false),
        ],
        "Libre Baskerville" => vec![
            ("LibreBaskerville_400Regular.ttf", 400, false),
            ("LibreBaskerville_400Regular_Italic.ttf", 400, true),
            ("LibreBaskerville_700Bold.ttf", 700, false),
        ],
        "Cormorant Garamond" => {
            vec![("CormorantGaramond_500Medium.ttf", 500, false), ("CormorantGaramond_500Medium_Italic.ttf", 500, true)]
        }
        _ => vec![
            ("CrimsonPro_400Regular.ttf", 400, false),
            ("CrimsonPro_400Regular_Italic.ttf", 400, true),
            ("CrimsonPro_700Bold.ttf", 700, false),
        ],
    }
}
