// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The small dictionaries behind the check.

/// Colours as bits, so that hazel can agree with both brown and green.
pub const BLACK: u16 = 1;
pub const BROWN: u16 = 2;
pub const BLUE: u16 = 4;
pub const GREEN: u16 = 8;
pub const GREY: u16 = 16;
pub const BLOND: u16 = 32;
pub const RED: u16 = 64;
pub const VIOLET: u16 = 128;
pub const AMBER: u16 = 256;

pub fn eye(w: &str) -> Option<u16> {
    Some(match w {
        "blue" | "azure" | "sapphire" | "cornflower" | "turquoise" => BLUE,
        "brown" | "chocolate" => BROWN,
        "chestnut" => BROWN,
        "hazel" => BROWN | GREEN | AMBER,
        "amber" | "golden" | "tawny" => AMBER | BROWN,
        "black" | "ebony" | "jet" => BLACK,
        "dark" => BLACK | BROWN,
        "green" | "emerald" => GREEN,
        "grey" | "gray" | "slate" | "steel" => GREY,
        "violet" | "purple" => VIOLET,
        _ => return None,
    })
}
pub fn hair(w: &str) -> Option<u16> {
    Some(match w {
        "blond" | "blonde" | "flaxen" | "golden" | "yellow" | "straw" => BLOND,
        "fair" | "sandy" => BLOND | BROWN,
        "red" | "ginger" | "copper" | "coppery" | "carroty" => RED,
        "auburn" | "russet" => RED | BROWN,
        "chestnut" => BROWN | RED,
        "brown" => BROWN,
        "black" | "raven" | "jet" | "ebony" => BLACK,
        "dark" => BLACK | BROWN,
        "grey" | "gray" | "silver" | "white" | "greying" | "graying" => GREY,
        _ => return None,
    })
}

/// "deep-blue", "blue-grey" and "blue": what the parts of a word say together.
pub fn colour(w: &str, of: fn(&str) -> Option<u16>) -> Option<u16> {
    // The last part has to be a colour: "black-lashed" and "red-rimmed" say nothing about the eyes themselves.
    of(w).or_else(|| {
        w.rsplit_once('-').filter(|x| of(x.1).is_some()).and_then(|_| w.split('-').filter_map(of).reduce(|a, b| a | b))
    })
}

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
pub fn number(w: &str) -> Option<i32> {
    if w.len() <= 3
        && let Ok(n) = w.parse()
    {
        return Some(n);
    }
    let small = |w: &str| ONES.iter().position(|x| *x == w).map(|n| n as i32);
    if let Some(n) = small(w) {
        return Some(n);
    }
    let (a, b) = w.split_once('-').unwrap_or((w, ""));
    let t = TENS.iter().position(|x| !x.is_empty() && *x == a)? as i32 * 10;
    if b.is_empty() { Some(t) } else { small(b).filter(|n| (1..10).contains(n)).map(|n| t + n) }
}

pub fn month(w: &str) -> Option<u32> {
    [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ]
    .iter()
    .position(|m| *m == w)
    .map(|m| m as u32 + 1)
}
pub fn weekday(w: &str) -> Option<chrono::Weekday> {
    use chrono::Weekday::{Fri, Mon, Sat, Sun, Thu, Tue, Wed};
    Some(match w {
        "monday" => Mon,
        "tuesday" => Tue,
        "wednesday" => Wed,
        "thursday" => Thu,
        "friday" => Fri,
        "saturday" => Sat,
        "sunday" => Sun,
        _ => return None,
    })
}
/// 3, 3rd, third, twenty-third: a day in a month.
pub fn day(w: &str) -> Option<u32> {
    let d = w.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    if !d.is_empty() && matches!(&w[d.len()..], "" | "st" | "nd" | "rd" | "th") {
        return d.parse().ok().filter(|n| (1..=99).contains(n));
    }
    let first = |w: &str| {
        [
            "",
            "first",
            "second",
            "third",
            "fourth",
            "fifth",
            "sixth",
            "seventh",
            "eighth",
            "ninth",
            "tenth",
            "eleventh",
            "twelfth",
            "thirteenth",
            "fourteenth",
            "fifteenth",
            "sixteenth",
            "seventeenth",
            "eighteenth",
            "nineteenth",
            "twentieth",
        ]
        .iter()
        .position(|x| !x.is_empty() && *x == w)
        .map(|n| n as u32)
    };
    first(w).or_else(|| match w.split_once('-') {
        Some(("twenty", b)) => first(b).map(|n| 20 + n),
        Some(("thirty", b)) => first(b).map(|n| 30 + n),
        _ if w == "thirtieth" => Some(30),
        _ => None,
    })
}

