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

/// Adds nothing outside clips: `out` is interleaved stereo, overwritten.
pub fn mix(p: &Project, sounds: &Bank, first: i64, out: &mut [f32]) {
    out.fill(0.0);
    let frames = out.len() / 2;
    let (t0, t1) = (first * SAMPLE, (first + frames as i64) * SAMPLE);
    for track in p.tracks.iter().filter(|t| !t.muted) {
        for (i, c) in track.clips.iter().enumerate() {
            let range = audible(track, i);
            if range.1 <= t0 || range.0 >= t1 {
                continue;
            }
            let Content::Media { speed, curve, reversed, .. } = &c.content else { continue };
            let Some((pcm, _)) = sounds.source(c) else { continue };
            let src = pcm.samples();
            let step = if *reversed { -*speed } else { *speed };
            let table = stretched(c).then(|| sounds.warp.get(&warp_key(c)));
            for b in (0..frames).step_by(BLOCK) {
                let n = BLOCK.min(frames - b);
                let t = t0 + b as i64 * SAMPLE;
                let (g0, g1) = (gain(c, t, range), gain(c, t + n as i64 * SAMPLE, range));
                if g0 == 0.0 && g1 == 0.0 {
                    continue;
                }
                let slope = (g1 - g0) / n as f32;
                if let Some(table) = table {
                    grains(c, src, table, (t - c.start) / SAMPLE, &mut out[b * 2..(b + n) * 2], g0, slope);
                    continue;
                }
                let origin = c.source_time(t) as f64 / SAMPLE as f64;
                let step = if curve.is_empty() {
                    step
                } else {
                    (c.source_time(t + n as i64 * SAMPLE) as f64 / SAMPLE as f64 - origin) / n as f64
                };
                for k in 0..n {
                    let pos = origin + k as f64 * step;
                    let base = pos.floor();
                    if base < 0.0 || base as usize >= src.len() {
                        continue;
                    }
                    let (j, f) = (base as usize, (pos - base) as f32);
                    let a = src[j];
                    let z = *src.get(j + 1).unwrap_or(&a);
                    let g = (g0 + slope * k as f32) / 32768.0;
                    for ch in 0..2 {
                        out[(b + k) * 2 + ch] += (a[ch] as f32 + (z[ch] as f32 - a[ch] as f32) * f) * g;
                    }
                }
            }
        }
    }
    out.iter_mut().for_each(|s| *s = limit(*s));
}

/// Overlaps short pieces played at normal pitch, spaced to follow the clip's speed.
fn grains(c: &Clip, src: &[[i16; 2]], table: Option<&std::sync::Arc<Vec<i16>>>, rel: i64, out: &mut [f32], g0: f32, slope: f32) {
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
        let g = (g0 + slope * i as f32) / 32768.0;
        for ch in 0..2 {
            o[ch] += (x[ch] as f32 * (1.0 - w) + y[ch] as f32 * w) * g;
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
            duration: 2 * FLICKS, width: 0, height: 0, has_audio: true,
        });
        let id = go(&mut e, json!({"op":"add_media","asset":"a","at":FLICKS}));
        std::fs::remove_file(path).ok();
        (e, id, Bank { pcm: HashMap::from([("a".to_string(), pcm)]), ..Default::default() })
    }
    fn go(e: &mut Editor, v: serde_json::Value) -> String {
        e.apply(serde_json::from_value::<Edit>(v).unwrap(), "").unwrap().unwrap_or_default()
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
        go(&mut e, json!({"op":"track_flags","track":track,"muted":true}));
        assert_eq!(probe(&e, RATE as i64 * 2, &mut b), 0.0);
        assert!(limit(50.0) <= 1.0 && limit(-50.0) >= -1.0 && limit(0.5) == 0.5);
    }
}
