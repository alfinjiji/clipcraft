//! Sound analysis done ahead of playback: natural pitch at other speeds, noise removal and
//! beat detection. Results are plain tables the audio callback can read without waiting.

use crate::media::{Pcm, RATE, SAMPLE, pcm_path};
use crate::model::*;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

/// Grains start this many samples apart and fade over the same distance.
pub const HOP: i64 = 960;
/// Grains before the clip's start that transitions can reach.
const LEAD: i64 = 150;
/// How far a grain may move to line up with the one before it.
const REACH: i64 = 480;

/// Everything the mixer reads. Cloning is cheap.
#[derive(Default, Clone)]
pub struct Bank {
    pub pcm: HashMap<String, Arc<Pcm>>,
    pub warp: HashMap<u64, Arc<Vec<i16>>>,
}

pub fn clean_name(asset: &str) -> String {
    format!("{asset}.clean")
}

/// What the clip's sound is called when only the wanted part of it is left.
pub fn part_name(c: &Clip, asset: &str) -> String {
    if c.props.keep == "all" { asset.into() } else { crate::split::name(asset, &c.props.keep) }
}

/// What the clip's sound is called once cleaned and changed as asked.
pub fn sound_name(c: &Clip) -> Option<String> {
    let Content::Media { asset, frozen: false, .. } = &c.content else { return None };
    let mut name = part_name(c, asset);
    if c.props.denoise {
        name = clean_name(&name);
    }
    if c.props.voice != "none" {
        name = format!("{name}.{}", c.props.voice);
    }
    Some(name)
}

impl Bank {
    /// The clip's samples, and whether they are the ones asked for or a stand-in.
    pub fn source(&self, c: &Clip) -> Option<(&Arc<Pcm>, bool)> {
        let Content::Media { asset, frozen: false, .. } = &c.content else { return None };
        if let Some(p) = self.pcm.get(&sound_name(c)?) {
            return Some((p, true));
        }
        let part = part_name(c, asset);
        let clean = self.pcm.get(&clean_name(&part)).filter(|_| c.props.denoise);
        clean.or_else(|| self.pcm.get(&part)).or_else(|| self.pcm.get(asset)).map(|p| (p, false))
    }
}

/// Whether the clip needs grains rather than plain resampling.
pub fn stretched(c: &Clip) -> bool {
    matches!(&c.content, Content::Media { speed, curve, frozen: false, .. } if *speed != 1.0 || !curve.is_empty())
        && c.props.keep_pitch
}

/// Identifies the grain table for exactly this stretch of sound.
pub fn warp_key(c: &Clip) -> u64 {
    let mut h = DefaultHasher::new();
    if let Content::Media { asset, source_in, speed, curve, reversed, .. } = &c.content {
        (asset, source_in, speed.to_bits(), reversed, c.duration, c.props.denoise, &c.props.voice, &c.props.keep).hash(&mut h);
        curve.iter().flatten().for_each(|v| v.to_bits().hash(&mut h));
    }
    h.finish()
}

fn grain_centre(c: &Clip, k: i64) -> i64 {
    c.source_time(c.start + k * HOP * SAMPLE) / SAMPLE
}

pub fn grain_shift(table: Option<&Arc<Vec<i16>>>, k: i64) -> i64 {
    table.and_then(|t| t.get(usize::try_from(k + LEAD).ok()?)).map_or(0, |v| *v as i64)
}

pub fn grain_at(c: &Clip, table: Option<&Arc<Vec<i16>>>, k: i64) -> i64 {
    grain_centre(c, k) + grain_shift(table, k)
}

