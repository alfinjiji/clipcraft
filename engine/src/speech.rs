//! Turns speech into timed lines, on this device, with a Whisper model that is built into
//! the library. `models/fetch.sh` downloads the model before building; without it the rest
//! of the engine works and `available` says no.

use crate::media::{RATE, SAMPLE};
use crate::model::*;
use crate::sound::Bank;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[cfg(speech)]
static MODEL: &[u8] = include_bytes!("../models/speech.bin");
#[cfg(not(speech))]
static MODEL: &[u8] = &[];

/// Languages this size of model writes down well enough to be useful.
pub const LANGUAGES: &[&str] = &["zh", "nl", "en", "fr", "de", "id", "it", "ja", "ko", "pl", "pt", "ru", "es", "tr"];
/// What the model hears best.
const HEARD: u32 = 16_000;
/// Two short lines of a caption.
const LINE: i32 = 42;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Line {
    pub start: Time,
    pub end: Time,
    pub text: String,
}

pub fn available() -> bool {
    // The model code is built for processors of the last ten years or so.
    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    let fast = is_x86_feature_detected!("bmi2") && is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c");
    #[cfg(not(all(target_arch = "x86_64", target_os = "linux")))]
    let fast = true;
    fast && !MODEL.is_empty()
}

/// The sound of a project from `from` on, as the model wants it: one channel, 16 kHz.
pub fn hear(p: &Project, bank: &Bank, from: Time, stop: &AtomicBool) -> Vec<f32> {
    const STEP: usize = (RATE / HEARD) as usize;
    const TAPS: usize = 48;
    // Keeps out what 16 kHz cannot hold.
    let taps: Vec<f32> = (0..TAPS)
        .map(|i| {
            let x = i as f32 - (TAPS as f32 - 1.0) / 2.0;
            let window = 0.5 - 0.5 * ((i as f32 + 0.5) / TAPS as f32 * std::f32::consts::TAU).cos();
            let w = std::f32::consts::TAU * 7_000.0 / RATE as f32;
            (w * x).sin() / (std::f32::consts::PI * x) * window
        })
        .collect();
    let total = p.duration() / SAMPLE;
    let mut out = Vec::with_capacity(total as usize / STEP + 1);
    let mut tail = vec![0f32; TAPS];
    let mut block = vec![0f32; RATE as usize * 2];
    let mut at = from / SAMPLE;
    while at < total && !stop.load(SeqCst) {
        crate::audio::mix(p, bank, at, &mut block);
        tail.extend(block.chunks_exact(2).map(|s| (s[0] + s[1]) / 2.0));
        for i in (0..RATE as usize).step_by(STEP) {
            out.push(tail[i..i + TAPS].iter().zip(&taps).map(|(a, b)| a * b).sum());
        }
        tail.drain(..RATE as usize);
        at += RATE as i64;
    }
    out.truncate((total - from / SAMPLE).max(0) as usize / STEP);
    out
}

/// The model lets lines begin and end in silence. Moves them to where something is heard.
fn tighten(lines: &mut [Line], sound: &[f32]) {
    const PART: usize = HEARD as usize / 50;
    const PART_TIME: Time = FLICKS / 50;
    const ROOM: Time = FLICKS / 10;
    let loud: Vec<f32> = sound.chunks(PART).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let mut sorted = loud.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted.get(sorted.len() * 95 / 100).map_or(0.0, |v| v * 0.05);
    for l in lines {
        let parts = (l.start / PART_TIME) as usize..((l.end / PART_TIME) as usize).min(loud.len());
        let heard = |i: &usize| loud[*i] > floor;
        let (Some(first), Some(last)) = (parts.clone().find(heard), parts.rev().find(heard)) else { continue };
        let (start, end) = (first as Time * PART_TIME - ROOM, (last + 1) as Time * PART_TIME + ROOM);
        if end - start > FLICKS / 4 {
            (l.start, l.end) = (l.start.max(start), l.end.min(end));
        }
    }
}

