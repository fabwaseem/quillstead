// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The spell checker built into Windows. Everything stays on this computer.
use super::{Slip, Speller};
use crate::error::{AppError, Res};
use windows::Win32::Foundation::{S_FALSE, S_OK};
use windows::Win32::Globalization::{
    CORRECTIVE_ACTION_DELETE, ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage, CoTaskMemFree, IEnumString,
};
use windows::core::{HSTRING, PWSTR};

pub struct WindowsSpeller;

/// Join the COM apartment that lives as long as the program. Leaving and rejoining it per call
/// would pull it from under the Windows voices on another thread.
pub(super) fn com() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: takes no pointers in; the cookie is kept for good on purpose.
        if let Err(e) = unsafe { CoIncrementMTAUsage() } {
            tracing::warn!(%e, "COM");
        }
    });
}

fn fail(e: windows::core::Error) -> AppError {
    tracing::warn!(%e, "spell checker");
    AppError::new(
        "spelling",
        "The Windows spelling service did not answer.",
        "Try again, or turn spelling off in the Checks panel.",
    )
}

fn strings(e: IEnumString) -> Vec<String> {
    let mut out = vec![];
    loop {
        let mut p = [PWSTR::null()];
        // SAFETY: the callee allocates each string; it is copied and then freed.
        unsafe {
            if e.Next(&mut p, None) != S_OK || p[0].is_null() {
                return out;
            }
            out.push(p[0].to_string().unwrap_or_default());
            CoTaskMemFree(Some(p[0].0 as _));
        }
    }
}

fn factory() -> Res<ISpellCheckerFactory> {
    // SAFETY: COM is ready, see `com`.
    unsafe { CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) }.map_err(fail)
}

fn checker(lang: &str) -> Res<ISpellChecker> {
    let f = factory()?;
    let l = HSTRING::from(lang);
    // SAFETY: valid interface and string.
    unsafe {
        if !f.IsSupported(&l).map_err(fail)?.as_bool() {
            return Err(AppError::new(
                "no_dictionary",
                format!("Windows has no dictionary for {lang} on this computer."),
                "Add the language in Windows Settings, Time & language, Language, or pick another one.",
            ));
        }
        f.CreateSpellChecker(&l).map_err(fail)
    }
}

impl Speller for WindowsSpeller {
    fn languages(&self) -> Res<Vec<String>> {
        com();
        // SAFETY: valid interface.
        let e = unsafe { factory()?.SupportedLanguages() }.map_err(fail)?;
        Ok(strings(e))
    }

    fn check(&self, lang: &str, texts: &[String]) -> Res<Vec<Vec<Slip>>> {
        com();
        let c = checker(lang)?;
        let mut out = Vec::with_capacity(texts.len());
        for t in texts {
            // The dictionary knows straight apostrophes better. Same length, so positions hold.
            let plain = t.replace(['’', '‘'], "'");
            let mut slips = vec![];
            // SAFETY: valid interfaces; the enumerator hands out one owned error at a time.
            unsafe {
                let errors = c.Check(&HSTRING::from(plain)).map_err(fail)?;
                loop {
                    let mut e = None;
                    let hr = errors.Next(&mut e);
                    if hr == S_FALSE || hr.is_err() {
                        break;
                    }
                    let Some(e) = e else { break };
                    // Doubled words are Quillstead's own check.
                    if e.CorrectiveAction().map_err(fail)? != CORRECTIVE_ACTION_DELETE {
                        slips.push(Slip { at: e.StartIndex().map_err(fail)?, len: e.Length().map_err(fail)? });
                    }
                }
            }
            out.push(slips);
        }
        Ok(out)
    }

    fn suggest(&self, lang: &str, word: &str) -> Res<Vec<String>> {
        com();
        // SAFETY: valid interface and string.
        let e = unsafe { checker(lang)?.Suggest(&HSTRING::from(word.replace('’', "'"))) }.map_err(fail)?;
        Ok(strings(e).into_iter().filter(|s| s != word).take(7).map(|s| s.replace('\'', "’")).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_slips_where_windows_has_english() {
        let s = WindowsSpeller;
        if !s.languages().unwrap().iter().any(|l| l == "en-US") {
            return;
        }
        let r = s.check("en-US", &["“The qwick fox doesn’t the the”".into(), "All good here.".into()]).unwrap();
        assert_eq!(r, vec![vec![Slip { at: 5, len: 5 }], vec![]]);
        assert!(s.suggest("en-US", "qwick").unwrap().contains(&"quick".to_string()));
        assert_eq!(s.check("xx-YY", &[]).unwrap_err().code, "no_dictionary");
    }
}
