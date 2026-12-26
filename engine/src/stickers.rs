//! Stickers that move by themselves. Each is drawn from scratch for a moment of its round, which
//! ends as it began, so that it can go on for as long as it is wanted.

use crate::media::Image;
use tiny_skia as sk;

/// Length of one round, and the pictures in it.
pub const ROUND: f32 = 2.0;
pub const STEPS: u32 = 60;

type Colour = [f32; 4];

struct Sheet {
    map: sk::Pixmap,
    k: f32,
}

const TURN: f32 = std::f32::consts::TAU;

fn wave(x: f32) -> f32 {
    (x * TURN).sin()
}

/// A number from 0 to 1 that is always the same for `i`.
fn chance(i: u32, what: u32) -> f32 {
    let v = i.wrapping_mul(0x9E37_79B9) ^ what.wrapping_mul(0x85EB_CA6B);
    let v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((v ^ (v >> 12)) & 0xffff) as f32 / 65535.0
}

/// Goes from 0 to 1 and stays there, softly.
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mix(a: Colour, b: Colour, k: f32) -> Colour {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

const WHITE: Colour = [1.0; 4];

impl Sheet {
    fn paint(c: Colour) -> sk::Paint<'static> {
        let c = c.map(|v| v.clamp(0.0, 1.0));
        let mut p = sk::Paint { anti_alias: true, ..Default::default() };
        p.set_color(sk::Color::from_rgba(c[0], c[1], c[2], c[3]).unwrap_or(sk::Color::BLACK));
        p
    }
    /// Turned by `turn` radians and grown about (x, y), where its own middle comes to lie.
    fn place(&self, (x, y): (f32, f32), size: f32, turn: f32) -> sk::Transform {
        let k = self.k;
        let (s, c) = (turn.sin() * size * k, turn.cos() * size * k);
        sk::Transform::from_row(c, s, -s, c, x * k, y * k)
    }
    fn fill(&mut self, path: Option<sk::Path>, c: Colour, at: sk::Transform) {
        if let Some(p) = path {
            self.map.fill_path(&p, &Self::paint(c), sk::FillRule::Winding, at, None);
        }
    }
    fn line(&mut self, path: Option<sk::Path>, width: f32, c: Colour, at: sk::Transform) {
        if let Some(p) = path {
            let s = sk::Stroke { width, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..Default::default() };
            self.map.stroke_path(&p, &Self::paint(c), &s, at, None);
        }
    }
    fn dot(&mut self, at: (f32, f32), r: f32, c: Colour) {
        let t = self.place(at, 1.0, 0.0);
        self.fill(sk::PathBuilder::from_circle(0.0, 0.0, r.max(1e-4)), c, t);
    }
}

fn shape(points: &[(f32, f32)], closed: bool) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 { b.move_to(*x, *y) } else { b.line_to(*x, *y) }
    }
    if closed {
        b.close();
    }
    b.finish()
}

/// About its middle, one unit wide.
fn heart() -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    b.move_to(0.0, 0.42);
    b.cubic_to(-0.62, 0.02, -0.46, -0.44, -0.2, -0.42);
    b.cubic_to(-0.08, -0.41, -0.02, -0.32, 0.0, -0.24);
    b.cubic_to(0.02, -0.32, 0.08, -0.41, 0.2, -0.42);
    b.cubic_to(0.46, -0.44, 0.62, 0.02, 0.0, 0.42);
    b.close();
    b.finish()
}

/// Four long points.
fn spark() -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    b.move_to(0.0, -0.5);
    for i in 1..=4 {
        let (s, c) = (TURN * i as f32 / 4.0).sin_cos();
        b.quad_to(0.0, 0.0, 0.5 * s, -0.5 * c);
    }
    b.close();
    b.finish()
}

fn arrow() -> Option<sk::Path> {
    shape(&[(-0.17, -0.5), (0.17, -0.5), (0.17, 0.02), (0.42, 0.02), (0.0, 0.5), (-0.42, 0.02), (-0.17, 0.02)], true)
}

