//! Background music composed here, so nothing has to be downloaded or licensed.
//! Every tune is a loop of eight bars in layers, arranged to the length that is asked for.

use crate::media::RATE;
use std::f32::consts::TAU;

const R: f32 = RATE as f32;
const BARS: usize = 8;

struct Tune {
    name: &'static str,
    /// Beats a minute.
    bpm: f32,
    /// Half steps from middle C to the key.
    key: i32,
    /// One chord a bar: root and the notes above it.
    chords: [(i32, [i32; 4]); BARS],
    pad: f32,
    /// What plays the melody: 0 bell, 1 plucked string, 2 electric piano, 3 soft square.
    voice: usize,
    /// Which chord note plays on each sixteenth; 9 is a rest.
    line: [i32; 16],
    bass: &'static str,
    kick: &'static str,
    snare: &'static str,
    hat: &'static str,
    /// Delays every second sixteenth, as a part of it.
    swing: f32,
}

const MAJ: [i32; 4] = [0, 4, 7, 11];
const MIN: [i32; 4] = [0, 3, 7, 10];
const ADD: [i32; 4] = [0, 4, 7, 14];
const SUS: [i32; 4] = [0, 5, 7, 12];
const SEV: [i32; 4] = [0, 4, 7, 10];

/// Sixteenths of a bar: x = hit, o = softer hit.
const TUNES: &[Tune] = &[
    Tune {
        name: "sunrise", bpm: 84.0, key: 2, chords: [(0, ADD), (-3, MIN), (5, MAJ), (-5, SUS), (0, ADD), (4, MIN), (5, MAJ), (-5, SEV)],
        pad: 0.8, voice: 0, line: [0, 2, 1, 3, 2, 9, 1, 9, 0, 2, 3, 2, 1, 9, 9, 9],
        bass: "x.......x.......", kick: "", snare: "", hat: "....o.......o...", swing: 0.0,
    },
    Tune {
        name: "sidewalk", bpm: 78.0, key: -2, chords: [(2, MIN), (-5, SEV), (0, MAJ), (-3, MIN), (2, MIN), (-5, SEV), (4, MIN), (-3, SEV)],
        pad: 0.35, voice: 2, line: [0, 9, 2, 3, 9, 1, 9, 2, 0, 9, 3, 9, 2, 1, 9, 9],
        bass: "x.....o.x..o....", kick: "x.....o.x.o.....", snare: "....x.......x...", hat: "o.o.o.o.o.o.o.oo", swing: 0.32,
    },
    Tune {
        name: "neon", bpm: 104.0, key: -3, chords: [(-3, MIN), (5, MAJ), (0, MAJ), (-5, ADD), (-3, MIN), (5, MAJ), (2, MIN), (4, SEV)],
        pad: 0.6, voice: 3, line: [0, 1, 2, 3, 2, 1, 2, 1, 0, 1, 2, 3, 2, 3, 2, 1],
        bass: "x.x.x.x.x.x.x.x.", kick: "x...x...x...x...", snare: "....x.......x...", hat: "..o...o...o...o.", swing: 0.0,
    },
    Tune {
        name: "holiday", bpm: 118.0, key: 0, chords: [(0, ADD), (-5, MAJ), (-3, MIN), (5, ADD), (0, ADD), (-5, MAJ), (5, ADD), (-5, SEV)],
        pad: 0.3, voice: 1, line: [0, 9, 2, 1, 9, 2, 3, 9, 2, 9, 1, 2, 9, 1, 0, 9],
        bass: "x...o.x.x...o.x.", kick: "x...x...x...x...", snare: "....x.......x..o", hat: "o.x.o.x.o.x.o.x.", swing: 0.0,
    },
    Tune {
        name: "drift", bpm: 66.0, key: 5, chords: [(0, MAJ), (0, SUS), (-3, MIN), (-3, MIN), (5, MAJ), (5, ADD), (-5, SUS), (-5, SEV)],
        pad: 1.0, voice: 0, line: [3, 9, 9, 9, 2, 9, 9, 9, 1, 9, 9, 2, 9, 9, 9, 9],
        bass: "x...............", kick: "", snare: "", hat: "", swing: 0.0,
    },
    Tune {
        name: "runway", bpm: 124.0, key: -5, chords: [(-3, MIN), (-3, MIN), (5, MAJ), (5, MAJ), (0, ADD), (0, ADD), (-5, MAJ), (4, MIN)],
        pad: 0.45, voice: 3, line: [0, 9, 0, 2, 9, 1, 9, 0, 3, 9, 2, 9, 1, 9, 2, 9],
        bass: "..x...x...x...x.", kick: "x...x...x...x...", snare: "....x.......x...", hat: "..x...x...x...xo", swing: 0.0,
    },
    Tune {
        name: "suspense", bpm: 90.0, key: -7, chords: [(-3, MIN), (-3, MIN), (-4, MAJ), (-4, MAJ), (-3, MIN), (2, MIN), (-4, MAJ), (4, SEV)],
        pad: 0.9, voice: 1, line: [0, 0, 1, 0, 2, 0, 1, 0, 0, 0, 1, 0, 3, 0, 2, 1],
        bass: "x.....x...x.....", kick: "x.........x.....", snare: "", hat: "o.o.o.o.o.o.o.o.", swing: 0.0,
    },
    Tune {
        name: "tiptoe", bpm: 108.0, key: 4, chords: [(0, SEV), (5, SEV), (0, SEV), (-3, SEV), (2, MIN), (-5, SEV), (0, SEV), (-5, SEV)],
        pad: 0.0, voice: 1, line: [0, 9, 1, 9, 2, 9, 1, 3, 9, 9, 2, 9, 1, 9, 0, 9],
        bass: "x...x...x...x...", kick: "x.......x.......", snare: "....o.......o...", hat: "..o...o...o...o.", swing: 0.3,
    },
];

