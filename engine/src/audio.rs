//! Audio mixing. Playback and export call the same function with the same inputs.

use crate::media::SAMPLE;
use crate::model::*;
use crate::sound::{Bank, HOP, grain_at, stretched, warp_key};

/// Gain is evaluated this often and interpolated in between.
const BLOCK: usize = 64;

/// Range in which a clip is audible, with cross-fade lengths at each end.
fn audible(track: &Track, i: usize) -> (Time, Time, Time, Time) {
    let c = &track.clips[i];
    let lead = c.transition.as_ref().map_or(0, |t| t.duration);
    let tail = track.clips.get(i + 1).and_then(|n| n.transition.as_ref()).map_or(0, |t| t.duration);
    (c.start - lead / 2, c.end() + tail / 2, lead, tail)
}

fn gain(c: &Clip, t: Time, (from, to, lead, tail): (Time, Time, Time, Time)) -> f32 {
    if t < from || t >= to {
        return 0.0;
    }
    let mut g = c.gain_at(t.clamp(c.start, c.end() - 1));
    if t < from + lead {
        g *= (t - from) as f32 / lead as f32;
    }
    if t >= to - tail {
        g *= (to - t) as f32 / tail as f32;
    }
    g
}

/// Sound this long before a block settles the equaliser, so results do not depend on where
/// blocks begin. Its slowest part forgets everything within a fraction of it.
const SETTLE: usize = 1024;

/// Joined clips are mixed at most this many samples at a time, so that the audio callback needs
/// no memory from the system.
const LONGEST: usize = 2048;

/// Splits sound into bass, middle and treble and sets how loud each is.
struct Tone {
    gain: [f32; 3],
    low: [f32; 2],
    high: [f32; 2],
}
impl Tone {
    fn new(eq: [f32; 3]) -> Option<Tone> {
        // 15 dB either way.
        eq.iter().any(|v| *v != 0.0).then(|| Tone { gain: eq.map(|v| 10f32.powf(v * 0.75)), low: [0.0; 2], high: [0.0; 2] })
    }
    fn run(&mut self, part: &mut [f32]) {
        const LOW: f32 = 0.032; // about 250 Hz
        const HIGH: f32 = 0.408; // about 4 kHz
        let [bass, middle, treble] = self.gain;
        for s in part.chunks_exact_mut(2) {
            for (ch, v) in s.iter_mut().enumerate() {
                self.low[ch] += (*v - self.low[ch]) * LOW;
                self.high[ch] += (*v - self.high[ch]) * HIGH;
                *v = self.low[ch] * bass + (self.high[ch] - self.low[ch]) * middle + (*v - self.high[ch]) * treble;
            }
        }
    }
}

/// Adds nothing outside clips: `out` is interleaved stereo, overwritten. Answers how loud the left
/// and right got; above 1 the sound had to be squeezed.
pub fn mix(p: &Project, sounds: &Bank, first: i64, out: &mut [f32]) -> [f32; 2] {
    out.fill(0.0);
    if p.tracks.iter().flat_map(|t| &t.clips).any(|c| matches!(c.content, Content::Film { .. })) {
        for (i, part) in out.chunks_mut(LONGEST * 2).enumerate() {
            add(&p.tracks, sounds, first + (i * LONGEST) as i64, part);
        }
    } else {
        add(&p.tracks, sounds, first, out);
    }
    let mut peak = [0f32; 2];
    for s in out.chunks_exact_mut(2) {
        for (v, m) in s.iter_mut().zip(&mut peak) {
            *m = m.max(v.abs());
            *v = limit(*v);
        }
    }
    peak
}

