//! Voice changing, and finding where other sound plays so that music can make way.

use crate::media::{Pcm, RATE, SAMPLE};
use crate::model::*;
use crate::sound::{Bank, HOP};

type Sample = [i16; 2];
const R: f32 = RATE as f32;

/// Runs `src` through one of `VOICES`, handing the result on in pieces of the same total length.
pub fn change(name: &str, src: &[Sample], out: &mut dyn FnMut(&[Sample]) -> Result<(), String>) -> Result<(), String> {
    match name {
        "deep" => pitched(src, 0.76, out),
        "high" => pitched(src, 1.5, out),
        "giant" => pitched(src, 0.58, out),
        "tiny" => pitched(src, 1.9, out),
        _ => {
            let mut sides = [Side::new(name, 0), Side::new(name, 1)];
            let mut part = Vec::with_capacity(4096);
            for (i, c) in src.chunks(4096).enumerate() {
                part.clear();
                part.extend(c.iter().enumerate().map(|(k, s)| {
                    let n = i * 4096 + k;
                    [0, 1].map(|ch| (sides[ch].next(s[ch] as f32 / 32768.0, n) * 32768.0).round().clamp(-32768.0, 32767.0) as i16)
                }));
                out(&part)?;
            }
            Ok(())
        }
    }
}

/// Plays short pieces at another speed, laid out so that the whole keeps its length. Each
/// piece moves to where it continues the one before.
fn pitched(src: &[Sample], rate: f64, out: &mut dyn FnMut(&[Sample]) -> Result<(), String>) -> Result<(), String> {
    const REACH: i64 = 480;
    let at = |x: f64, ch: usize| -> f32 {
        let i = x.floor();
        let get = |i: i64| usize::try_from(i).ok().and_then(|i| src.get(i)).map_or(0.0, |s| s[ch] as f32);
        let (a, b) = (get(i as i64), get(i as i64 + 1));
        a + (b - a) * (x - i) as f32
    };
    let mono = |i: i64| usize::try_from(i).ok().and_then(|i| src.get(i)).map_or(0.0, |s| s[0] as f32 + s[1] as f32);
    let mut last = 0f64;
    let mut part = vec![[0i16; 2]; HOP as usize];
    let mut want = [0f32; HOP as usize];
    for k in 0..(src.len() as i64).div_euclid(HOP) + 1 {
        // Where the next piece would start, and the best place near it.
        let centre = (k + 1) * HOP;
        (0..HOP).for_each(|n| want[n as usize] = mono((last + n as f64 * rate) as i64));
        let score = |s: i64, step: usize| {
            let (mut dot, mut power) = (0f32, 1f32);
            for n in (0..HOP).step_by(step) {
                let v = mono(centre + s + ((n - HOP) as f64 * rate) as i64);
                dot += v * want[n as usize];
                power += v * v;
            }
            dot / power.sqrt()
        };
        let best = |range: &mut dyn Iterator<Item = i64>, step| range.map(|s| (score(s, step), s)).fold((f32::MIN, 0), |a, b| if b.0 > a.0 { b } else { a }).1;
        let rough = best(&mut (-REACH..=REACH).step_by(8), 8);
        let next = (centre + best(&mut (rough - 7..=rough + 7), 4)) as f64;
        for (n, o) in part.iter_mut().enumerate() {
            let w = 0.5 - 0.5 * (n as f32 / HOP as f32 * std::f32::consts::PI).cos();
            *o = [0, 1].map(|ch| (at(last + n as f64 * rate, ch) * (1.0 - w) + at(next + (n as f64 - HOP as f64) * rate, ch) * w) as i16);
        }
        out(&part[..part.len().min(src.len() - (k * HOP) as usize)])?;
        last = next;
    }
    Ok(())
}

struct Delay {
    line: Vec<f32>,
    at: usize,
}
impl Delay {
    fn new(seconds: f32) -> Delay {
        Delay { line: vec![0.0; (seconds * R) as usize], at: 0 }
    }
    /// Stores `x` and returns what went in `ago` seconds before.
    fn read(&mut self, x: f32, ago: f32) -> f32 {
        self.line[self.at] = x;
        let n = self.line.len();
        let back = (ago * R).clamp(1.0, (n - 2) as f32);
        let whole = back as usize;
        let (a, b) = (self.line[(self.at + n - whole) % n], self.line[(self.at + n - whole - 1) % n]);
        self.at = (self.at + 1) % n;
        a + (b - a) * (back - whole as f32)
    }
    /// Returns what went in a while ago and stores `f` of it.
    fn swap(&mut self, f: impl FnOnce(f32) -> f32) -> f32 {
        let old = self.line[self.at];
        self.line[self.at] = f(old);
        self.at = (self.at + 1) % self.line.len();
        old
    }
}

