//! Turns speech into timed lines, on this device, with a Whisper model that is built into
//! the library. `models/fetch.sh` downloads the model before building; without it the rest
//! of the engine works and `available` says no. Languages that this model writes badly have
//! a file of their own, made by `models/language.py`, which the user adds once.

use crate::media::{RATE, SAMPLE};
use crate::model::*;
use crate::sound::Bank;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[cfg(speech)]
static MODEL: &[u8] = include_bytes!("../models/speech.bin");
#[cfg(not(speech))]
static MODEL: &[u8] = &[];

/// Languages this size of model writes down well enough to be useful.
pub const LANGUAGES: &[&str] = &["zh", "nl", "en", "fr", "de", "id", "it", "ja", "ko", "pl", "pt", "ru", "es", "tr"];
/// A file that is added once. Only these exact files are ever opened, so nothing else reaches
/// the code that reads models.
pub struct Extra {
    pub name: &'static str,
    /// What it is called where it is downloaded.
    pub file: &'static str,
    /// Languages it writes down.
    pub languages: &'static [&'static str],
    pub size: u64,
    sha: &'static str,
}
/// A larger model for all languages. It writes the built-in ones better, too.
const MORE: &str = "more";
/// Not for speech: translates captions.
pub const TRANSLATION: &str = "translation";
const fn taught(name: &'static str, file: &'static str, languages: &'static [&'static str], sha: &'static str) -> Extra {
    Extra { name, file, languages, size: 190_085_487, sha }
}
pub const EXTRA: &[Extra] = &[
    taught("hi", "clipcraft-captions-hi.bin", &["hi"], "43f3613045bfc767452b530ca2ea7270872f3a437edfcfba188f5dfe1eaa5bb7"),
    taught("ml", "clipcraft-captions-ml.bin", &["ml"], "bee266548a1b997cf1deb01bbe22e915e2a3a00af855947877a2b518a2f3dad4"),
    taught("ta", "clipcraft-captions-ta.bin", &["ta"], "d85a61481d78d9afad8ea1be40f0f2f2b293a4d810772df75e27d2545f111fbc"),
    taught("te", "clipcraft-captions-te.bin", &["te"], "8d8b19118024cb0f0d793b5dc1d56ea73aaabd8081d88b0456da5b9f49156454"),
    taught("kn", "clipcraft-captions-kn.bin", &["kn"], "5079be2c5bf516cddecc6fa614f42a90375106cba268724e90fbfbb0cedff8a3"),
    taught("gu", "clipcraft-captions-gu.bin", &["gu"], "040bb64c5a7d4fce202add10751176672042ab0d1e2326ae7f09b6ff7fb775ce"),
    taught(
        MORE,
        "clipcraft-captions-more.bin",
        &["ar", "bg", "ca", "cs", "da", "el", "fi", "hr", "hu", "no", "ro", "sk", "sv", "uk", "vi"],
        "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
    ),
    Extra {
        name: TRANSLATION,
        file: "clipcraft-translation.bin",
        languages: &[],
        size: 336_188_128,
        sha: "a9480eae205f1dba308944c235cdecbd167a0bf0ff98991b37fcff672fc44e96",
    },
];

/// Where a file is, if it was added.
pub fn extra(dir: &Path, name: &str) -> Option<PathBuf> {
    let e = EXTRA.iter().find(|e| e.name == name)?;
    let path = dir.join(format!("{name}.bin"));
    std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == e.size).then_some(path)
}

/// Languages that can be written down now, and those that need their file first.
pub fn languages(dir: &Path) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut both = (vec![], vec![]);
    if available() {
        both.0.extend(LANGUAGES);
        for e in EXTRA {
            if extra(dir, e.name).is_some() { &mut both.0 } else { &mut both.1 }.extend(e.languages);
        }
    }
    both
}

