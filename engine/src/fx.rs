//! Sound effects made from scratch, so nothing has to be downloaded or licensed.

use crate::media::RATE;
use std::f32::consts::TAU;

pub const SOUNDS: &[&str] = &[
    "whoosh", "swipe", "pop", "click", "ding", "chime", "error", "riser", "boom", "heartbeat", "shutter", "typing", "glitch",
];

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Lets through what lies around a frequency.
#[derive(Default)]
struct Band {
    low: f32,
    band: f32,
}
impl Band {
    fn run(&mut self, x: f32, hz: f32, narrow: f32) -> f32 {
        let f = 2.0 * (std::f32::consts::PI * hz / RATE as f32).sin();
        self.low += f * self.band;
        let high = x - self.low - narrow * self.band;
        self.band += f * high;
        self.band
    }
}

/// Fades out by half every `half` seconds.
fn fade(t: f32, half: f32) -> f32 {
    if t < 0.0 { 0.0 } else { 0.5f32.powf(t / half) }
}

/// 48 kHz stereo samples, or nothing for an unknown name.
pub fn make(name: &str) -> Vec<[i16; 2]> {
    let seconds = match name {
        "whoosh" => 0.8,
        "swipe" => 0.3,
        "pop" => 0.15,
        "click" => 0.06,
        "ding" => 1.8,
        "chime" => 1.6,
        "error" => 0.6,
        "riser" => 2.5,
        "boom" => 2.0,
        "heartbeat" => 1.7,
        "shutter" => 0.25,
        "typing" => 1.6,
        "glitch" => 0.5,
        _ => return vec![],
    };
    let mut noise = Noise(0x9e37_79b9);
    let (mut b1, mut b2) = (Band::default(), Band::default());
    let mut phase = 0f32;
    let mut held = 0f32;
    let mut turn = |hz: f32| {
        phase = (phase + hz / RATE as f32).fract();
        (phase * TAU).sin()
    };
    let bell = |t: f32, hz: f32, half: f32| -> f32 {
        [(1.0, 1.0, 1.0), (2.0, 0.5, 0.6), (3.01, 0.3, 0.35), (5.4, 0.15, 0.15)]
            .iter()
            .map(|(k, a, h)| (t * hz * k * TAU).sin() * a * fade(t, half * h))
            .sum::<f32>()
            * (t * 800.0).clamp(0.0, 1.0)
    };
    // Moments of the key presses, unevenly spaced as a person would.
    let keys = [0.02, 0.17, 0.27, 0.45, 0.56, 0.7, 0.92, 1.01, 1.14, 1.35];
    let count = (seconds * RATE as f32) as usize;
    let mut out: Vec<[f32; 2]> = (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let x = t / seconds;
            let n = noise.next();
            let mono = |v: f32| [v, v];
            match name {
                "whoosh" | "swipe" => {
                    let up = (x * std::f32::consts::PI).sin();
                    let (low, high) = if name == "whoosh" { (250.0, 2400.0) } else { (900.0, 5200.0) };
                    let v = b1.run(n, low + (high - low) * up * up, 0.5) * up.powi(2);
                    [v * (1.0 - 0.7 * x), v * (0.3 + 0.7 * x)]
                }
                "pop" => mono(turn(380.0 + 900.0 * (x * 3.0).min(1.0)) * fade(t, 0.02) * (t * 900.0).min(1.0)),
                "click" => mono((b1.run(n, 3200.0, 0.4) + turn(2100.0) * 0.4) * fade(t, 0.004)),
                "ding" => mono(bell(t, 1318.5, 0.35)),
                "chime" => mono(bell(t, 784.0, 0.3) + if t > 0.14 { bell(t - 0.14, 1046.5, 0.3) } else { 0.0 }),
                "error" => {
                    let on = t < 0.2 || (0.26..0.55).contains(&t);
                    held += ((on as u8 as f32) - held) * 0.004;
                    mono(turn(if t < 0.23 { 196.0 } else { 147.0 }).clamp(-0.4, 0.4) * held)
                }
                "riser" => {
                    let v = b1.run(n, 300.0 + 5000.0 * x * x, 0.35) * 0.8 + turn(110.0 * 8f32.powf(x)) * 0.35;
                    mono(v * x * x * ((1.0 - x) * 60.0).min(1.0))
                }
                "boom" => mono(turn(34.0 + 70.0 * fade(t, 0.06)) * fade(t, 0.32) * (t * 400.0).min(1.0) + b1.run(n, 140.0, 0.8) * fade(t, 0.09)),
                "heartbeat" => {
                    let beat = |at: f32| fade(t - at, 0.045) * ((t - at) * 120.0).clamp(0.0, 1.0);
                    mono(turn(52.0) * (beat(0.02) + 0.7 * beat(0.3) + beat(0.9) + 0.7 * beat(1.18)))
                }
                "shutter" => {
                    let snap = |at: f32| fade(t - at, 0.008);
                    mono(b1.run(n, 2600.0, 0.5) * (snap(0.005) + 0.8 * snap(0.09)) + b2.run(n, 700.0, 0.5) * (0.6 * snap(0.02) + 0.5 * snap(0.1)))
                }
                "typing" => {
                    let k = keys.iter().enumerate().map(|(i, at)| fade(t - at, 0.006) * (0.7 + 0.3 * (i as f32 * 2.3).sin())).sum::<f32>();
                    mono((b1.run(n, 2300.0, 0.6) + b2.run(n, 420.0, 0.5) * 0.8) * k)
                }
                _ => {
                    // Glitch: steps of random pitch with gaps.
                    if i % (RATE as usize / 24) == 0 {
                        held = n;
                    }
                    let on = held.abs() > 0.25;
                    mono(if on { turn(200.0 + 2200.0 * held.abs()).signum() * 0.5 + n * 0.3 } else { 0.0 })
                }
            }
        })
        .collect();
    // Ends in silence and is about as loud as any other effect.
    let peak = out.iter().flatten().fold(1e-6f32, |a, v| a.max(v.abs()));
    let tail = (RATE as usize / 100).min(count);
    for (i, s) in out.iter_mut().enumerate() {
        let end = ((count - i) as f32 / tail as f32).min(1.0);
        s.iter_mut().for_each(|v| *v *= 0.7 / peak * end);
    }
    out.iter().map(|s| s.map(|v| (v * 32767.0) as i16)).collect()
}

/// The samples as a WAV file.
pub fn wav(samples: &[[i16; 2]]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 4;
    let mut out = crate::record::header(RATE, 2, bytes);
    out.extend_from_slice(bytemuck::cast_slice(samples));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_are_audible_distinct_and_end_quietly() {
        let mut seen = std::collections::HashSet::new();
        for name in SOUNDS {
            let s = make(name);
            assert!(s.len() > 2_000, "{name}");
            let power = s.iter().map(|v| (v[0] as f64 / 32768.0).powi(2)).sum::<f64>() / s.len() as f64;
            assert!(power.sqrt() > 0.02, "{name} is too quiet: {}", power.sqrt());
            assert!(s.iter().flatten().all(|v| v.abs() < 24_000), "{name}");
            assert!(s.last().unwrap()[0].abs() < 200, "{name}");
            assert!(seen.insert(s), "{name}");
        }
        assert!(make("../x").is_empty());
    }
}