trait Soft {
    fn tanh_above(self, from: f32) -> f32;
}
impl Soft for f32 {
    /// Bends towards 1 above `from` instead of clipping.
    fn tanh_above(self, from: f32) -> f32 {
        let a = self.abs();
        if a <= from { self } else { self.signum() * (from + (1.0 - from) * ((a - from) / (1.0 - from)).tanh()) }
    }
}

/// One channel of an effect with a memory.
struct Side {
    kind: &'static str,
    /// 0 left, 1 right.
    side: f32,
    delays: Vec<Delay>,
    low: [f32; 6],
    /// How loud it has been lately.
    level: f32,
}
impl Side {
    fn new(kind: &str, ch: usize) -> Side {
        let kind = VOICES.iter().find(|v| **v == kind).copied().unwrap_or("none");
        // The sides differ a little, which sounds wide.
        let wide = ch as f32 * 0.0007;
        let delays: &[f32] = match kind {
            "hall" => &[0.0371, 0.0411, 0.0437, 0.0297, 0.005, 0.0017],
            "echo" => &[0.32],
            "robot" => &[0.0083],
            "choir" => &[0.06, 0.06, 0.06, 0.06],
            "underwater" => &[0.03],
            _ => &[],
        };
        Side { kind, side: ch as f32, delays: delays.iter().map(|d| Delay::new(d + wide * (kind == "hall") as u8 as f32)).collect(), low: [0.0; 6], level: 0.0 }
    }
    fn next(&mut self, x: f32, n: usize) -> f32 {
        let d = &mut self.delays;
        match self.kind {
            "echo" => x * 0.85 + d[0].swap(|old| x + old * 0.42) * 0.42,
            "hall" => {
                let mut sum = 0.0;
                for (c, low) in d[..4].iter_mut().zip(&mut self.low) {
                    sum += c.swap(|old| {
                        *low += (old - *low) * 0.45; // Walls swallow treble.
                        x + *low * 0.84
                    }) / 4.0;
                }
                for a in &mut d[4..] {
                    let input = sum;
                    let mut old = 0.0;
                    a.swap(|o| {
                        old = o;
                        input + o * 0.6
                    });
                    sum = old - 0.6 * (input + old * 0.6);
                }
                x * 0.75 + sum * 0.7
            }
            "robot" => {
                let buzz = (n as f32 / R * 55.0).fract() * 2.0 - 1.0;
                let y = d[0].swap(|old| x + old * 0.62);
                (y * 0.5 + x * buzz * 0.9) * 0.9
            }
            "clear" => {
                // Without rumble, with more of what makes consonants, and quiet words lifted.
                let part = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / R).exp();
                self.low[0] += (x - self.low[0]) * part(75.0);
                let y = x - self.low[0];
                self.low[1] += (y - self.low[1]) * part(75.0);
                let y = y - self.low[1];
                self.low[2] += (y - self.low[2]) * part(260.0);
                self.low[3] += (y - self.low[3]) * part(2500.0);
                let y = y - self.low[2] * 0.25 + (y - self.low[3]) * 0.55;
                let loud = y.abs();
                self.level += (loud - self.level) * if loud > self.level { part(60.0) } else { part(1.6) };
                // Three to one above a whisper; silence is not lifted.
                let gain = (0.16 / self.level.max(0.16)).powf(0.67) * 1.9;
                let gate = (self.level / 0.006).min(1.0);
                (y * (1.0 + (gain - 1.0) * gate)).clamp(-4.0, 4.0).tanh_above(0.8)
            }
            "alien" => {
                let t = n as f32 / R;
                let ring = (t * (90.0 + 40.0 * (t * 0.7 * std::f32::consts::TAU).sin()) * std::f32::consts::TAU).sin();
                (x * ring * 1.3 + x * 0.25).clamp(-1.0, 1.0)
            }
            "megaphone" => {
                let mut y = x;
                for l in &mut self.low[..2] {
                    *l += (y - *l) * (1.0 - (-std::f32::consts::TAU * 600.0 / R).exp());
                    y -= *l;
                }
                self.low[2] += (y - self.low[2]) * (1.0 - (-std::f32::consts::TAU * 4500.0 / R).exp());
                (self.low[2] * 14.0).clamp(-0.55, 0.7) * 0.6
            }
            "underwater" => {
                let mut y = d[0].read(x, 0.012 + 0.008 * (n as f32 / R * 0.9 * std::f32::consts::TAU).sin());
                for l in &mut self.low[..3] {
                    *l += (y - *l) * (1.0 - (-std::f32::consts::TAU * 520.0 / R).exp());
                    y = *l;
                }
                y * 1.4
            }
            "choir" => {
                let t = n as f32 / R;
                let mut sum = x * 0.5;
                for (i, d) in d.iter_mut().enumerate() {
                    let i = i as f32;
                    let sway = (t * (0.31 + 0.17 * i) * std::f32::consts::TAU + i * 1.7 + self.side * 1.1).sin();
                    sum += d.read(x, 0.018 + 0.009 * i + 0.0045 * sway) * 0.42;
                }
                sum * 0.8
            }
            "telephone" => {
                // Two steps against bass, two against treble, then a small tired speaker.
                let mut y = x;
                for l in &mut self.low[..2] {
                    *l += (y - *l) * (1.0 - (-std::f32::consts::TAU * 420.0 / R).exp());
                    y -= *l;
                }
                for l in &mut self.low[2..5] {
                    *l += (y - *l) * (1.0 - (-std::f32::consts::TAU * 3000.0 / R).exp());
                    y = *l;
                }
                (y * 5.0).tanh() * 0.45
            }
            _ => x,
        }
    }
}