/// `language` is a two-letter code, or nothing to find out. `progress` hears 0..1.
pub fn listen(sound: &[f32], language: Option<&str>, stop: Arc<AtomicBool>, progress: impl Fn(f32) + 'static) -> Result<Vec<Line>, String> {
    let e = |e: whisper_rs::WhisperError| format!("the speech could not be read: {e}");
    if !available() {
        return Err("automatic captions are not part of this build".into());
    }
    if language.is_some_and(|l| !LANGUAGES.contains(&l)) {
        return Err("captions cannot be written in that language yet".into());
    }
    if sound.iter().all(|v| v.abs() < 1e-3) {
        return Ok(vec![]);
    }
    whisper_rs::install_logging_hooks(); // Nothing listens, so it stays quiet.
    let context = WhisperContext::new_from_buffer_with_params(MODEL, WhisperContextParameters::default()).map_err(e)?;
    let mut state = context.create_state().map_err(e)?;
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some(language.unwrap_or("auto")));
    // More threads gain little and would starve the interface.
    p.set_n_threads(std::thread::available_parallelism().map_or(2, |n| n.get() as i32 - 1).clamp(1, 4));
    p.set_token_timestamps(true);
    p.set_max_len(LINE);
    p.set_split_on_word(true);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    p.set_progress_callback_safe(move |n: i32| progress(n as f32 / 100.0));
    // Not `set_abort_callback_safe`: in whisper-rs 0.16 it hands the closure the wrong pointer.
    unsafe extern "C" fn halted(stop: *mut std::ffi::c_void) -> bool {
        // SAFETY: set below to the flag, which outlives the call to `full`.
        unsafe { (*stop.cast::<AtomicBool>()).load(SeqCst) }
    }
    // SAFETY: the callback gets the pointer it expects, and `stop` is held until the end.
    unsafe {
        p.set_abort_callback(Some(halted));
        p.set_abort_callback_user_data(Arc::as_ptr(&stop).cast_mut().cast());
    }
    // The model expects at least a second.
    let mut padded = sound.to_vec();
    padded.resize(sound.len().max(HEARD as usize * 11 / 10), 0.0);
    let done = state.full(p, &padded);
    if stop.load(SeqCst) {
        return Err(crate::export::CANCELLED.into());
    }
    done.map_err(e)?;
    if !whisper_rs::get_lang_str(state.full_lang_id_from_state()).is_some_and(|l| LANGUAGES.contains(&l)) {
        return Err("the speech seems to be in a language that cannot be written down well yet; if not, choose the language and try again".into());
    }
    let end = sound.len() as Time * (FLICKS / HEARD as Time);
    let mut out: Vec<Line> = vec![];
    for s in state.as_iter() {
        let text = s.to_str_lossy().map_err(e)?.trim().to_string();
        let (from, to) = ((s.start_timestamp() * FLICKS / 100).clamp(0, end), (s.end_timestamp() * FLICKS / 100).clamp(0, end));
        // Descriptions such as "[music]" are not speech.
        let aside = text.starts_with(['[', '(', '♪', '*']);
        if aside || !text.chars().any(char::is_alphanumeric) || to <= from {
            continue;
        }
        // Over silence the model can get stuck on one line.
        if out.last().is_some_and(|l| l.text == text) {
            out.last_mut().unwrap().end = to;
            continue;
        }
        out.push(Line { start: from, end: to, text });
    }
    tighten(&mut out, sound);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_leave_silence_alone() {
        let sound: Vec<f32> = (0..HEARD * 6).map(|i| if (2 * HEARD..4 * HEARD).contains(&i) { 0.5 * (i as f32 * 0.3).sin() } else { 0.001 }).collect();
        let mut l = [Line { start: 0, end: 6 * FLICKS, text: "x".into() }, Line { start: 5 * FLICKS, end: 6 * FLICKS, text: "y".into() }];
        tighten(&mut l, &sound);
        assert_eq!((l[0].start, l[0].end), (FLICKS * 19 / 10, FLICKS * 41 / 10));
        assert_eq!((l[1].start, l[1].end), (5 * FLICKS, 6 * FLICKS));
        tighten(&mut l, &[]);
    }
}