/// Keeps a language's file. Answers with its name.
pub fn add(dir: &Path, from: &Path) -> Result<&'static str, String> {
    use std::io::{Read, Write};
    const WRONG: &str = "that is not one of ClipCraft's language files, or it is damaged";
    let e = |e: std::io::Error| format!("cannot add the language: {e}");
    let mut file = std::fs::File::open(from).map_err(e)?;
    let size = file.metadata().map_err(e)?.len();
    if !EXTRA.iter().any(|x| x.size == size) {
        return Err(WRONG.into());
    }
    std::fs::create_dir_all(dir).map_err(e)?;
    let tmp = dir.join("adding.tmp");
    let mut copy = || -> Result<&'static str, String> {
        // What is checked is what is kept, even if the original changes meanwhile.
        let mut out = std::fs::File::create(&tmp).map_err(e)?;
        let mut sum = Sha256::new();
        let mut part = vec![0u8; 1 << 20];
        let mut left = size;
        while left > 0 {
            let n = file.read(&mut part).map_err(e)?.min(left as usize);
            if n == 0 {
                break;
            }
            sum.update(&part[..n]);
            out.write_all(&part[..n]).map_err(e)?;
            left -= n as u64;
        }
        out.sync_all().map_err(e)?;
        let sum: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let known = EXTRA.iter().find(|x| x.sha == sum).ok_or(WRONG)?;
        std::fs::rename(&tmp, dir.join(format!("{}.bin", known.name))).map_err(e)?;
        Ok(known.name)
    };
    let r = copy();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

pub fn remove(dir: &Path, name: &str) -> Result<(), String> {
    let path = extra(dir, name).ok_or("that file was not added")?;
    std::fs::remove_file(path).map_err(|e| format!("cannot remove the file: {e}"))
}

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
    #[cfg(target_arch = "x86_64")]
    let fast = is_x86_feature_detected!("bmi2") && is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c");
    #[cfg(not(target_arch = "x86_64"))]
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

const PART: usize = HEARD as usize / 50;
const PART_TIME: Time = FLICKS / 50;

/// How loud every fiftieth of a second is, and what counts as silence.
fn loudness(sound: &[f32]) -> (Vec<f32>, f32) {
    let loud: Vec<f32> = sound.chunks(PART).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let mut sorted = loud.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted.get(sorted.len() * 95 / 100).map_or(0.0, |v| v * 0.05);
    (loud, floor)
}

/// Shortens long pauses. Over them the model puts the next words far too early. Answers with
/// the shorter sound and, for each piece of it, where it begins there and where it came from.
fn condense(sound: &[f32]) -> (Vec<f32>, Vec<(usize, usize)>) {
    const LONG: usize = 30; // parts, 0.6 s
    const KEPT: usize = 8; // at each side of a pause
    let (loud, floor) = loudness(sound);
    let (mut out, mut map) = (Vec::with_capacity(sound.len()), vec![(0, 0)]);
    let (mut from, mut i) = (0, 0);
    while i < loud.len() {
        let quiet = loud[i..].iter().take_while(|v| **v <= floor).count();
        if quiet >= LONG {
            out.extend_from_slice(&sound[from..(i + KEPT) * PART]);
            from = (i + quiet - KEPT) * PART;
            map.push((out.len(), from));
        }
        i += quiet.max(1);
    }
    out.extend_from_slice(&sound[from..]);
    (out, map)
}

/// Where a time in the shortened sound is in the whole one. An `end` belongs to the piece before it.
fn whole(map: &[(usize, usize)], t: Time, end: bool) -> Time {
    let unit = FLICKS / HEARD as Time;
    let at = (t / unit).max(0) as usize;
    let piece = map.iter().rev().find(|(short, _)| *short < at || !end && *short == at).unwrap_or(&map[0]);
    (piece.1 + (at - piece.0)) as Time * unit
}