/// Volume keyframes that lower `c` wherever anything else is heard. None if nothing is.
pub fn make_way(p: &Project, bank: &Bank, c: &Clip, stop: &dyn Fn() -> bool) -> Option<Vec<Key>> {
    const PART: Time = FLICKS / 20;
    const LOW: f32 = 0.22;
    let mut others = p.clone();
    others.tracks.iter_mut().for_each(|t| t.clips.retain(|o| o.id != c.id));
    let mut block = vec![0f32; (PART / SAMPLE) as usize * 2];
    let loud: Vec<f32> = (0..c.duration / PART)
        .map_while(|i| {
            crate::audio::mix(&others, bank, (c.start + i * PART) / SAMPLE, &mut block);
            (!stop()).then(|| (block.iter().map(|v| v * v).sum::<f32>() / block.len() as f32).sqrt())
        })
        .collect();
    let mut sorted = loud.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = (sorted.get(sorted.len() * 95 / 100)? * 0.12).max(0.004);
    // Stretches of sound; short pauses between words do not bring the music back.
    let mut spans: Vec<(Time, Time)> = vec![];
    for (i, _) in loud.iter().enumerate().filter(|(_, v)| **v > floor) {
        let (from, to) = (i as Time * PART, (i as Time + 1) * PART);
        match spans.last_mut() {
            Some(s) if from - s.1 < FLICKS * 6 / 5 => s.1 = to,
            _ => spans.push((from, to)),
        }
    }
    spans.retain(|s| s.1 - s.0 > PART * 2);
    if spans.is_empty() {
        return None;
    }
    let (full, low) = (c.props.volume, c.props.volume * LOW);
    let mut keys: Vec<Key> = vec![];
    for (from, to) in spans.into_iter().take(400) {
        for (t, v) in [(from - FLICKS * 3 / 10, full), (from, low), (to + FLICKS / 5, low), (to + FLICKS * 4 / 5, full)] {
            let t = t.clamp(0, c.duration);
            match keys.last() {
                Some(l) if t <= l.t => {
                    // Already low, or nothing comes before.
                    let l = keys.last_mut().unwrap();
                    l.v = if t == 0 || t == c.duration { v.min(l.v) } else { v };
                }
                _ => keys.push(Key::new(t, v)),
            }
        }
    }
    Some(keys)
}

