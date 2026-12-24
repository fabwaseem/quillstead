// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Voices installed in Windows. Speech is made on this computer, one passage at a time.
use super::{Beat, Reader, Voice};
use crate::error::{AppError, Res};
use windows::Media::Core::SpeechCue;
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::DataReader;
use windows::core::{HSTRING, Interface};

pub struct WindowsReader;

fn fail(e: windows::core::Error) -> AppError {
    tracing::warn!(%e, "speech");
    AppError::new(
        "voice",
        "Windows could not read this aloud.",
        "Pick another voice, or check Windows Settings, Accessibility, Narrator, voices.",
    )
}

impl Reader for WindowsReader {
    fn voices(&self) -> Res<Vec<Voice>> {
        super::windows_spell::com();
        let all = SpeechSynthesizer::AllVoices().map_err(fail)?;
        all.into_iter()
            .map(|v| {
                Ok(Voice {
                    id: v.Id().map_err(fail)?.to_string(),
                    name: v.DisplayName().map_err(fail)?.to_string().trim_start_matches("Microsoft ").to_string(),
                    language: v.Language().map_err(fail)?.to_string(),
                })
            })
            .collect()
    }

    fn speak(&self, voice: &str, rate: f64, text: &str) -> Res<(Vec<u8>, Vec<Beat>)> {
        super::windows_spell::com();
        let s = SpeechSynthesizer::new().map_err(fail)?;
        if let Some(v) =
            SpeechSynthesizer::AllVoices().map_err(fail)?.into_iter().find(|v| v.Id().is_ok_and(|i| i == voice))
        {
            s.SetVoice(&v).map_err(fail)?;
        }
        let o = s.Options().map_err(fail)?;
        o.SetSpeakingRate(rate.clamp(0.5, 3.0)).map_err(fail)?;
        o.SetIncludeWordBoundaryMetadata(true).map_err(fail)?;
        let stream = s.SynthesizeTextToStreamAsync(&HSTRING::from(text)).and_then(|a| a.join()).map_err(fail)?;
        let mut beats = vec![];
        for track in stream.TimedMetadataTracks().map_err(fail)? {
            for cue in track.Cues().map_err(fail)? {
                let Ok(c) = cue.cast::<SpeechCue>() else { continue };
                let ms = (cue.StartTime().map_err(fail)?.Duration / 10_000).max(0) as u32;
                let (Ok(a), Ok(b)) =
                    (c.StartPositionInInput().and_then(|r| r.Value()), c.EndPositionInInput().and_then(|r| r.Value()))
                else {
                    continue;
                };
                if a >= 0 && b >= a {
                    beats.push(Beat { ms, at: a as u32, len: (b - a + 1) as u32 });
                }
            }
        }
        beats.sort_by_key(|b| (b.ms, b.at));
        let size = stream.Size().map_err(fail)? as u32;
        let r = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).map_err(fail)?).map_err(fail)?;
        r.LoadAsync(size).and_then(|a| a.join()).map_err(fail)?;
        let mut wav = vec![0u8; size as usize];
        r.ReadBytes(&mut wav).map_err(fail)?;
        Ok((wav, beats))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speaks_with_word_times() {
        let r = WindowsReader;
        let Some(v) = r.voices().unwrap().into_iter().find(|v| v.language.starts_with("en")) else { return };
        let (wav, beats) = r.speak(&v.id, 1.2, "The garden was quiet.").unwrap();
        assert!(wav.starts_with(b"RIFF") && wav.len() > 20_000);
        assert_eq!(beats.len(), 4);
        assert_eq!((beats[1].at, beats[1].len), (4, 6));
    }
}
