//! Finds out how much later or earlier one camera was started than another, by what both heard.

use crate::media::SAMPLE;
use crate::model::Time;
use rustfft::{FftPlanner, num_complex::Complex};

/// Samples in one part, 1/100 s.
const PART: usize = 480;
type C = Complex<f32>;

/// How suddenly it gets louder or quieter, every 1/100 s. Microphones differ in loudness and
/// tone but agree on that.
fn outline(pcm: &[[i16; 2]]) -> Vec<f32> {
    let loud: Vec<f32> = pcm
        .chunks(PART)
        .map(|c| {
            // The difference of neighbours leaves out rumble and wind.
            let sum: f32 = c.windows(2).map(|w| (w[1][0] as f32 + w[1][1] as f32 - w[0][0] as f32 - w[0][1] as f32).powi(2)).sum();
            (sum / c.len() as f32 + 400.0).ln()
        })
        .collect();
    let mut sums = vec![0f64; loud.len() + 1];
    for (i, v) in loud.iter().enumerate() {
        sums[i + 1] = sums[i] + *v as f64;
    }
    (0..loud.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(25), (i + 26).min(loud.len()));
            loud[i] - ((sums[b] - sums[a]) / (b - a) as f64) as f32
        })
        .collect()
}

/// For each shift `s` from `-(a.len()-1)`, the sum of `a[i] * b[i + s]`.
fn correlate(a: &[f32], b: &[f32]) -> Vec<f32> {
    let n = (a.len() + b.len()).next_power_of_two();
    let mut plan = FftPlanner::new();
    let (there, back) = (plan.plan_fft_forward(n), plan.plan_fft_inverse(n));
    let wave = |v: &[f32]| {
        let mut w: Vec<C> = v.iter().map(|x| C::new(*x, 0.0)).collect();
        w.resize(n, C::default());
        there.process(&mut w);
        w
    };
    let mut x: Vec<C> = wave(a).iter().zip(wave(b)).map(|(a, b)| a.conj() * b).collect();
    back.process(&mut x);
    let first = 1 - a.len() as i64;
    (0..a.len() + b.len() - 1).map(|i| x[(first + i as i64).rem_euclid(n as i64) as usize].re / n as f32).collect()
}

/// What is at a time in the first recording is this much later in the second. None if they
/// did not hear the same.
pub fn shift(a: &[[i16; 2]], b: &[[i16; 2]], stop: &dyn Fn() -> bool) -> Option<Time> {
    let (x, y) = (outline(a), outline(b));
    // Both must have heard the same for a while, or chance decides.
    let least = 300.min(x.len().min(y.len()) * 2 / 3);
    if least < 100 {
        return None;
    }
    let sums = |v: &[f32]| {
        let mut s = vec![0f64; v.len() + 1];
        for (i, v) in v.iter().enumerate() {
            s[i + 1] = s[i] + (*v as f64).powi(2);
        }
        s
    };
    let (sx, sy) = (sums(&x), sums(&y));
    let first = 1 - x.len() as i64;
    let all = correlate(&x, &y);
    if stop() {
        return None;
    }
    // Likeness 0..1, and how far it is from chance: longer agreement counts for more.
    let rate = |i: usize| -> Option<(f64, f64)> {
        let s = first + i as i64;
        let (from, to) = ((-s).max(0) as usize, (y.len() as i64 - s).min(x.len() as i64) as usize);
        let at = |i: usize| (i as i64 + s) as usize;
        if to < from + least {
            return None;
        }
        let power = ((sx[to] - sx[from]) * (sy[at(to)] - sy[at(from)])).sqrt();
        let like = if power > 1e-3 { all[i] as f64 / power } else { 0.0 };
        Some((like, like * ((to - from) as f64).sqrt()))
    };
    let rates: Vec<(f64, f64)> = (0..all.len()).map(|i| rate(i).unwrap_or_default()).collect();
    let best = (0..rates.len()).max_by(|a, b| rates[*a].1.total_cmp(&rates[*b].1))?;
    let next = rates.iter().enumerate().filter(|(i, _)| i.abs_diff(best) > 50).map(|(_, r)| r.1).fold(0.0, f64::max);
    if rates[best].0 < 0.15 || rates[best].1 < 5.0 || rates[best].1 < next * 1.2 {
        return None;
    }
    let near = first + best as i64;
    Some(closer(a, b, near * PART as i64) * SAMPLE)
}