/// The model lets lines begin and end in silence. Moves them to where something is heard,
/// past what is only the end of the line before or the start of the one after.
fn tighten(lines: &mut [Line], sound: &[f32]) {
    const ROOM: Time = FLICKS / 10;
    const GAP: usize = 20; // parts of silence that separate two lines
    const TAIL: usize = 25; // the most that is taken for a neighbour's
    let (loud, floor) = loudness(sound);
    for l in lines {
        let parts = (l.start / PART_TIME) as usize..((l.end / PART_TIME) as usize).min(loud.len());
        let mut runs: Vec<(usize, usize)> = vec![];
        for i in parts.clone().filter(|i| loud[*i] > floor) {
            match runs.last_mut() {
                Some(r) if i - r.1 < GAP => r.1 = i + 1,
                _ => runs.push((i, i + 1)),
            }
        }
        let before = parts.start > 0 && loud.get(parts.start - 1).is_some_and(|v| *v > floor);
        if runs.len() > 1 && before && runs[0].0 == parts.start && runs[0].1 - runs[0].0 <= TAIL {
            runs.remove(0);
        }
        let after = loud.get(parts.end).is_some_and(|v| *v > floor);
        if runs.len() > 1 && after && runs.last().is_some_and(|r| r.1 == parts.end && r.1 - r.0 <= TAIL) {
            runs.pop();
        }
        let (Some(first), Some(last)) = (runs.first(), runs.last()) else { continue };
        let (start, end) = (first.0 as Time * PART_TIME - ROOM, last.1 as Time * PART_TIME + ROOM);
        let (start, end) = (l.start.max(start), l.end.min(end));
        if end - start >= FLICKS / 10 {
            (l.start, l.end) = (start, end);
        }
    }
}

/// Gives a last word that was left alone back to its sentence.
fn mend(lines: &mut Vec<Line>) {
    let mut i = 1;
    while i < lines.len() {
        let (before, after) = lines.split_at_mut(i);
        let (a, b) = (&mut before[i - 1], &mut after[0]);
        let alone = !b.text.contains(char::is_whitespace) && b.text.chars().count() < 10;
        if !alone || a.text.ends_with(['.', '!', '?', '…']) || b.start - a.end >= FLICKS / 2 {
            i += 1;
            continue;
        }
        if a.text.chars().count() + b.text.chars().count() < LINE as usize + 8 {
            a.text = format!("{} {}", a.text, b.text);
            a.end = b.end;
            lines.remove(i);
            continue;
        }
        // Too long for one line: the word takes another with it.
        if let Some((head, word)) = a.text.rsplit_once(' ') {
            let at = a.start + (a.end - a.start) * head.chars().count() as Time / a.text.chars().count() as Time;
            b.text = format!("{word} {}", b.text);
            a.text = head.into();
            (a.end, b.start) = (at, at);
        }
        i += 1;
    }
}

/// Cuts speech where it is quietest, into parts of a few seconds. The languages with a file
/// of their own need so many signs that the model runs out of room over longer stretches.
fn parts(sound: &[f32]) -> Vec<std::ops::Range<usize>> {
    const STEP: usize = HEARD as usize / 50;
    const LEAST: usize = 150; // steps, three seconds
    const MOST: usize = 400;
    let loud: Vec<f32> = sound.chunks(STEP).map(|c| c.iter().map(|v| v * v).sum::<f32>()).collect();
    // A pause is a wide quiet place, not one soft moment inside a word.
    let around = |i: usize| loud[i.saturating_sub(5)..(i + 6).min(loud.len())].iter().sum::<f32>();
    let (mut out, mut from) = (vec![], 0);
    while from < loud.len() {
        let to = if loud.len() - from <= MOST {
            loud.len()
        } else {
            (from + LEAST..from + MOST).min_by(|a, b| around(*a).total_cmp(&around(*b))).unwrap()
        };
        out.push(from * STEP..(to * STEP).min(sound.len()));
        from = to;
    }
    out
}

/// Breaks what was said in a part into lines, and shares its time out among them.
fn lines(text: &str, from: Time, to: Time) -> Vec<Line> {
    let mut rows: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match rows.last_mut() {
            Some(r) if r.chars().count() + word.chars().count() < LINE as usize => *r = format!("{r} {word}"),
            _ => rows.push(word.into()),
        }
    }
    let all: usize = rows.iter().map(|r| r.chars().count()).sum();
    let mut done = 0;
    let mut out: Vec<Line> = rows
        .into_iter()
        .map(|text| {
            let at = |n: usize| from + (to - from) * n as Time / all.max(1) as Time;
            let start = at(done);
            done += text.chars().count();
            Line { start, end: at(done), text }
        })
        .collect();
    out.retain(|l| l.end > l.start);
    out
}