/// A changed copy of `pcm`, written to `to` unless it exists.
pub fn cache(name: &str, pcm: &Pcm, to: &std::path::Path) -> Result<(), String> {
    use std::io::Write;
    let e = |e: std::io::Error| format!("cannot write the cache: {e}");
    if to.exists() {
        return Ok(());
    }
    let tmp = to.with_extension("tmp");
    let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(e)?);
    change(name, pcm.samples(), &mut |s| out.write_all(bytemuck::cast_slice(s)).map_err(e))?;
    out.into_inner().map_err(|x| x.to_string())?.sync_all().map_err(e)?;
    std::fs::rename(&tmp, to).map_err(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn run(name: &str, src: &[Sample]) -> Vec<Sample> {
        let mut v = vec![];
        change(name, src, &mut |s| {
            v.extend_from_slice(s);
            Ok(())
        })
        .unwrap();
        v
    }
    fn tone(f: f32, seconds: f32) -> Vec<Sample> {
        (0..(R * seconds) as usize).map(|i| [((i as f32 / R * f * std::f32::consts::TAU).sin() * 9000.0) as i16; 2]).collect()
    }
    fn level(s: &[Sample]) -> f32 {
        (s.iter().map(|s| (s[0] as f32).powi(2)).sum::<f32>() / s.len() as f32).sqrt()
    }

    #[test]
    fn voices_change_the_sound_and_keep_its_length() {
        let src = tone(220.0, 2.0);
        for name in &VOICES[1..] {
            for n in [0, 1, 959, 960, 961, src.len()] {
                assert_eq!(run(name, &src[..n]).len(), n, "{name} {n}");
            }
            let out = run(name, &src);
            assert!(out != src, "{name}");
            assert!((1000.0..15000.0).contains(&level(&out[10_000..])), "{name} {}", level(&out));
        }
        for (name, want) in [("deep", 167.2), ("high", 330.0)] {
            let out = run(name, &src);
            let up = out.windows(2).filter(|w| w[0][0] < 0 && w[1][0] >= 0).count() as f32 / 2.0;
            assert!((up - want).abs() < 4.0, "{name} {up}");
            for c in out[2000..90_000].chunks_exact(960) {
                assert!((5500.0..7000.0).contains(&level(c)), "{name} wavers: {}", level(c));
            }
        }
        // An echo repeats; a hall dies away.
        let mut click = vec![[0i16; 2]; 96_000];
        click[..400].fill([12_000; 2]);
        let e = run("echo", &click);
        assert!(level(&e[15_360..15_700]) > 3000.0 && level(&e[8_000..9_000]) < 10.0);
        let h = run("hall", &click);
        assert!(level(&h[5_000..20_000]) > 20.0 && level(&h[80_000..]) < level(&h[5_000..20_000]) / 10.0);
        // Clear speech has no rumble, and quiet words come closer to loud ones.
        let c = |f, a: f32| level(&run("clear", &tone(f, 1.5).iter().map(|s| s.map(|v| (v as f32 * a) as i16)).collect::<Vec<_>>())[40_000..]);
        assert!(c(40.0, 1.0) < c(500.0, 1.0) / 2.5);
        assert!(c(500.0, 3.0) / c(500.0, 0.3) < 6.5, "{} {}", c(500.0, 3.0), c(500.0, 0.3));
        // A telephone has neither bass nor treble.
        let t = |f| level(&run("telephone", &tone(f, 0.5))[5000..]);
        assert!(t(60.0) < t(1000.0) / 4.0 && t(12_000.0) < t(1000.0) / 4.0);
    }

    #[test]
    fn music_makes_way_for_speech() {
        use crate::edit::{Edit, Editor};
        let mut e = Editor::new(Project::new("t", 64, 64, 30));
        let mut bank = Bank::default();
        let mut ids = vec![];
        for (id, len, at) in [("music", 12, 0), ("talk", 2, 4)] {
            e.add_asset(Asset { id: id.into(), path: "".into(), name: id.into(), kind: AssetKind::Audio, duration: len * FLICKS, width: 0, height: 0, has_audio: true, repeats: false, credit: String::new() });
            bank.pcm.insert(id.into(), Arc::new(Pcm::made(tone(200.0, len as f32))));
            ids.push(e.apply(Edit::AddMedia { asset: id.into(), at: at * FLICKS, overlay: false, sound: false }, "").unwrap().unwrap());
        }
        let keys = make_way(&e.project, &bank, e.project.clip(&ids[0]).unwrap(), &|| false).unwrap();
        let mut c = e.project.clip(&ids[0]).unwrap().clone();
        c.keys.insert("volume".into(), keys);
        e.project.validate_clip(&c).unwrap();
        let at = |s: f64| c.gain_at(from_seconds(s));
        assert!(at(1.0) == 1.0 && at(3.0) == 1.0 && at(4.1) < 0.25 && at(5.9) < 0.25 && at(8.0) == 1.0);
        // The speech itself hears music everywhere and starts low.
        let all = make_way(&e.project, &bank, e.project.clip(&ids[1]).unwrap(), &|| false).unwrap();
        assert!(all.iter().all(|k| k.v < 0.25), "{all:?}");
        let mut alone = (*e.project).clone();
        alone.tracks.iter_mut().for_each(|t| t.clips.retain(|c| c.id == ids[0]));
        assert!(make_way(&alone, &bank, &c, &|| false).is_none());
    }
}