fn add(tracks: &[Track], sounds: &Bank, first: i64, out: &mut [f32]) {
    let frames = out.len() / 2;
    let (t0, t1) = (first * SAMPLE, (first + frames as i64) * SAMPLE);
    for track in tracks.iter().filter(|t| is_heard(tracks, t)) {
        for (i, c) in track.clips.iter().enumerate() {
            let range = audible(track, i);
            if range.1 <= t0 || range.0 >= t1 {
                continue;
            }
            let mut tone = Tone::new(c.props.eq);
            let before = if tone.is_some() { SETTLE } else { 0 };
            let mut inner: Option<[f32; (LONGEST + SETTLE) * 2]> = None;
            let (src, steady, step, table) = match &c.content {
                Content::Media { speed, curve, reversed, .. } => {
                    let Some((pcm, _)) = sounds.source(c) else { continue };
                    let table = stretched(c).then(|| sounds.warp.get(&warp_key(c)));
                    (pcm.samples(), curve.is_empty(), if *reversed { -*speed } else { *speed }, table)
                }
                Content::Film { tracks, .. } => {
                    let part = &mut inner.insert([0.0; _])[..(frames + before) * 2];
                    add(tracks, sounds, c.source_time(t0).div_euclid(SAMPLE) - before as i64, part);
                    (&[][..], true, 1.0, None)
                }
                _ => continue,
            };
            for b in (0..frames + before).step_by(BLOCK) {
                let n = BLOCK.min(frames + before - b);
                let t = t0 + (b as i64 - before as i64) * SAMPLE;
                let (g0, g1) = (gain(c, t, range), gain(c, t + n as i64 * SAMPLE, range));
                if g0 == 0.0 && g1 == 0.0 && tone.is_none() {
                    continue;
                }
                let mut part = [0f32; BLOCK * 2];
                let part = &mut part[..n * 2];
                let at = |t: Time| c.balance_at(t.clamp(c.start, c.end()));
                let (b0, b1) = (at(t), at(t + n as i64 * SAMPLE));
                let (left, right) = ((g0 * b0[0], g1 * b1[0]), (g0 * b0[1], g1 * b1[1]));
                let slope = |(from, to): (f32, f32)| (to - from) / n as f32;
                let (ls, rs) = (slope(left), slope(right));
                if let Some(inner) = &inner {
                    part.copy_from_slice(&inner[b * 2..(b + n) * 2]);
                } else if let Some(table) = table {
                    grains(c, src, table, (t - c.start) / SAMPLE, part);
                } else {
                    plain(c, src, t, n, step, steady, part);
                }
                if let Some(tone) = &mut tone {
                    tone.run(part);
                }
                if b < before {
                    continue;
                }
                for (k, (o, s)) in out[(b - before) * 2..].chunks_exact_mut(2).zip(part.chunks_exact(2)).enumerate() {
                    o[0] += s[0] * (left.0 + ls * k as f32);
                    o[1] += s[1] * (right.0 + rs * k as f32);
                }
            }
        }
    }
}

/// Reads the source at the clip's speed.
fn plain(c: &Clip, src: &[[i16; 2]], t: Time, n: usize, step: f64, steady: bool, part: &mut [f32]) {
    let origin = c.source_time(t) as f64 / SAMPLE as f64;
    let step = if steady { step } else { (c.source_time(t + n as i64 * SAMPLE) as f64 / SAMPLE as f64 - origin) / n as f64 };
    for (k, o) in part.chunks_exact_mut(2).enumerate() {
        let pos = origin + k as f64 * step;
        let base = pos.floor();
        if base < 0.0 || base as usize >= src.len() {
            continue;
        }
        let (j, f) = (base as usize, (pos - base) as f32);
        let a = src[j];
        let z = *src.get(j + 1).unwrap_or(&a);
        for ch in 0..2 {
            o[ch] = (a[ch] as f32 + (z[ch] as f32 - a[ch] as f32) * f) / 32768.0;
        }
    }
}

/// Overlaps short pieces played at normal pitch, spaced to follow the clip's speed.
fn grains(c: &Clip, src: &[[i16; 2]], table: Option<&std::sync::Arc<Vec<i16>>>, rel: i64, out: &mut [f32]) {
    let dir = if matches!(&c.content, Content::Media { reversed: true, .. }) { -1 } else { 1 };
    let mut now: Option<(i64, i64, i64)> = None;
    for (i, o) in out.chunks_exact_mut(2).enumerate() {
        let n = rel + i as i64;
        let k = n.div_euclid(HOP);
        let (_, a, b) = match now {
            Some(x) if x.0 == k => x,
            _ => (k, grain_at(c, table, k), grain_at(c, table, k + 1)),
        };
        now = Some((k, a, b));
        let at = n - k * HOP;
        // Raised cosine; the two weights always add up to one.
        let w = 0.5 - 0.5 * (at as f32 / HOP as f32 * std::f32::consts::PI).cos();
        let get = |i: i64| usize::try_from(i).ok().and_then(|i| src.get(i)).copied().unwrap_or([0; 2]);
        let (x, y) = (get(a + dir * at), get(b + dir * (at - HOP)));
        for ch in 0..2 {
            o[ch] = (x[ch] as f32 * (1.0 - w) + y[ch] as f32 * w) / 32768.0;
        }
    }
}