/// `language` is a two-letter code, or nothing to find out. `progress` hears 0..1.
/// `dir` is where added languages are.
/// With `words`, every word is a line of its own, where the language allows.
pub fn listen(sound: &[f32], language: Option<&str>, words: bool, dir: &Path, stop: Arc<AtomicBool>, progress: Arc<dyn Fn(f32) + Send + Sync>) -> Result<Vec<Line>, String> {
    let e = |e: whisper_rs::WhisperError| format!("the speech could not be read: {e}");
    if !available() {
        return Err("automatic captions are not part of this build".into());
    }
    let own = language.and_then(|l| extra(dir, l));
    // The larger model does what the built-in one does, and more.
    let large = extra(dir, MORE);
    let more = EXTRA.iter().filter(|e| e.name == MORE && large.is_some()).flat_map(|e| e.languages);
    let known: Vec<&str> = LANGUAGES.iter().chain(more).copied().collect();
    if own.is_none() && language.is_some_and(|l| !known.contains(&l)) {
        return Err("add the file for that language first".into());
    }
    if sound.iter().all(|v| v.abs() < 1e-3) {
        return Ok(vec![]);
    }
    // One that was stopped may still be at work for some seconds. Two at once take too much memory.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if stop.load(SeqCst) {
        return Err(crate::export::CANCELLED.into());
    }
    whisper_rs::install_logging_hooks(); // Nothing listens, so it stays quiet.
    let context = match own.as_ref().or(large.as_ref()) {
        Some(path) => WhisperContext::new_with_params(path, WhisperContextParameters::default()),
        None => WhisperContext::new_from_buffer_with_params(MODEL, WhisperContextParameters::default()),
    }
    .map_err(e)?;
    let mut state = context.create_state().map_err(e)?;
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some(language.unwrap_or("auto")));
    // More threads gain little and would starve the interface.
    p.set_n_threads(std::thread::available_parallelism().map_or(2, |n| n.get() as i32 - 1).clamp(1, 4));
    p.set_token_timestamps(true);
    // One word at a time: lines are made of them here, so that none runs over a pause.
    p.set_max_len(1);
    p.set_split_on_word(true);
    if own.is_some() {
        p.set_token_timestamps(false);
        p.set_max_len(0);
        p.set_no_timestamps(true);
        p.set_single_segment(true);
        p.set_no_context(true);
    }
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    if own.is_none() {
        let heard = progress.clone();
        p.set_progress_callback_safe(move |n: i32| heard(n as f32 / 100.0));
    }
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
    if own.is_some() {
        let unit = FLICKS / HEARD as Time;
        let mut out = vec![];
        let list = parts(sound);
        let floor = sound.iter().fold(0f32, |a, v| a.max(v.abs())) * 0.02;
        for (i, r) in list.iter().enumerate() {
            progress(i as f32 / list.len() as f32);
            let part = &sound[r.clone()];
            // Over silence the model invents speech.
            if part.iter().all(|v| v.abs() < floor.max(1e-3)) {
                continue;
            }
            let mut padded = part.to_vec();
            padded.resize(part.len().max(HEARD as usize * 11 / 10), 0.0);
            // The model would work through half a minute; it needs fifty places a second and some room.
            let mut own = p.clone();
            own.set_audio_ctx((padded.len() as i32 * 50 / HEARD as i32 + 300).min(1500));
            // Trying again and again takes long and helps little; a stuck part just ends.
            own.set_temperature_inc(0.0);
            own.set_max_tokens(20 + padded.len() as i32 * 30 / HEARD as i32);
            let done = state.full(own, &padded);
            if stop.load(SeqCst) {
                return Err(crate::export::CANCELLED.into());
            }
            done.map_err(e)?;
            let mut text = String::new();
            for s in state.as_iter() {
                text += &s.to_str_lossy().map_err(e)?;
            }
            if !text.chars().any(char::is_alphanumeric) {
                continue;
            }
            let mut whole = [Line { start: 0, end: part.len() as Time * unit, text }];
            tighten(&mut whole, part);
            let at = r.start as Time * unit;
            out.extend(lines(&whole[0].text, at + whole[0].start.max(0), at + whole[0].end));
        }
        return Ok(out);
    }
    let (mut padded, map) = condense(sound);
    // The model expects at least a second.
    padded.resize(padded.len().max(HEARD as usize * 11 / 10), 0.0);
    let done = state.full(p, &padded);
    if stop.load(SeqCst) {
        return Err(crate::export::CANCELLED.into());
    }
    done.map_err(e)?;
    let spoken = whisper_rs::get_lang_str(state.full_lang_id_from_state()).unwrap_or_default();
    if language.is_none() && extra(dir, spoken).is_some() {
        drop((state, context, one));
        return listen(sound, Some(spoken), words, dir, stop, progress);
    }
    if language.is_none() && !known.contains(&spoken) && EXTRA.iter().any(|e| e.languages.contains(&spoken)) {
        return Err("the speech seems to be in a language that needs its own file; choose the language to add it".into());
    }
    if own.is_none() && !known.contains(&spoken) {
        return Err("the speech seems to be in a language that cannot be written down well yet; if not, choose the language and try again".into());
    }
    let end = sound.len() as Time * (FLICKS / HEARD as Time);
    let mut out: Vec<Line> = vec![];
    for s in state.as_iter() {
        // Each word comes with the space before it, where the language has spaces.
        let text = s.to_str_lossy().map_err(e)?.into_owned();
        let (from, to) = (s.start_timestamp() * FLICKS / 100, s.end_timestamp() * FLICKS / 100);
        let (from, to) = (whole(&map, from, false).clamp(0, end), whole(&map, to, true).clamp(0, end));
        if !text.trim().is_empty() && to > from {
            out.push(Line { start: from, end: to, text });
        }
    }
    let mut out = spoken_only(out);
    tighten(&mut out, sound);
    unstick(&mut out);
    if words {
        // Each word lasts until the next one starts, unless there is a pause.
        for i in 1..out.len() {
            let next = out[i].start;
            let l = &mut out[i - 1];
            if next - l.end < FLICKS / 4 {
                l.end = next.max(l.start + 1);
            }
        }
        out.iter_mut().for_each(|w| w.text = w.text.trim().into());
        return Ok(out);
    }
    let mut out = rows(out);
    mend(&mut out);
    Ok(out)
}