/// Moves every grain to where its fade-in best matches the previous grain's fade-out, so
/// overlapping waves add up instead of cancelling.
pub fn warp(c: &Clip, src: &[[i16; 2]]) -> Vec<i16> {
    let reversed = matches!(&c.content, Content::Media { reversed: true, .. });
    let dir = if reversed { -1 } else { 1 };
    let mono = |i: i64| -> f32 {
        usize::try_from(i).ok().and_then(|i| src.get(i)).map_or(0.0, |s| s[0] as f32 + s[1] as f32)
    };
    let count = c.duration / (HOP * SAMPLE) + 2 * LEAD;
    let mut out = Vec::with_capacity(count as usize);
    let mut last: Option<i64> = None;
    let mut want = [0f32; HOP as usize];
    for i in 0..count {
        let centre = grain_centre(c, i - LEAD);
        let shift = match last {
            // Nothing to line up with, or already continuous.
            None => 0,
            Some(l) if l + dir * HOP == centre => 0,
            Some(l) => {
                (0..HOP).for_each(|n| want[n as usize] = mono(l + dir * n));
                let score = |s: i64, step: usize| -> f32 {
                    let (mut dot, mut power) = (0f32, 1f32);
                    for n in (0..HOP).step_by(step) {
                        let v = mono(centre + s + dir * (n - HOP));
                        dot += v * want[n as usize];
                        power += v * v;
                    }
                    dot / power.sqrt()
                };
                let best = |range: &mut dyn Iterator<Item = i64>, step| {
                    range.map(|s| (score(s, step), s)).fold((f32::MIN, 0), |a, b| if b.0 > a.0 { b } else { a }).1
                };
                let rough = best(&mut (-REACH..=REACH).step_by(8), 8);
                best(&mut (rough - 7..=rough + 7), 4)
            }
        };
        last = Some(centre + shift);
        out.push(shift as i16);
    }
    out
}

/// Writes a copy of the asset's sound with steady noise removed, unless it exists.
pub fn cache_clean(asset: &str, pcm: &Pcm, cache: &Path) -> Result<(), String> {
    let e = |e: std::io::Error| format!("cannot write the cache: {e}");
    let to = pcm_path(cache, &clean_name(asset));
    if to.exists() {
        return Ok(());
    }
    const N: usize = nnnoiseless::DenoiseState::FRAME_SIZE;
    let tmp = to.with_extension("tmp");
    let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(e)?);
    let mut states = [nnnoiseless::DenoiseState::new(), nnnoiseless::DenoiseState::new()];
    let src = pcm.samples();
    let mut done = 0;
    // The filter answers one frame late; the extra frame at the end flushes it.
    for f in 0..src.len().div_ceil(N) + 1 {
        let part = src.get(f * N..).map_or(&[][..], |s| &s[..s.len().min(N)]);
        let mut result = [[0f32; N]; 2];
        for ch in 0..2 {
            let mut input = [0f32; N];
            part.iter().zip(&mut input).for_each(|(s, i)| *i = s[ch] as f32);
            states[ch].process_frame(&mut result[ch], &input);
        }
        if f > 0 {
            let n = N.min(src.len() - done);
            for i in 0..n {
                let s = [result[0][i], result[1][i]].map(|v| v.round().clamp(-32768.0, 32767.0) as i16);
                out.write_all(bytemuck::bytes_of(&s)).map_err(e)?;
            }
            done += n;
        }
    }
    out.into_inner().map_err(|x| x.to_string())?.sync_all().map_err(e)?;
    std::fs::rename(&tmp, &to).map_err(e)
}