/// Transparent below 0.9, then bends smoothly towards full scale instead of clipping.
fn limit(x: f32) -> f32 {
    const K: f32 = 0.9;
    let a = x.abs();
    if a <= K { x } else { x.signum() * (K + (1.0 - K) * (1.0 - (-(a - K) / (1.0 - K)).exp())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Edit, Editor};
    use crate::media::{Pcm, RATE};
    use crate::sound::warp;
    use std::collections::HashMap;
    use std::sync::Arc;
    use serde_json::json;

    fn setup(name: &str) -> (Editor, String, Bank) {
        with(name, (0..RATE * 2).map(|i| [(i % 10_000) as i16, 5_000]).collect())
    }
    fn with(name: &str, ramp: Vec<[i16; 2]>) -> (Editor, String, Bank) {
        let path = std::env::temp_dir().join(format!("clipcraft-{name}-{}.pcm", std::process::id()));
        let pcm = Arc::new(Pcm::from_samples(&ramp, &path).unwrap());
        let mut e = Editor::new(Project::new("t", 64, 64, 30));
        e.add_asset(Asset {
            id: "a".into(), path: "".into(), name: "a".into(), kind: AssetKind::Audio,
            duration: 2 * FLICKS, width: 0, height: 0, has_audio: true, repeats: false, credit: String::new(),
        });
        let id = go(&mut e, json!({"op":"add_media","asset":"a","at":FLICKS}));
        std::fs::remove_file(path).ok();
        (e, id, Bank { pcm: HashMap::from([("a".to_string(), pcm)]), ..Default::default() })
    }
    fn go(e: &mut Editor, v: serde_json::Value) -> String {
        e.apply(serde_json::from_value::<Edit>(v).unwrap(), "").unwrap().unwrap_or_default()
    }

    #[test]
    fn the_equaliser_changes_its_part_and_does_not_depend_on_blocks() {
        let level = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        for (hz, eq, up) in [(60.0, [1.0, 0.0, 0.0], true), (60.0, [0.0, 0.0, 1.0], false), (1000.0, [0.0, 1.0, 0.0], true), (12_000.0, [0.0, 0.0, 1.0], true), (12_000.0, [1.0, 0.0, 0.0], false)] {
            let tone = (0..RATE * 2).map(|i| [((i as f32 / RATE as f32 * hz * std::f32::consts::TAU).sin() * 3000.0) as i16; 2]).collect();
            let (mut e, c, s) = with(&format!("eq{hz}{}", eq[0]), tone);
            let whole = |e: &Editor| {
                let mut v = vec![0.0; RATE as usize * 2];
                mix(&e.project, &s, RATE as i64 * 3 / 2, &mut v);
                v
            };
            let flat = level(&whole(&e));
            go(&mut e, json!({"op":"props","clip":c,"patch":{"eq":eq}}));
            let v = whole(&e);
            let k = level(&v) / flat;
            assert!(if up { k > 2.5 && k < 6.0 } else { (0.8..1.35).contains(&k) }, "{hz} {eq:?}: {k}");
            // The same in odd pieces.
            let mut pieces = vec![0.0; v.len()];
            let mut at = 0;
            for n in [2, 130, 998, 4000].into_iter().cycle() {
                let to = (at + n).min(v.len());
                mix(&e.project, &s, RATE as i64 * 3 / 2 + at as i64 / 2, &mut pieces[at..to]);
                at = to;
                if at == v.len() {
                    break;
                }
            }
            assert!(v.iter().zip(&pieces).all(|(a, b)| (a - b).abs() < 1e-4));
        }
    }

    #[test]
    fn joined_clips_sound_like_before() {
        let (mut e, id, s) = setup("film");
        e.add_asset(Asset {
            id: "i".into(), path: "".into(), name: "i".into(), kind: AssetKind::Image,
            duration: 0, width: 4, height: 4, has_audio: false, repeats: false, credit: String::new(),
        });
        let picture = go(&mut e, json!({"op":"add_media","asset":"i","at":0}));
        go(&mut e, json!({"op":"trim","clip":id,"start":FLICKS*3/2}));
        go(&mut e, json!({"op":"props","clip":id,"patch":{"fade_in":FLICKS/4,"eq":[0.5,0.0,-0.5]}}));
        let whole = |e: &Editor| {
            let mut v = vec![0.0; RATE as usize * 6];
            mix(&e.project, &s, 0, &mut v);
            v
        };
        // The very end fades out against clicks, now in both the clip and the whole.
        let same = |a: &[f32], b: &[f32]| {
            let far: Vec<(usize, f32, f32)> = a.iter().zip(b).enumerate().filter(|(i, (a, b))| (*a - *b).abs() > 1e-3 && !(RATE as usize * 3 - BLOCK..RATE as usize * 3).contains(&(i / 2))).map(|(i, (a, b))| (i / 2, *a, *b)).collect();
            assert!(far.is_empty(), "{} from {:?}", far.len(), far[0]);
        };
        let before = whole(&e);
        let film = go(&mut e, json!({"op":"wrap","clips":[picture, id]}));
        assert_eq!(e.project.tracks.len(), 1);
        same(&whole(&e), &before);
        // Its second half begins where the first ends.
        let right = go(&mut e, json!({"op":"split","clip":film,"at":2*FLICKS}));
        same(&whole(&e), &before);
        go(&mut e, json!({"op":"props","clip":right,"patch":{"volume":0.5}}));
        let half = whole(&e);
        let at = RATE as usize * 5;
        assert!((half[at] - before[at] * 0.5).abs() < 1e-3 && before[at].abs() > 0.01);
    }

    #[test]
    fn sample_exact_placement_and_chunk_independence() {
        let (e, _, s) = setup("place");
        let mut whole = vec![0.0; RATE as usize * 6];
        mix(&e.project, &s, 0, &mut whole);
        let at = RATE as usize;
        assert_eq!(whole[at * 2 - 1], 0.0);
        assert_eq!(whole[at * 2 + 1], 5_000.0 / 32768.0);
        assert_eq!(whole[(at + 123) * 2], 123.0 / 32768.0);
        let mut parts = vec![];
        for i in 0..RATE as i64 * 3 / 960 {
            let mut b = vec![0.0; 1920];
            mix(&e.project, &s, i * 960, &mut b);
            parts.extend(b);
        }
        assert_eq!(whole, parts);
    }

    #[test]
    fn sound_moves_between_the_sides_and_one_track_plays_alone() {
        let (mut e, id, s) = with("pan", vec![[8_000, 4_000]; RATE as usize * 2]);
        let at = |e: &Editor, t: f64| {
            let mut v = vec![0.0; 2];
            mix(&e.project, &s, (t * RATE as f64) as i64, &mut v);
            [(v[0] * 32768.0).round() as i32, (v[1] * 32768.0).round() as i32]
        };
        assert_eq!(at(&e, 2.0), [8_000, 4_000]);
        go(&mut e, json!({"op":"props","clip":id,"patch":{"pan":-1.0}}));
        assert_eq!(at(&e, 2.0), [8_000, 0]);
        go(&mut e, json!({"op":"props","clip":id,"patch":{"pan":0.5}}));
        assert_eq!(at(&e, 2.0), [4_000, 4_000]);
        go(&mut e, json!({"op":"set_keys","clip":id,"keys":{"pan":[{"t":0,"v":-1.0,"ease":"steady"},{"t":2 * FLICKS,"v":1.0}]}}));
        assert!(at(&e, 1.01)[1] < 100 && at(&e, 2.98)[0] < 200);
        let middle = at(&e, 2.0);
        assert!((middle[0] - 8_000).abs() < 40 && (middle[1] - 4_000).abs() < 40, "{middle:?}");
        go(&mut e, json!({"op":"clear_keys","clip":id,"prop":"pan"}));
        go(&mut e, json!({"op":"props","clip":id,"patch":{"pan":0.0}}));

        // A second track, then one of both alone.
        let from = json!(e.project.clip(&id).unwrap());
        let copy = go(&mut e, json!({"op":"paste","from":from,"at":FLICKS}));
        assert_eq!(at(&e, 2.0), [16_000, 8_000]);
        go(&mut e, json!({"op":"props","clip":copy,"patch":{"volume":0.5}}));
        let own = e.project.tracks[e.project.find(&copy).unwrap().0].id.clone();
        go(&mut e, json!({"op":"track_flags","track":own.clone(),"solo":true}));
        assert_eq!(at(&e, 2.0), [4_000, 2_000]);
        assert_eq!(e.project.every_clip().filter(|c| c.2).count(), 1);
        go(&mut e, json!({"op":"track_flags","track":own,"muted":true}));
        assert_eq!(at(&e, 2.0), [0, 0]);
    }

    /// Upward zero crossings a second: the pitch of a tone.
    fn pitch(s: &[f32]) -> f32 {
        let left: Vec<f32> = s.iter().step_by(2).copied().collect();
        let n = left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        n as f32 * RATE as f32 / left.len() as f32
    }

    #[test]
    fn speed_keeps_or_changes_pitch_as_asked() {
        let tone = (0..RATE * 2).map(|i| [((i as f32 / RATE as f32 * 220.0 * std::f32::consts::TAU).sin() * 10_000.0) as i16; 2]);
        let (mut e, id, mut s) = with("pitch", tone.collect());
        for (op, value) in [("speed", json!(1.7)), ("speed", json!(0.6)), ("speed_curve", json!([[0.0, 0.5], [0.5, 2.0], [1.0, 0.8]]))] {
            let key = if op == "speed" { "speed" } else { "points" };
            go(&mut e, json!({"op":op,"clip":id,key:value}));
            let c = e.project.clip(&id).unwrap().clone();
            s.warp.insert(warp_key(&c), Arc::new(warp(&c, s.pcm["a"].samples())));
            let (from, n) = ((c.start / SAMPLE) as usize + 4_000, (c.duration / SAMPLE) as usize - 8_000);
            let mut b = vec![0.0; n * 2];
            mix(&e.project, &s, from as i64, &mut b);
            assert!((pitch(&b) - 220.0).abs() < 4.0, "{op}: {}", pitch(&b));
            // No dips or clicks where pieces join: a steady tone stays steady.
            for part in b.chunks_exact(960) {
                let peak = part.iter().fold(0f32, |m, x| m.max(x.abs()));
                assert!((0.27..0.33).contains(&peak), "{op}: {peak}");
            }
            // The same sound whatever size the device asks for.
            let mut parts = vec![0.0; n * 2 / 512 * 512];
            for (i, p) in parts.chunks_exact_mut(512).enumerate() {
                mix(&e.project, &s, from as i64 + i as i64 * 256, p);
            }
            assert!(parts.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-4));
        }
        go(&mut e, json!({"op":"speed_curve","clip":id,"points":[]}));
        go(&mut e, json!({"op":"speed","clip":id,"speed":2.0}));
        go(&mut e, json!({"op":"props","clip":id,"patch":{"keep_pitch":false}}));
        let mut b = vec![0.0; RATE as usize];
        mix(&e.project, &s, RATE as i64 + 4_000, &mut b);
        assert!((pitch(&b) - 440.0).abs() < 5.0, "{}", pitch(&b));
    }

    #[test]
    fn fades_reverse_mute_and_limit() {
        let (mut e, id, s) = setup("fade");
        go(&mut e, json!({"op":"props","clip":id,"patch":{"fade_in":FLICKS}}));
        let mut b = vec![0.0; 128];
        let probe = |e: &Editor, t: i64, b: &mut Vec<f32>| {
            mix(&e.project, &s, t, b);
            b[1] * 32768.0
        };
        assert!((probe(&e, RATE as i64 * 3 / 2, &mut b) - 2_500.0).abs() < 1.0);
        go(&mut e, json!({"op":"reverse","clip":id}));
        mix(&e.project, &s, RATE as i64 * 2 + 10, &mut b);
        assert!(b[0] > b[2], "reversed ramp must fall");
        let track = e.project.tracks[1].id.clone();
        go(&mut e, json!({"op":"track_flags","track":track.clone(),"muted":true}));
        assert_eq!(probe(&e, RATE as i64 * 2, &mut b), 0.0);
        go(&mut e, json!({"op":"track_flags","track":track,"muted":false}));
        let one = mix(&e.project, &s, RATE as i64 * 2, &mut b);
        go(&mut e, json!({"op":"props","clip":id,"patch":{"volume":2.0}}));
        let two = mix(&e.project, &s, RATE as i64 * 2, &mut b);
        assert!(one[1] > 0.1 && (two[1] - one[1] * 2.0).abs() < 1e-3, "{one:?} {two:?}");
        assert!(limit(50.0) <= 1.0 && limit(-50.0) >= -1.0 && limit(0.5) == 0.5);
    }
}