/// Leaves out descriptions such as "[music]" or "(soft music)", and marks without a word.
fn spoken_only(words: Vec<Line>) -> Vec<Line> {
    let mut out = vec![];
    let mut i = 0;
    while i < words.len() {
        let text = words[i].text.trim();
        let close = match text.chars().next() {
            Some('[') => Some(']'),
            Some('(') => Some(')'),
            Some(c @ ('*' | '\u{266a}')) => Some(c),
            _ => None,
        };
        if let Some(close) = close {
            // Without an end nearby only this one goes, not all that follows.
            let ends = |(k, w): (usize, &Line)| {
                let t = w.text.trim().trim_end_matches(['.', ',', '!', '?']);
                t.ends_with(close) && (k > 0 || t.chars().count() > 1)
            };
            i += words[i..].iter().take(8).enumerate().position(ends).map_or(1, |k| k + 1);
            continue;
        }
        if text.chars().any(char::is_alphanumeric) {
            out.push(words[i].clone());
        }
        i += 1;
    }
    out
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end().ends_with(['.', '!', '?', '\u{2026}', '\u{3002}', '\u{ff1f}', '\u{ff01}'])
}

/// The model may time the first word after a long pause as if it followed the sentence before.
/// Such a word goes to the words it belongs with.
fn unstick(words: &mut [Line]) {
    for i in (1..words.len().saturating_sub(1)).rev() {
        let (before, rest) = words.split_at_mut(i);
        let (last, rest) = (&before[i - 1], rest.split_at_mut(1));
        let (word, next) = (&mut rest.0[0], &mut rest.1[0]);
        let stuck = ends_sentence(&last.text) && word.start - last.end < FLICKS / 4 && next.start - word.end >= FLICKS;
        if stuck && !word.text.trim_end().ends_with(|c: char| c.is_ascii_punctuation() || ends_sentence(&word.text)) {
            word.start = next.start;
            word.end = next.start + (FLICKS / 5).min((next.end - next.start) / 2);
            next.start = word.end;
        }
    }
}