/// Finds a steady pulse and returns its beats in source time.
pub fn beats(pcm: &Pcm) -> Vec<Time> {
    const STEP: usize = 480; // 10 ms
    let per_second = RATE as f32 / STEP as f32;
    // Rise in loudness in a bass, a middle and a treble band.
    let (mut low, mut mid) = (0f32, 0f32);
    let mut before = [0f32; 3];
    let mut rise: Vec<f32> = pcm
        .samples()
        .chunks(STEP)
        .map(|c| {
            let mut power = [0f32; 3];
            for s in c {
                let x = (s[0] as f32 + s[1] as f32) / 65536.0;
                low += (x - low) * 0.02;
                mid += (x - mid) * 0.3;
                for (p, v) in power.iter_mut().zip([low, mid - low, x - mid]) {
                    *p += v * v;
                }
            }
            let level = power.map(|p| (1.0 + 1000.0 * p / STEP as f32).ln());
            let r = (0..3).map(|i| (level[i] - before[i]).max(0.0)).sum();
            before = level;
            r
        })
        .collect();
    let n = rise.len();
    let mean = rise.iter().sum::<f32>() / n.max(1) as f32;
    if n < 200 || mean < 1e-4 {
        return vec![];
    }
    let spread = (rise.iter().map(|r| (r - mean).powi(2)).sum::<f32>() / n as f32).sqrt().max(1e-6);
    rise.iter_mut().for_each(|r| *r = (*r - mean) / spread);

    // Strongest repetition between 60 and 200 beats a minute, favouring about 120. Up to
    // three minutes are enough to tell.
    let heard = &rise[..n.min(18_000)];
    let repeat = |lag: usize| -> f32 {
        let around = |l: usize| heard.iter().zip(&heard[l.min(heard.len())..]).map(|(a, b)| a * b).sum::<f32>();
        let bias = (lag as f32 / (per_second * 0.5)).log2();
        (around(lag) + 0.5 * around(lag * 2)) * (-0.5 * bias * bias).exp()
    };
    let (from, to) = ((per_second * 0.3) as usize, per_second as usize);
    let period = (from..=to).map(|l| (l, repeat(l))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(50, |x| x.0);

    // Best chain of loud moments about one period apart.
    let mut score = rise.clone();
    let mut back = vec![usize::MAX; n];
    for i in period / 2..n {
        let (mut best, mut at) = (0.0, usize::MAX);
        for j in i.saturating_sub(period * 2)..=i - period / 2 {
            let off = ((i - j) as f32 / period as f32).ln();
            let s = score[j] - 100.0 * off * off;
            if s > best {
                (best, at) = (s, j);
            }
        }
        score[i] += best;
        back[i] = at;
    }
    let mut i = (n - period.min(n)..n).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0);
    let mut out = vec![];
    loop {
        out.push(i as Time * STEP as Time * SAMPLE);
        if back[i] == usize::MAX {
            break;
        }
        i = back[i];
    }
    out.reverse();
    out.truncate(20_000);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(name: &str, s: &[[i16; 2]]) -> Arc<Pcm> {
        let path = std::env::temp_dir().join(format!("clipcraft-{name}-{}.pcm", new_id()));
        let p = Pcm::from_samples(s, &path).unwrap();
        std::fs::remove_file(path).unwrap();
        Arc::new(p)
    }
    fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    #[test]
    fn beats_follow_a_drum() {
        let mut seed = 7;
        for bpm in [92.0, 128.0f32] {
            let gap = RATE as f32 * 60.0 / bpm;
            let s: Vec<[i16; 2]> = (0..RATE as usize * 20)
                .map(|i| {
                    let t = (i as f32 - 12_000.0).rem_euclid(gap) / RATE as f32;
                    let v = noise(&mut seed) * 300.0 + (t * 377.0).sin() * (-t * 25.0).exp() * 15_000.0;
                    [v as i16; 2]
                })
                .collect();
            let b = beats(&pcm("beat", &s));
            assert!((b.len() as f32 - 20.0 * bpm / 60.0).abs() < 3.0, "{bpm}: {}", b.len());
            let late = b.iter().filter(|t| {
                let x = ((**t / SAMPLE) as f32 - 12_000.0).rem_euclid(gap);
                x.min(gap - x) > RATE as f32 * 0.03
            });
            assert!(late.count() < 3, "{bpm}");
        }
        assert!(beats(&pcm("quiet", &vec![[0; 2]; 200_000])).is_empty());
    }

    #[test]
    fn noise_is_removed_without_moving_the_sound() {
        let mut seed = 3;
        let s: Vec<[i16; 2]> = (0..RATE as usize * 4).map(|_| [(noise(&mut seed) * 1500.0) as i16; 2]).collect();
        let dir = std::env::temp_dir().join(format!("clipcraft-clean-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        cache_clean("a", &pcm("noise", &s), &dir).unwrap();
        let out = Pcm::load(&pcm_path(&dir, &clean_name("a"))).unwrap();
        assert_eq!(out.samples().len(), s.len());
        let loud = |s: &[[i16; 2]]| (s[RATE as usize * 2..].iter().map(|s| (s[0] as f64).powi(2)).sum::<f64>()).sqrt();
        assert!(loud(out.samples()) < loud(&s) / 5.0, "{} {}", loud(out.samples()), loud(&s));
        drop(out); // Windows keeps files that are in use.
        std::fs::remove_dir_all(dir).unwrap();
    }
}