/// Which family tie a word names: the tie, and whose sex it gives away.
pub fn kin(w: &str) -> Option<(&'static str, Option<super::read::Sex>)> {
    use super::read::Sex::{He, She};
    Some(match w {
        "brother" => ("sibling", Some(He)),
        "sister" => ("sibling", Some(She)),
        "half-brother" => ("half sibling", Some(He)),
        "half-sister" => ("half sibling", Some(She)),
        "stepbrother" | "step-brother" => ("step sibling", Some(He)),
        "stepsister" | "step-sister" => ("step sibling", Some(She)),
        "brother-in-law" => ("sibling by marriage", Some(He)),
        "sister-in-law" => ("sibling by marriage", Some(She)),
        "father" => ("parent", Some(He)),
        "mother" => ("parent", Some(She)),
        "son" => ("child", Some(He)),
        "daughter" => ("child", Some(She)),
        "husband" => ("spouse", Some(He)),
        "wife" => ("spouse", Some(She)),
        "cousin" => ("cousin", None),
        "uncle" => ("uncle or aunt", Some(He)),
        "aunt" => ("uncle or aunt", Some(She)),
        "nephew" => ("nephew or niece", Some(He)),
        "niece" => ("nephew or niece", Some(She)),
        "grandfather" => ("grandparent", Some(He)),
        "grandmother" => ("grandparent", Some(She)),
        "grandson" => ("grandchild", Some(He)),
        "granddaughter" => ("grandchild", Some(She)),
        _ => return None,
    })
}

/// What someone carries on one side of the body, and what to call it.
pub fn mark(w: &str) -> Option<&'static str> {
    Some(match w {
        "scar" | "scars" | "scarred" => "scar",
        "tattoo" | "tattooed" => "tattoo",
        "birthmark" => "birthmark",
        "mole" => "mole",
        "limp" | "limped" | "limping" | "lame" | "stiff" | "bad" | "crippled" => "bad leg",
        "missing" | "lost" | "amputated" => "lost part",
        "glass" | "blind" => "blind eye",
        "wooden" | "artificial" | "prosthetic" => "artificial limb",
        _ => return None,
    })
}
pub const PARTS: [&str; 26] = [
    "eye", "ear", "cheek", "eyebrow", "brow", "temple", "jaw", "hand", "wrist", "arm", "forearm", "elbow", "shoulder",
    "palm", "thumb", "finger", "leg", "knee", "thigh", "ankle", "foot", "hip", "calf", "breast", "side", "heel",
];

pub const SPEAK: [&str; 26] = [
    "said",
    "asked",
    "replied",
    "answered",
    "cried",
    "whispered",
    "shouted",
    "muttered",
    "called",
    "laughed",
    "smiled",
    "nodded",
    "shrugged",
    "sighed",
    "grinned",
    "exclaimed",
    "murmured",
    "added",
    "walked",
    "ran",
    "stood",
    "sat",
    "looked",
    "turned",
    "went",
    "came",
];
/// Words that turn a statement into a wish, a guess or its opposite.
pub const UNSURE: [&str; 26] = [
    "not", "never", "no", "if", "like", "as", "than", "might", "may", "could", "would", "wished", "imagined", "almost",
    "seemed", "appeared", "looked", "dyed", "wig", "lenses", "once", "used", "neither", "nor", "without", "unless",
];

/// Pairs that split American and British books.
pub const SPELLINGS: [(&str, &str); 34] = [
    ("grey", "gray"),
    ("colour", "color"),
    ("honour", "honor"),
    ("favour", "favor"),
    ("neighbour", "neighbor"),
    ("behaviour", "behavior"),
    ("harbour", "harbor"),
    ("parlour", "parlor"),
    ("rumour", "rumor"),
    ("realise", "realize"),
    ("realised", "realized"),
    ("recognise", "recognize"),
    ("recognised", "recognized"),
    ("apologise", "apologize"),
    ("apologised", "apologized"),
    ("organise", "organize"),
    ("organised", "organized"),
    ("centre", "center"),
    ("theatre", "theater"),
    ("defence", "defense"),
    ("travelled", "traveled"),
    ("travelling", "traveling"),
    ("jewellery", "jewelry"),
    ("pyjamas", "pajamas"),
    ("plough", "plow"),
    ("mould", "mold"),
    ("towards", "toward"),
    ("afterwards", "afterward"),
    ("backwards", "backward"),
    ("whisky", "whiskey"),
    ("learnt", "learned"),
    ("leant", "leaned"),
    ("dreamt", "dreamed"),
    ("okay", "ok"),
];