/// Puts words into lines. A line ends with its sentence, before a pause and when it is full.
fn rows(words: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for w in words {
        match out.last_mut() {
            Some(l)
                if w.start - l.end < FLICKS / 2
                    && !ends_sentence(&l.text)
                    && l.text.chars().count() + w.text.trim_end().chars().count() <= LINE as usize =>
            {
                l.text += w.text.trim_end();
                l.end = w.end;
            }
            _ => out.push(Line { text: w.text.trim().into(), ..w }),
        }
    }
    // Over silence the model can get stuck on one line.
    out.dedup_by(|b, a| {
        let same = a.text == b.text;
        if same {
            a.end = b.end;
        }
        same
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_is_cut_where_it_is_quiet() {
        // Bursts of two seconds with half a second between them.
        let sound: Vec<f32> = (0..HEARD * 21).map(|i| if i % (HEARD * 5 / 2) < HEARD * 2 { 0.4 * (i as f32 * 0.3).sin() } else { 0.0 }).collect();
        let p = parts(&sound);
        assert!(p.len() > 2 && p[0].start == 0 && p.last().unwrap().end == sound.len());
        for w in p.windows(2) {
            assert_eq!(w[0].end, w[1].start);
            assert!(w[0].end as u32 % (HEARD * 5 / 2) >= HEARD * 2, "cut inside speech");
        }
        assert!(p.iter().all(|r| r.len() <= HEARD as usize * 8));
        assert!(parts(&[]).is_empty());
        let l = lines("one two three four five six seven eight nine ten eleven twelve", FLICKS, 3 * FLICKS);
        assert_eq!((l.len(), l[0].start, l[1].end), (2, FLICKS, 3 * FLICKS));
        assert!(l.iter().all(|l| l.text.len() <= LINE as usize) && l[0].end == l[1].start);
        assert!(lines("", 0, 5).is_empty());
    }

    #[test]
    fn only_known_language_files_are_kept() {
        let dir = std::env::temp_dir().join(format!("clipcraft-speech-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let from = dir.join("x");
        std::fs::write(&from, b"ggml").unwrap();
        assert!(add(&dir.join("s"), &from).is_err());
        // The right size alone is not enough.
        std::fs::File::create(&from).unwrap().set_len(EXTRA[0].size).unwrap();
        assert!(add(&dir.join("s"), &from).is_err());
        assert_eq!(std::fs::read_dir(dir.join("s")).unwrap().count(), 0);
        assert!(remove(&dir, "../x").is_err() && extra(&dir, "hi").is_none() && extra(&dir, "../x").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn bursts(seconds: f32, when: &[(f32, f32)]) -> Vec<f32> {
        let at = |t: f32| (t * HEARD as f32) as usize;
        (0..at(seconds)).map(|i| if when.iter().any(|(a, b)| (at(*a)..at(*b)).contains(&i)) { 0.5 * (i as f32 * 0.3).sin() } else { 0.0 }).collect()
    }

    #[test]
    fn long_pauses_are_shortened_and_times_found_again() {
        let sound = bursts(10.0, &[(0.0, 2.8), (5.2, 7.6)]);
        let (short, map) = condense(&sound);
        let s = |t: f32| (t * FLICKS as f32) as Time;
        assert!((short.len() as f32 / HEARD as f32 - 5.84).abs() < 0.1, "{}", short.len());
        // The second burst begins 2.32 short, and is 5.2 in the whole sound.
        let found = whole(&map, s(3.12), false);
        assert!((found - s(5.2)).abs() < FLICKS / 20, "{found}");
        assert!((whole(&map, s(1.0), false) - s(1.0)).abs() < FLICKS / 100);
        assert_eq!(condense(&[]).0.len(), 0);
    }

    #[test]
    fn the_end_of_the_line_before_does_not_count() {
        let sound = bursts(10.0, &[(0.0, 2.8), (5.2, 7.6)]);
        let s = |t: f32| (t * FLICKS as f32) as Time;
        let mut l = [Line { start: s(2.72), end: s(8.0), text: "x".into() }];
        tighten(&mut l, &sound);
        assert!((l[0].start - s(5.1)).abs() < FLICKS / 20, "{}", l[0].start);
    }

    #[test]
    fn a_word_is_not_left_alone() {
        let line = |a: i64, b: i64, text: &str| Line { start: a * FLICKS, end: b * FLICKS, text: text.into() };
        let mut l = vec![line(0, 3, "The quick brown fox jumps over the lazy"), line(3, 4, "dog."), line(6, 7, "Yes.")];
        mend(&mut l);
        assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["The quick brown fox jumps over the lazy dog.", "Yes."]);
        assert_eq!(l[0].end, 4 * FLICKS);
    }

    fn timed(words: &[(f64, f64, &str)]) -> Vec<Line> {
        words.iter().map(|&(a, b, t)| Line { start: (a * FLICKS as f64) as Time, end: (b * FLICKS as f64) as Time, text: t.into() }).collect()
    }

    #[test]
    fn a_line_ends_before_a_pause() {
        let words = timed(&[(0.2, 0.4, " The"), (0.4, 0.8, " quick"), (0.8, 1.1, " brown"), (1.1, 1.4, " fox"), (1.4, 1.7, " jumps"), (1.7, 1.9, " over"), (1.9, 2.0, " the"), (2.0, 2.3, " lazy"), (2.3, 2.7, " dog,"), (5.1, 5.5, " um,"), (5.5, 5.9, " today")]);
        let l = rows(words);
        let texts: Vec<&str> = l.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["The quick brown fox jumps over the lazy", "dog,", "um, today"]);
        let mut l = l;
        mend(&mut l);
        // The last word joins its sentence rather than stand alone, and nothing crosses the pause.
        assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["The quick brown fox jumps over the lazy dog,", "um, today"]);
        assert!(l[0].end < 3 * FLICKS && l[1].start > 5 * FLICKS);
    }

    #[test]
    fn a_line_ends_with_its_sentence_and_needs_no_spaces() {
        let l = rows(timed(&[(0.0, 0.3, " Yes."), (0.3, 0.6, " No"), (0.6, 0.9, " more.")]));
        assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Yes.", "No more."]);
        let l = rows(timed(&[(0.0, 0.3, "\u{4eca}\u{65e5}"), (0.3, 0.6, "\u{306f}\u{3002}")]));
        assert_eq!((l.len(), l[0].text.as_str()), (1, "\u{4eca}\u{65e5}\u{306f}\u{3002}"));
    }

    #[test]
    fn a_word_stuck_to_the_sentence_before_goes_after_the_pause() {
        let mut words = timed(&[(7.6, 8.06, " editor."), (8.06, 8.22, " 7"), (10.45, 11.0, " apples"), (11.0, 11.4, " fell.")]);
        unstick(&mut words);
        let l = rows(words);
        assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["editor.", "7 apples fell."]);
        assert_eq!(l[1].start, (10.45 * FLICKS as f64) as Time);
        // A whole utterance of one word stays where it is.
        let mut words = timed(&[(0.0, 0.5, " Go."), (0.5, 0.8, " Now."), (3.0, 3.5, " Stop.")]);
        unstick(&mut words);
        assert_eq!(words[1].start, FLICKS / 2);
    }

    #[test]
    fn what_is_not_said_is_left_out() {
        let words = timed(&[(0.0, 0.1, " (soft"), (0.1, 0.2, " music)"), (0.2, 0.3, " [Music]"), (0.3, 0.4, " \u{266a}"), (0.4, 0.5, " la"), (0.5, 0.6, " \u{266a}"), (0.6, 0.7, " Hello"), (0.7, 0.8, " (there"), (0.8, 0.9, " friend")]);
        assert_eq!(spoken_only(words).iter().map(|l| l.text.trim()).collect::<Vec<_>>(), ["Hello", "friend"]);
    }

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