fn box_of(w: f32, h: f32, r: f32) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    let (x, y) = (w / 2.0, h / 2.0);
    b.move_to(-x + r, -y);
    b.line_to(x - r, -y);
    b.quad_to(x, -y, x, -y + r);
    b.line_to(x, y - r);
    b.quad_to(x, y, x - r, y);
    b.line_to(-x + r, y);
    b.quad_to(-x, y, -x, y - r);
    b.line_to(-x, -y + r);
    b.quad_to(-x, -y, -x + r, -y);
    b.close();
    b.finish()
}

/// Part of a circle about the middle, from the top and clockwise, both in turns.
fn arc(r: f32, from: f32, to: f32) -> Option<sk::Path> {
    let n = ((to - from).abs() * 64.0).ceil().max(1.0) as usize;
    let p: Vec<_> = (0..=n).map(|i| (from + (to - from) * i as f32 / n as f32) * TURN).map(|a| (r * a.sin(), -r * a.cos())).collect();
    shape(&p, false)
}

/// `at` is the place in the round, 0..1.
pub fn draw(name: &str, main: [f32; 4], side: u32, at: f32) -> Image {
    let map = sk::Pixmap::new(side, side).expect("bounded size");
    let mut s = Sheet { map, k: side as f32 };
    let light = mix(main, WHITE, 0.45);
    let dark = [main[0] * 0.6, main[1] * 0.6, main[2] * 0.6, main[3]];
    let faint = |c: Colour, a: f32| [c[0], c[1], c[2], c[3] * a.clamp(0.0, 1.0)];
    match name {
        "beating_heart" => {
            // Two beats, close together, then rest.
            let beat = |x: f32| (-((at * 2.0).fract() - x).powi(2) * 160.0).exp();
            let k = 0.78 + 0.16 * beat(0.15) + 0.09 * beat(0.38);
            let t = s.place((0.5, 0.52), k, 0.0);
            s.fill(heart(), main, t);
            let t = s.place((0.5 - 0.2 * k, 0.52 - 0.22 * k), 0.17 * k, -0.6);
            s.fill(box_of(1.0, 0.5, 0.25), faint(WHITE, 0.55), t);
        }
        "sparkles" => {
            for (i, (x, y, k)) in [(0.38, 0.58, 0.7), (0.76, 0.26, 0.42), (0.78, 0.78, 0.3), (0.2, 0.2, 0.28)].into_iter().enumerate() {
                let v = 0.5 + 0.5 * wave(at + i as f32 * 0.29);
                let t = s.place((x, y), k * (0.35 + 0.65 * v), v * 0.5);
                s.fill(spark(), mix(main, WHITE, v * 0.6), t);
            }
        }
        "confetti" => {
            for i in 0..34 {
                let fall = (at + chance(i, 1)).fract();
                let x = 0.06 + 0.88 * chance(i, 2) + 0.05 * wave(fall * 2.0 + chance(i, 3));
                let c = [main, light, [1.0, 0.82, 0.25, 1.0], [0.3, 0.75, 1.0, 1.0], [1.0, 0.4, 0.6, 1.0]][i as usize % 5];
                let fade = (fall.min(1.0 - fall) * 12.0).min(1.0);
                // Turning in the air, it is seen from the side now and then.
                let flat = 0.25 + 0.75 * wave(fall * (1.0 + (i % 3) as f32) + chance(i, 4)).abs();
                let t = s.place((x, fall), 1.0, TURN * (chance(i, 5) + fall * if i % 2 == 0 { 1.0 } else { -1.0 }));
                s.fill(box_of(0.05, 0.03 * flat, 0.004), faint(c, fade), t);
            }
        }
        "flame" => {
            for (k, c, w) in [(1.0, main, 0.0), (0.66, mix(main, [1.0, 0.75, 0.2, 1.0], 0.7), 0.21), (0.36, [1.0, 0.95, 0.7, main[3]], 0.43)] {
                let lick = |f: f32, p: f32| 0.05 * wave(at * f + p + w);
                let mut b = sk::PathBuilder::new();
                b.move_to(0.0, 0.0);
                b.cubic_to(-0.42, 0.0, -0.38, -0.36, -0.2 + lick(2.0, 0.1), -0.55);
                b.quad_to(-0.16, -0.4, -0.08, -0.42);
                b.cubic_to(-0.12, -0.62, -0.04 + lick(1.0, 0.0), -0.8, 0.1 + lick(3.0, 0.4) * 1.4, -0.94 + lick(2.0, 0.6) * 0.6);
                b.cubic_to(0.08, -0.7, 0.3 + lick(2.0, 0.3), -0.6, 0.33, -0.32);
                b.cubic_to(0.36, -0.12, 0.22, 0.0, 0.0, 0.0);
                b.close();
                let t = s.place((0.5, 0.97), k, 0.0);
                s.fill(b.finish(), c, t);
            }
        }
        "rays" => {
            for i in 0..12 {
                let near = if i % 2 == 0 { 0.5 + 0.5 * wave(at * 2.0) } else { 0.5 - 0.5 * wave(at * 2.0) };
                let t = s.place((0.5, 0.5), 1.0, TURN * (i as f32 + at) / 12.0);
                s.line(shape(&[(0.0, -0.26), (0.0, -0.33 - 0.12 * near)], false), 0.045, main, t);
            }
        }
        "pointer" => {
            // An arrow that nudges what is beneath it.
            let y = 0.1 * (at * 2.0 * TURN).sin().abs();
            let t = s.place((0.5, 0.5 - y), 0.82, 0.0);
            s.fill(arrow(), main, t);
        }
        "blinking_arrow" => {
            for i in 0..3 {
                let on = 0.25 + 0.75 * (0.5 + 0.5 * wave(at * 2.0 - i as f32 * 0.22)).powi(2);
                let t = s.place((0.24 + i as f32 * 0.24, 0.5), 1.0, 0.0);
                s.line(shape(&[(-0.09, -0.24), (0.11, 0.0), (-0.09, 0.24)], false), 0.09, faint(main, on), t);
            }
        }
        "talking" => {
            let t = s.place((0.5, 0.44), 1.0, 0.0);
            s.fill(shape(&[(-0.26, 0.2), (-0.3, 0.46), (-0.02, 0.24)], true), main, t);
            s.fill(box_of(0.92, 0.58, 0.18), main, t);
            for i in 0..3 {
                let up = wave(at * 2.0 - i as f32 * 0.14).max(0.0) * 0.09;
                let ink = if main[0] + main[1] + main[2] > 1.5 { [0.12, 0.13, 0.16, 1.0] } else { WHITE };
                s.dot((0.29 + i as f32 * 0.21, 0.46 - up), 0.062, ink);
            }
        }
        "orbit" => {
            let pos = |i: usize| {
                let a = TURN * (at + i as f32 / 5.0);
                (0.5 + 0.4 * a.cos(), 0.5 + 0.15 * a.sin(), a.sin())
            };
            // Stars at the back first, so that they go behind the middle.
            for front in [false, true] {
                for i in 0..5 {
                    let (x, y, z) = pos(i);
                    if (z > 0.0) == front {
                        let t = s.place((x, y), 0.17 + 0.07 * z, TURN * at);
                        s.fill(star(), mix(dark, light, 0.5 + 0.5 * z), t);
                    }
                }
                if !front {
                    s.dot((0.5, 0.5), 0.19, main);
                }
            }
        }
        "loading" => {
            let t = s.place((0.5, 0.5), 1.0, 0.0);
            s.line(arc(0.38, 0.0, 1.0), 0.09, faint(main, 0.22), t);
            let long = 0.12 + 0.55 * (0.5 - 0.5 * (at * TURN).cos());
            s.line(arc(0.38, at * 2.0, at * 2.0 + long), 0.09, main, t);
        }
        "sound_waves" => {
            for i in 0..7 {
                let f = 1.0 + (i * 3 % 4) as f32;
                let h = 0.14 + 0.62 * (0.5 + 0.5 * wave(at * f + chance(i, 7))) * (1.0 - (i as f32 - 3.0).abs() * 0.12);
                let t = s.place((0.11 + i as f32 * 0.13, 0.5), 1.0, 0.0);
                s.fill(box_of(0.08, h, 0.04), mix(main, light, i as f32 / 7.0), t);
            }
        }
        "rain" => {
            for i in 0..26 {
                let fall = (at * 2.0 + chance(i, 1)).fract();
                let t = s.place((chance(i, 2) * 1.1 - fall * 0.12, fall * 1.2 - 0.1), 1.0, 0.1);
                s.line(shape(&[(0.0, -0.05), (0.0, 0.05)], false), 0.014, faint(main, 0.5 + 0.5 * chance(i, 3)), t);
            }
        }
        "hearts_rising" => {
            for i in 0..9 {
                let up = (at + chance(i, 1)).fract();
                let x = 0.18 + 0.64 * chance(i, 2) + 0.06 * wave(up + chance(i, 3));
                let k = (0.1 + 0.13 * chance(i, 4)) * ease(up * 6.0);
                let t = s.place((x, 1.0 - up), k, 0.35 * wave(up + chance(i, 5)));
                s.fill(heart(), faint(mix(main, light, chance(i, 6)), (1.0 - up) * 3.0), t);
            }
        }
        // Drawn by hand, looked at, and gone.
        "drawn_circle" | "drawn_check" => {
            let (done, gone) = (ease(at * 2.6), ease((at - 0.88) * 9.0));
            let points: Vec<(f32, f32)> = if name == "drawn_circle" {
                // Not quite closed, like one made in a hurry.
                (0..=80).map(|i| i as f32 / 80.0).map(|v| {
                    let a = TURN * (v * 1.08 - 0.1);
                    let r = 0.42 + 0.025 * wave(v * 1.5) - 0.02 * v;
                    (r * a.sin(), -r * 0.86 * a.cos())
                }).collect()
            } else {
                let go = |(ax, ay): (f32, f32), (bx, by): (f32, f32), v: f32| (ax + (bx - ax) * v, ay + (by - ay) * v);
                (0..=80).map(|i| i as f32 / 80.0).map(|v| {
                    if v < 0.35 { go((-0.36, 0.05), (-0.1, 0.32), v / 0.35) } else { go((-0.1, 0.32), (0.38, -0.32), (v - 0.35) / 0.65) }
                }).collect()
            };
            let n = ((points.len() - 1) as f32 * done).ceil().max(1.0) as usize;
            let t = s.place((0.5, 0.5), 1.0, 0.0);
            s.line(shape(&points[..=n], false), if name == "drawn_circle" { 0.055 } else { 0.12 }, faint(main, 1.0 - gone), t);
        }
        "bell" => {
            // Rings, then hangs still.
            let swing = 0.42 * (at * 6.0 * TURN).sin() * (1.0 - ease(at * 1.6));
            let t = s.place((0.5 - 0.3 * (swing * 0.5).sin(), 0.5), 0.86, swing);
            let mut b = sk::PathBuilder::new();
            b.move_to(-0.4, 0.28);
            b.cubic_to(-0.26, 0.16, -0.32, -0.4, 0.0, -0.4);
            b.cubic_to(0.32, -0.4, 0.26, 0.16, 0.4, 0.28);
            b.close();
            s.fill(b.finish(), main, t);
            s.fill(box_of(0.88, 0.09, 0.045), main, t.pre_translate(0.0, 0.28));
            s.fill(sk::PathBuilder::from_circle(0.0, -0.43, 0.06), main, t);
            s.fill(sk::PathBuilder::from_circle(-swing * 0.35, 0.42, 0.085), dark, t);
        }
        _ => {}
    }
    Image::new(side, side, 0, s.map.take())
}

fn star() -> Option<sk::Path> {
    let p: Vec<_> = (0..10)
        .map(|i| {
            let (r, a) = (if i % 2 == 0 { 0.5 } else { 0.22 }, TURN * i as f32 / 10.0);
            (r * a.sin(), -r * a.cos())
        })
        .collect();
    shape(&p, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MOVING;

    #[test]
    fn every_sticker_moves_and_ends_as_it_began() {
        for name in MOVING {
            let at = |x: f32| draw(name, [0.9, 0.3, 0.3, 1.0], 96, x).data;
            let apart = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f64 / a.len() as f64;
            let (first, step) = (at(0.0), at(1.0 / STEPS as f32));
            assert!((0..STEPS).any(|i| apart(&first, &at(i as f32 / STEPS as f32)) > 1.0), "{name} does not move");
            // The step back to the beginning is no larger than any other.
            let largest = (1..STEPS).map(|i| apart(&at(i as f32 / STEPS as f32), &at((i - 1) as f32 / STEPS as f32))).fold(0.0, f64::max);
            assert!(apart(&at((STEPS - 1) as f32 / STEPS as f32), &first) <= largest * 1.3 + 0.2, "{name} jumps");
            assert!(step.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "{name}");
        }
    }
}