pub fn names() -> Vec<&'static str> {
    TUNES.iter().map(|t| t.name).collect()
}

fn hz(note: i32) -> f32 {
    261.63 * 2f32.powf(note as f32 / 12.0)
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// A layer of the loop. What sounds on past its end goes on at the beginning.
struct Layer(Vec<[f32; 2]>);
impl Layer {
    fn note(&mut self, at: f32, seconds: f32, side: f32, mut sound: impl FnMut(f32) -> f32) {
        let (from, n) = ((at * R) as usize, self.0.len());
        for i in 0..((seconds * R) as usize).min(n) {
            let v = sound(i as f32 / R);
            let o = &mut self.0[(from + i) % n];
            o[0] += v * (1.0 - side.max(0.0) * 0.6);
            o[1] += v * (1.0 + side.min(0.0) * 0.6);
        }
    }
    /// Repeats softly, a little later on the other side.
    fn echo(&mut self, seconds: f32, amount: f32) {
        let (n, d) = (self.0.len(), (seconds * R) as usize);
        let dry = self.0.clone();
        for k in 1..4 {
            let g = amount.powi(k as i32);
            for (i, o) in self.0.iter_mut().enumerate() {
                let s = dry[(i + n * 4 - d * k) % n];
                let (a, b) = if k % 2 == 1 { (s[1], s[0]) } else { (s[0], s[1]) };
                o[0] += a * g;
                o[1] += b * g;
            }
        }
    }
}

/// 48 kHz stereo music that ends after `seconds`, or nothing for an unknown name.
pub fn make(name: &str, seconds: f32) -> Vec<[i16; 2]> {
    let Some(t) = TUNES.iter().find(|t| t.name == name) else { return vec![] };
    // A little faster or slower, so that whole bars fill the time.
    let usual = 240.0 / t.bpm;
    let count = (seconds / usual).round().max(2.0);
    let bar = (seconds / count).clamp(usual * 0.8, usual * 1.25);
    let step = bar / 16.0;
    let size = (bar * BARS as f32 * R) as usize;
    let mut layers: Vec<Layer> = (0..4).map(|_| Layer(vec![[0.0; 2]; size])).collect();
    let mut noise = Noise(0x2545_f491);
    let when = |b: usize, s: usize| b as f32 * bar + (s as f32 + if s % 2 == 1 { t.swing } else { 0.0 }) * step;
    let hit = |p: &str, s: usize| match p.as_bytes().get(s) {
        Some(b'x') => 1.0,
        Some(b'o') => 0.5,
        _ => 0.0,
    };
    for (b, (root, chord)) in t.chords.iter().enumerate() {
        let root = t.key + root;
        if t.pad > 0.0 {
            for (i, n) in chord.iter().enumerate() {
                let f = hz(root + n - if i == 0 { 12 } else { 0 });
                let side = [0.0, -0.7, 0.7, 0.3][i];
                layers[0].note(when(b, 0), bar * 1.35, side, |x| {
                    let env = (x / (bar * 0.3)).min(1.0) * ((bar * 1.35 - x) / (bar * 0.35)).clamp(0.0, 1.0);
                    let wave = |d: f32| {
                        let p = x * f * d * TAU;
                        p.sin() + 0.35 * (p * 2.0).sin() + 0.16 * (p * 3.0).sin()
                    };
                    (wave(1.0) + wave(1.004)) * env * 0.045 * t.pad
                });
            }
        }
        for (s, pick) in t.line.iter().enumerate().filter(|(_, p)| **p != 9) {
            // The answer in every second bar climbs, so that it does not repeat too soon.
            let n = chord[(*pick as usize + if b % 4 == 3 { 1 } else { 0 }) % 4];
            let f = hz(root + n + 12 - if root + n > 14 { 12 } else { 0 });
            let loud = if s % 4 == 0 { 1.0 } else { 0.75 };
            let side = if s % 4 < 2 { -0.4 } else { 0.4 };
            layers[1].note(when(b, s), 1.6, side, |x| {
                let up = (x * 400.0).min(1.0) * ((1.6 - x) * 20.0).min(1.0) * loud * 0.13;
                let p = x * f * TAU;
                up * match t.voice {
                    0 => p.sin() * (-x * 3.0).exp() + 0.4 * (p * 3.0).sin() * (-x * 7.0).exp() + 0.2 * (p * 5.4).sin() * (-x * 14.0).exp(),
                    1 => (1..7).map(|k| (p * k as f32).sin() / k as f32 * (-x * (3.5 + k as f32 * 2.5)).exp()).sum::<f32>() * 1.3,
                    2 => (p + 1.4 * (-x * 6.0).exp() * (p * 2.0).sin()).sin() * (-x * 2.6).exp() * (1.0 + 0.15 * (x * 30.0).sin()),
                    _ => (p.sin() + (p * 3.0).sin() / 3.0 + (p * 5.0).sin() / 8.0) * (-x * 6.0).exp() * 0.9,
                }
            });
        }
        for s in 0..16 {
            let g = hit(t.bass, s);
            if g > 0.0 {
                let f = hz(root - 24 + if g < 1.0 { chord[2] } else { 0 });
                let long = (step * 3.5).max(if t.bass.matches(['x', 'o']).count() < 3 { bar * 0.45 } else { 0.0 });
                layers[2].note(when(b, s), long, 0.0, |x| {
                    let p = x * f * TAU;
                    let env = (x * 150.0).min(1.0) * ((long - x) * 25.0).min(1.0) * (-x * 1.6).exp();
                    (p.sin() + 0.45 * (p * 2.0).sin() + 0.18 * (p * 3.0).sin()) * env * 0.24 * (0.5 + g / 2.0)
                });
            }
            let g = hit(t.kick, s);
            if g > 0.0 {
                layers[3].note(when(b, s), 0.35, 0.0, |x| ((48.0 * x - 5.5 * (-x * 28.0).exp()) * TAU).sin() * (-x * 11.0).exp() * (x * 900.0).min(1.0) * 0.5 * g);
            }
            let g = hit(t.snare, s);
            if g > 0.0 {
                let mut low = 0.0;
                layers[3].note(when(b, s), 0.25, 0.1, |x| {
                    let n = noise.next();
                    low += (n - low) * 0.35;
                    ((n - low) * 0.7 * (-x * 20.0).exp() + (x * 190.0 * TAU).sin() * (-x * 26.0).exp() * 0.8) * 0.26 * g
                });
            }
            let g = hit(t.hat, s);
            if g > 0.0 {
                let mut low = 0.0;
                layers[3].note(when(b, s), 0.07, -0.35, |x| {
                    let n = noise.next();
                    low += (n - low) * 0.75;
                    (n - low) * (-x * 70.0).exp() * 0.28 * g
                });
            }
        }
    }
    layers[1].echo(step * 3.0, 0.38);

    // Whole bars, then a last chord that dies away.
    let bars = count as usize - 1;
    let gain = |layer: usize, b: usize| -> f32 {
        let intro = if bars >= 12 { 4 } else if bars >= 6 { 2 } else { 0 };
        let rest = bars >= 28 && (b / 4) % 7 == 5;
        match layer {
            0 | 1 => 1.0,
            _ if b < intro || rest => 0.0,
            _ => 1.0,
        }
    };
    let per_bar = size as f32 / BARS as f32;
    let total = (seconds as f64 * RATE as f64) as usize;
    let peak = {
        let sum = |i: usize| (0..2).map(|c| layers.iter().map(|l| l.0[i][c]).sum::<f32>().abs()).fold(0.0, f32::max);
        (0..size).map(sum).fold(1e-6, f32::max)
    };
    let mut now = [0f32; 4];
    (0..total)
        .map(|i| {
            let b = (i as f32 / per_bar) as usize;
            let end = b >= bars;
            let x = i as f32 / per_bar - bars as f32;
            let mut out = [0f32; 2];
            for (k, l) in layers.iter().enumerate() {
                let want = if end { [1.0, 0.0, 0.0, 0.0][k] } else { gain(k, b) };
                now[k] = if i == 0 { want } else { now[k] + (want - now[k]) * 0.0006 };
                // The last bar returns to the first chord.
                let at = if end { (x.max(0.0) * per_bar) as usize } else { i } % size;
                for c in 0..2 {
                    out[c] += l.0[at][c] * now[k];
                }
            }
            let fade = if end { (1.0 - x).clamp(0.0, 1.0).powi(2) } else { 1.0 } * (i as f32 / 400.0).min(1.0) * ((total - i) as f32 / 12_000.0).min(1.0);
            out.map(|v| (v / peak * 0.72 * fade * 32767.0) as i16)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunes_fit_the_length_and_end_quietly() {
        let mut seen = std::collections::HashSet::new();
        for t in TUNES {
            assert!([t.bass, t.kick, t.snare, t.hat].iter().all(|p| p.is_empty() || p.len() == 16), "{}", t.name);
            for want in [5.0, 31.0, 95.0] {
                let s = make(t.name, want);
                let long = s.len() as f32 / R;
                let bar = 240.0 / t.bpm;
                assert!((long - want).abs() < 0.001, "{} {long} for {want}", t.name);
                assert!(s.last().unwrap()[0].abs() < 60 && s[0][0].abs() < 60, "{}", t.name);
                // Heard all the way, never clipped, no jumps where the loop meets.
                for (i, c) in s[..s.len() - (bar * 1.25 * R) as usize].chunks(R as usize * 2).enumerate() {
                    let level = (c.iter().map(|v| (v[0] as f32).powi(2)).sum::<f32>() / c.len() as f32).sqrt();
                    assert!(level > 250.0, "{} is silent at {} s: {level}", t.name, i * 2);
                }
                assert!(s.iter().flatten().all(|v| v.unsigned_abs() < 24_500), "{}", t.name);
            }
            assert!(seen.insert(make(t.name, 12.0)), "{}", t.name);
        }
        assert!(make("../x", 10.0).is_empty());
    }
}