/// Settles the rest by the sound itself, where it is loudest. In samples.
fn closer(a: &[[i16; 2]], b: &[[i16; 2]], near: i64) -> i64 {
    const FEW: usize = 4;
    const LONG: usize = 48_000 * 6;
    const REACH: i64 = 720;
    let (from, to) = ((-near).max(0) + REACH, (b.len() as i64 - near).min(a.len() as i64) - REACH);
    if to - from < 48_000 {
        return near;
    }
    let (from, to) = (from as usize, to as usize);
    let long = LONG.min(to - from);
    let power = |i: usize| a[i..i + long].iter().step_by(37).map(|v| (v[0] as f64).powi(2)).sum::<f64>();
    let at = (from..=to - long).step_by(24_000).max_by(|x, y| power(*x).total_cmp(&power(*y))).unwrap_or(from);
    let thin = |v: &[[i16; 2]]| -> Vec<f32> {
        let v: Vec<f32> = v.chunks_exact(FEW).map(|c| c.iter().map(|s| s[0] as f32 + s[1] as f32).sum::<f32>() / 65_536.0).collect();
        v.windows(2).map(|w| w[1] - w[0]).collect()
    };
    let x = thin(&a[at..at + long]);
    let start = at as i64 + near - REACH;
    let y = thin(&b[start as usize..start as usize + long + 2 * REACH as usize]);
    let like = |s: usize| {
        let y = &y[s..s + x.len()];
        let (mut c, mut p) = (0f32, 1e-9f32);
        for (x, y) in x.iter().zip(y) {
            c += x * y;
            p += y * y;
        }
        // A microphone may be connected the other way round.
        c.abs() / p.sqrt()
    };
    let own = x.iter().map(|v| v * v).sum::<f32>().sqrt() + 1e-9;
    let best = (0..=2 * REACH as usize / FEW).map(|s| (s, like(s))).max_by(|a, b| a.1.total_cmp(&b.1));
    match best {
        Some((s, v)) if v / own > 0.1 => near - REACH + (s * FEW) as i64,
        _ => near,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Something like speech: bursts of noise of uneven length and loudness.
    fn talk(seconds: usize, seed: u32) -> Vec<f32> {
        let mut r = seed;
        let mut next = move || {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            r as f32 / u32::MAX as f32
        };
        let mut out = vec![];
        while out.len() < seconds * 48_000 {
            let (n, loud) = ((next() * 14_000.0) as usize + 2_000, (next() - 0.35).max(0.0));
            out.extend((0..n).map(|i| (next() - 0.5) * loud * (i as f32 / n as f32 * 3.14).sin()));
        }
        out
    }
    /// Heard from elsewhere: quieter or louder, with noise of its own.
    fn heard(v: &[f32], gain: f32, noise: f32, seed: u32) -> Vec<[i16; 2]> {
        let mut r = seed;
        v.iter()
            .map(|v| {
                r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = (r >> 8) as f32 / 16_777_216.0 - 0.5;
                [((v * gain + n * noise) * 32_000.0).clamp(-32_768.0, 32_767.0) as i16; 2]
            })
            .collect()
    }

    #[test]
    fn cameras_that_heard_the_same_are_lined_up() {
        let all = talk(40, 7);
        for (from, gain) in [(12_345usize, 0.2f32), (480_007, -0.9), (0, 0.5)] {
            let a = heard(&all[..30 * 48_000], 0.8, 0.02, 1);
            let b = heard(&all[from..], gain, 0.02, 2);
            // The second one started later, so the same moment is earlier in it.
            let s = shift(&a, &b, &|| false).unwrap() / SAMPLE;
            assert!((s + from as i64).abs() <= 8, "{s} for {from}");
            let back = shift(&b, &a, &|| false).unwrap() / SAMPLE;
            assert!((back - from as i64).abs() <= 8, "{back} for {from}");
        }
    }

    #[test]
    fn cameras_that_heard_something_else_are_not() {
        for i in 0..8 {
            let a = heard(&talk(30, 11 + i), 0.8, 0.01, 1);
            let b = heard(&talk(25, 99 + i), 0.8, 0.01, 2);
            assert_eq!(shift(&a, &b, &|| false), None);
        }
        let quiet = vec![[0i16; 2]; 480_000];
        assert_eq!(shift(&quiet, &quiet, &|| false), None);
        assert_eq!(shift(&[], &quiet, &|| false), None);
    }
}
