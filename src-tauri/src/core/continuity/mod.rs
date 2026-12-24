// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The continuity check. Reads the whole book the way a copy editor does, notes every hard fact
//! about people and time, and shows where two places in the text cannot both be true.
//! It quotes; it never rewrites. A finding needs evidence on both sides, and when it is not clear
//! whom a sentence is about, the sentence is left out: a false alarm costs more trust than a miss.
pub mod find;
pub mod names;
pub mod read;
pub mod words;

pub use find::{Finding, Known, Place, check};
pub use names::{Newcomer, discover};
pub use read::{Scene, Who};

#[cfg(test)]
mod tests;
