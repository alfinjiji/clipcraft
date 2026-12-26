//! Sound effects made from scratch, so nothing has to be downloaded or licensed.

use crate::media::RATE;
use std::f32::consts::TAU;

pub const SOUNDS: &[&str] = &[
    "whoosh", "swipe", "pop", "click", "ding", "chime", "error", "riser", "boom", "heartbeat", "shutter", "typing", "glitch",
    "success", "fail", "coin", "laser", "buzzer", "scratch", "drumroll", "applause", "thunder", "rain", "wind", "tick", "siren", "splash",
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
        "success" => 1.5,
        "fail" => 1.6,
        "coin" => 0.9,
        "laser" => 0.4,
        "buzzer" => 0.9,
        "scratch" => 0.7,
        "drumroll" => 2.6,
        "applause" => 4.0,
        "thunder" => 4.0,
        "rain" => 6.0,
        "wind" => 6.0,
        "tick" => 4.0,
        "siren" => 3.0,
        "splash" => 1.2,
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
    // For what many small things make together, scattered by chance.
    let mut chance = Noise(0x1234_5678);
    let mut drops: Vec<(usize, f32, f32)> = vec![];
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
                "success" => {
                    let note = |at: f32, hz: f32| if t > at { bell(t - at, hz, 0.28) } else { 0.0 };
                    mono(note(0.0, 523.3) + note(0.1, 659.3) + note(0.2, 784.0) + note(0.3, 1046.5))
                }
                "fail" => {
                    // Four falling notes of a sad horn, the last one wobbling.
                    let step = ((t / 0.3) as usize).min(3);
                    let hz = [233.1, 220.0, 207.7, 196.0][step] * (1.0 + if step == 3 { 0.02 * (t * 34.0).sin() } else { 0.0 });
                    let inside = if step == 3 { fade(t - 0.9, 0.25) } else { 1.0 - (t % 0.3 / 0.3).powi(6) };
                    let v = (turn(hz) * 3.0).tanh();
                    held += (v - held) * 0.12;
                    mono(held * inside)
                }
                "coin" => mono(turn(if t < 0.08 { 987.8 } else { 1318.5 }).signum() * 0.5 * if t < 0.08 { 1.0 } else { fade(t - 0.08, 0.16) }),
                "laser" => mono(turn(180.0 + 2600.0 * fade(t, 0.055)) * fade(t, 0.12)),
                "buzzer" => {
                    let v = turn(118.0).signum() * 0.6 + (t * 121.0 * TAU).sin().signum() * 0.4;
                    held += (v - held) * 0.25;
                    mono(held * (t * 200.0).min(1.0) * ((seconds - t) * 60.0).min(1.0))
                }
                "scratch" => {
                    // A hand moves the record forth and back.
                    let hand = (x * TAU * 1.5).sin();
                    mono((b1.run(n, 500.0 + 2600.0 * hand.abs(), 0.25) + turn(260.0 + 900.0 * hand.abs()) * 0.3) * hand.abs().powf(0.7) * (1.0 - x * 0.4))
                }
                "drumroll" => {
                    // Strokes until the last one, which is a crash.
                    let end = 2.0;
                    if t < end {
                        let stroke = (t * 21.0).fract() / 21.0;
                        let swell = 0.35 + 0.65 * (t / end).powi(2);
                        mono((b1.run(n, 1900.0, 0.7) + turn(185.0) * 0.6) * fade(stroke, 0.018) * swell)
                    } else {
                        mono(b1.run(n, 1900.0, 0.7) * fade(t - end, 0.03) * 1.4 + b2.run(n, 6800.0, 0.6) * fade(t - end, 0.14))
                    }
                }
                "applause" | "rain" => {
                    // Hands, or drops on leaves: hundreds of short sounds a second.
                    let clap = name == "applause";
                    let often = if clap { 160.0 * (x * 12.0).min(1.0) * ((1.0 - x) * 2.2).min(1.0) } else { 420.0 };
                    if chance.next().abs() < often / RATE as f32 {
                        drops.push((i, chance.next(), chance.next().abs()));
                    }
                    drops.retain(|d| i - d.0 < RATE as usize / if clap { 25 } else { 90 });
                    let sum = drops.iter().fold([0f32; 2], |s, (at, side, loud)| {
                        let v = fade((i - at) as f32 / RATE as f32, if clap { 0.005 } else { 0.0012 }) * (0.25 + loud);
                        [s[0] + v * (1.0 - side * 0.6), s[1] + v * (1.0 + side * 0.6)]
                    });
                    let (hz, wide) = if clap { (1300.0, 0.8) } else { (4200.0, 1.1) };
                    let edge = (x * 14.0).min(1.0) * ((1.0 - x) * 14.0).min(1.0);
                    [b1.run(n, hz, wide) * sum[0] * edge, b2.run(chance.next(), hz * 1.07, wide) * sum[1] * edge + n * 0.03 * edge * (!clap) as u8 as f32]
                }
                "thunder" => {
                    // A crack, then rolling.
                    let roll = 0.55 + 0.45 * (t * 5.1 + (t * 2.3).sin() * 2.0).sin();
                    let low = b1.run(n, 75.0, 0.5) * fade(t - 0.12, 0.75) * roll * ((t - 0.1) * 12.0).clamp(0.0, 1.0);
                    let crack = b2.run(n, 1500.0, 1.0) * (fade(t, 0.035) + 0.7 * fade(t - 0.09, 0.05));
                    [low * 3.0 + crack * 0.6, low * 2.6 + crack * 0.45]
                }
                "wind" => {
                    let gust = 0.5 + 0.3 * (t * 1.15).sin() + 0.2 * (t * 2.63 + 1.0).sin();
                    let edge = (x * 5.0).min(1.0) * ((1.0 - x) * 5.0).min(1.0);
                    [b1.run(n, 260.0 + 620.0 * gust, 0.22) * gust * edge, b2.run(chance.next(), 300.0 + 560.0 * gust, 0.22) * gust * edge]
                }
                "tick" => {
                    // A clock, twice a second.
                    let (beat, at) = ((t * 2.0) as usize, (t * 2.0).fract() / 2.0);
                    mono((b1.run(n, if beat % 2 == 0 { 3400.0 } else { 2500.0 }, 0.12) + n * 0.1) * fade(at, 0.012))
                }
                "siren" => {
                    let v = (turn(620.0 + 420.0 * (0.5 - 0.5 * (t * TAU / 1.5).cos())) * 2.0).tanh();
                    mono(v * (x * 20.0).min(1.0) * ((1.0 - x) * 8.0).min(1.0))
                }
                "splash" => {
                    let bubbles = (0..4).map(|k| k as f32 * 0.13 + 0.16).filter(|at| t > *at).map(|at| ((t - at) * (330.0 + 900.0 * (t - at) + at * 500.0) * TAU).sin() * fade(t - at, 0.03)).sum::<f32>();
                    mono(b1.run(n, 900.0 + 2400.0 * fade(t, 0.12), 0.8) * fade(t, 0.13) * (t * 60.0).min(1.0) + bubbles * 0.22)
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
