//! Finds a person's joints and reshapes the body: waist, legs, arms, shoulders, head and height.
//! `Shape` says what the shader does; one person per picture is followed.

use crate::face::{Square, Warp};
use crate::media::Image;
use crate::study::SIDE as MASK;
use std::sync::{Arc, OnceLock};
use tract_onnx::prelude::*;

type Res<T> = Result<T, String>;
type P = (f32, f32);

/// Joints kept, by their number in the network's 33: nose, then left and right shoulder, elbow,
/// wrist, hip, knee and ankle.
const KEPT: [usize; 13] = [0, 11, 12, 13, 14, 15, 16, 23, 24, 25, 26, 27, 28];
const NOSE: usize = 0;
const SHOULDER: usize = 1;
const ELBOW: usize = 3;
const WRIST: usize = 5;
const HIP: usize = 7;
const KNEE: usize = 9;
const ANKLE: usize = 11;

/// Joints in picture heights from the middle, to the right and down, and how sure each is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body(pub [(f32, f32, f32); KEPT.len()]);

/// Makes a stretch of the body narrower or wider: its middle and direction; half its length, how
/// far to each side, and how much.
pub type Band = [f32; 8];
pub const BANDS: usize = 10;

/// How the picture is moved to reshape a body.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub bands: [Band; BANDS],
    pub count: usize,
    /// Smaller or bigger head.
    pub head: Option<Warp>,
    /// Rows for longer legs: where top of the head, hip and ankle were, and where they go. Alike when unused.
    pub rows: [[f32; 4]; 2],
}

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn mid(a: P, b: P) -> P {
    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
}
fn far(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Body {
    pub fn pack(&self) -> Vec<u8> {
        self.0.iter().flat_map(|p| [p.0, p.1, p.2]).flat_map(f32::to_le_bytes).collect()
    }
    pub fn unpack(b: &[u8]) -> Option<Body> {
        let v: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        (v.len() == KEPT.len() * 3 && v.iter().all(|v| v.is_finite() && v.abs() < 100.0)).then(|| Body(std::array::from_fn(|i| (v[i * 3], v[i * 3 + 1], v[i * 3 + 2]))))
    }

    /// `wish`: slimmer waist, slimmer legs, slimmer arms, wider shoulders, smaller head, longer
    /// legs; each -1..1.
    pub fn shape(&self, wish: &[f32; 6]) -> Shape {
        let mut out = Shape::default();
        let at = |i: usize| (self.0[i].0, self.0[i].1);
        // Joints that are hidden or outside the picture are only guesses.
        let sure = |list: &[usize]| list.iter().map(|i| ((self.0[*i].2 - 0.4) / 0.4).clamp(0.0, 1.0)).fold(1.0, f32::min);
        let (neck, hips) = (mid(at(SHOULDER), at(SHOULDER + 1)), mid(at(HIP), at(HIP + 1)));
        let torso = far(neck, hips);
        if torso < 0.02 {
            return out;
        }
        // From the side the shoulders are close together; the body still has a width.
        let wide = far(at(SHOULDER), at(SHOULDER + 1)).max(torso * 0.45);
        let mut band = |a: P, b: P, half: f32, aside: f32, much: f32| {
            let d = sub(b, a);
            let long = d.0.hypot(d.1);
            if much != 0.0 && long > 1e-3 && out.count < BANDS {
                let m = mid(a, b);
                out.bands[out.count] = [m.0, m.1, d.0 / long, d.1 / long, long * half, aside, much, 0.0];
                out.count += 1;
            }
        };
        let [waist, legs, arms, shoulders, head, long] = *wish;
        let trunk = sure(&[SHOULDER, SHOULDER + 1]);
        band(neck, hips, 0.85, wide * 1.15, waist * 0.32 * trunk);
        // Across the shoulders, as far down as the upper arm.
        let down = (neck.0 + (hips.0 - neck.0) * 0.25, neck.1 + (hips.1 - neck.1) * 0.25);
        band((2.0 * neck.0 - down.0, 2.0 * neck.1 - down.1), down, 1.1, wide * 1.3, -shoulders * 0.22 * trunk);
        for side in 0..2 {
            let (hip, knee, ankle) = (HIP + side, KNEE + side, ANKLE + side);
            band(at(hip), at(knee), 0.75, wide * 0.42, legs * 0.3 * sure(&[hip, knee]));
            band(at(knee), at(ankle), 0.75, wide * 0.34, legs * 0.3 * sure(&[knee, ankle]));
            let (shoulder, elbow, wrist) = (SHOULDER + side, ELBOW + side, WRIST + side);
            band(at(shoulder), at(elbow), 0.75, wide * 0.3, arms * 0.3 * sure(&[shoulder, elbow]));
            band(at(elbow), at(wrist), 0.75, wide * 0.26, arms * 0.3 * sure(&[elbow, wrist]));
        }
        let nose = at(NOSE);
        let tall = far(nose, neck);
        if head != 0.0 && tall > 0.01 {
            out.head = Some([nose.0, nose.1, tall * 1.9, -head * 0.22 * trunk * sure(&[NOSE]), 0.0, 0.0, 0.0, 0.0]);
        }
        // Rows only help somebody who stands.
        let feet = mid(at(ANKLE), at(ANKLE + 1));
        let leg = feet.1 - hips.1;
        let stands = ((leg / far(feet, hips).max(1e-3) - 0.8) / 0.15).clamp(0.0, 1.0) * sure(&[HIP, HIP + 1, ANKLE, ANKLE + 1]);
        let top = nose.1 - tall * 0.95;
        if long * stands != 0.0 && leg > 0.05 && top < hips.1 - 0.02 {
            let more = leg * 0.22 * long * stands;
            // Half of it up and half down, or wherever there is room.
            let (over, under) = ((top + 0.5).max(0.0) * 0.6, (0.5 - feet.1).max(0.0) * 0.6);
            let (up, down) = if more > 0.0 {
                let up = (more / 2.0).min(over).max((more - under).min(over));
                (up, (more - up).min(under))
            } else {
                (more / 2.0, more / 2.0)
            };
            out.rows = [[top, hips.1, feet.1, 1.0], [top - up, hips.1 - up, feet.1 + down, 1.0]];
        }
        out
    }
}

impl Shape {
    pub fn is_plain(&self) -> bool {
        self.count == 0 && self.head.is_none() && self.rows[0] == self.rows[1]
    }
}

fn network() -> Res<&'static Arc<TypedSimplePlan>> {
    static NET: OnceLock<Res<Arc<TypedSimplePlan>>> = OnceLock::new();
    NET.get_or_init(|| {
        tract_onnx::onnx()
            .model_for_read(&mut &include_bytes!("../models/pose.onnx")[..])
            .and_then(|mut m| {
                // Joints and whether there is anybody; the rest is not needed.
                let two = m.output_outlets()?[..2].to_vec();
                m.select_output_outlets(&two)?;
                m.into_optimized()
            })
            .and_then(|m| m.into_runnable())
            .map_err(|e| format!("cannot start finding bodies: {e}"))
    })
    .as_ref()
    .map_err(|e| e.clone())
}

/// The square around whoever takes up most of a mask of people.
fn largest(mask: &[f32], w: f32, h: f32) -> Option<Square> {
    let column = |x: usize| (0..MASK).filter(|y| mask[y * MASK + x] > 0.5).count();
    let (mut best, mut now) = ((0, 0, 0), (0, 0, 0));
    for x in 0..=MASK {
        let n = if x < MASK { column(x) } else { 0 };
        if n > 0 {
            now = (now.0 + n, now.1, x + 1);
        } else {
            best = best.max(now);
            now = (0, x + 1, x + 1);
        }
    }
    if best.0 < MASK * MASK / 200 {
        return None;
    }
    let rows: Vec<usize> = (0..MASK).filter(|y| (best.1..best.2).any(|x| mask[y * MASK + x] > 0.5)).collect();
    let (x0, x1) = (best.1 as f32 / MASK as f32 * w, best.2 as f32 / MASK as f32 * w);
    let (y0, y1) = (*rows.first()? as f32 / MASK as f32 * h, (*rows.last()? + 1) as f32 / MASK as f32 * h);
    Some(Square { x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0, side: (x1 - x0).max(y1 - y0) * 1.25, turn: 0.0 })
}

/// The body in a square, and the square to look in next time.
fn look(img: &Image, s: Square) -> Res<Option<(Body, Square)>> {
    const SIDE: usize = 256;
    let e = |e: TractError| format!("cannot find bodies: {e}");
    let planes = s.cut(img, SIDE, |v| v);
    let n = SIDE * SIDE;
    let x: Vec<f32> = (0..n).flat_map(|i| [planes[i], planes[n + i], planes[2 * n + i]]).collect();
    let x = Tensor::from_shape(&[1, SIDE, SIDE, 3], &x).map_err(e)?;
    let out = network()?.run(tvec!(x.into())).map_err(e)?;
    let read = |i: usize| -> Res<Vec<f32>> { Ok(out[i].clone().into_tensor().try_as_plain_ram().map_err(e)?.as_slice::<f32>().map_err(e)?.to_vec()) };
    let (points, there) = (read(0)?, read(1)?);
    if points.len() < 39 * 5 || there.is_empty() {
        return Err("cannot find bodies".into());
    }
    if there[0].is_nan() || there[0] < 0.5 {
        return Ok(None);
    }
    let at = |i: usize| s.place(points[i * 5] / SIDE as f32, points[i * 5 + 1] / SIDE as f32);
    let (w, h) = (img.width as f32, img.height as f32);
    let one = |i: usize| {
        let p = at(i);
        let seen = |v: f32| 1.0 / (1.0 + (-v).exp());
        // Outside the picture nothing can be known.
        let inside = p.0 > -0.02 * w && p.0 < 1.02 * w && p.1 > -0.02 * h && p.1 < 1.02 * h;
        ((p.0 - w / 2.0) / h, (p.1 - h / 2.0) / h, if inside { seen(points[i * 5 + 3]).min(seen(points[i * 5 + 4])) } else { 0.0 })
    };
    // Two more points are the middle of the hips and how far the body reaches.
    let (c, r) = (at(33), at(34));
    let next = Square { x: c.0, y: c.1, side: far(c, r) * 2.5, turn: (r.0 - c.0).atan2(c.1 - r.1) };
    if !(next.x.is_finite() && next.y.is_finite() && (24.0..40_000.0).contains(&next.side)) {
        return Ok(None);
    }
    Ok(Some((Body(KEPT.map(one)), next)))
}

/// Follows a body from picture to picture.
#[derive(Default)]
pub struct Finder(Option<(Body, Square)>);
impl Finder {
    pub fn step(&mut self, img: Image) -> Res<Option<Body>> {
        let img = img.upright();
        let mut now = match self.0 {
            Some((_, s)) => look(&img, s)?,
            None => None,
        };
        if now.is_none() {
            self.0 = None;
            let mask = crate::study::people(Image::new(img.width, img.height, 0, img.data.to_vec()))?;
            if let Some(s) = largest(&mask, img.width as f32, img.height as f32) {
                now = look(&img, s)?;
            }
        }
        if let (Some((b, _)), Some((old, _))) = (&mut now, &self.0) {
            // Still bodies must not tremble; fast ones must not lag.
            let size = far((old.0[SHOULDER].0, old.0[SHOULDER].1), (old.0[HIP].0, old.0[HIP].1)).max(1e-3);
            for (n, o) in b.0.iter_mut().zip(&old.0) {
                let k = (0.25 + far((n.0, n.1), (o.0, o.1)) / size * 8.0).min(1.0);
                *n = (o.0 + (n.0 - o.0) * k, o.1 + (n.1 - o.1) * k, o.2 + (n.2 - o.2) * 0.3);
            }
        }
        self.0 = now;
        Ok(now.map(|n| n.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing() -> Body {
        let p = [(0.0, -0.35), (0.09, -0.25), (-0.09, -0.25), (0.13, -0.12), (-0.13, -0.12), (0.15, 0.0), (-0.15, 0.0), (0.05, 0.0), (-0.05, 0.0), (0.055, 0.2), (-0.055, 0.2), (0.06, 0.38), (-0.06, 0.38)];
        Body(p.map(|p| (p.0, p.1, 1.0)))
    }

    /// The same sum as in the shader.
    fn moved(s: &Shape, q: P) -> P {
        let mut out = q;
        for b in &s.bands[..s.count] {
            let d = (q.0 - b[0], q.1 - b[1]);
            let (along, aside) = (d.0 * b[2] + d.1 * b[3], d.1 * b[2] - d.0 * b[3]);
            let (x, y) = (along / b[4], aside / b[5]);
            let k = (1.0 - x * x).max(0.0).powi(2) * (1.0 - y * y).max(0.0).powi(2) * b[6] * aside;
            out = (out.0 - b[3] * k, out.1 + b[2] * k);
        }
        if let Some(w) = s.head {
            let d = far(q, (w[0], w[1])) / w[2];
            let k = (1.0 - d * d).max(0.0).powi(2);
            out = (out.0 - w[3] * (q.0 - w[0]) * k, out.1 - w[3] * (q.1 - w[1]) * k);
        }
        out
    }

    #[test]
    fn joints_are_kept_exactly_and_rubbish_is_not() {
        let b = standing();
        assert_eq!(Body::unpack(&b.pack()), Some(b));
        assert_eq!(Body::unpack(&[]), None);
        assert_eq!(Body::unpack(&[0xff; 156]), None);
        assert!(b.shape(&[0.0; 6]).is_plain());
        // Nobody can be seen well enough, or it is all in one spot.
        assert!(Body(b.0.map(|p| (p.0, p.1, 0.2))).shape(&[1.0, 1.0, 1.0, 1.0, 0.0, 1.0]).bands.iter().all(|b| b[6] == 0.0));
        assert!(Body([(0.0, 0.0, 1.0); 13]).shape(&[1.0; 6]).is_plain());
    }

    #[test]
    fn the_picture_never_folds_over() {
        let mut worst = f32::MAX;
        let crossed = {
            let mut b = standing();
            // Arms before the waist, legs crossed, turned to the side.
            for (i, p) in [(3, (0.1, -0.12)), (4, (-0.1, -0.12)), (5, (-0.02, -0.08)), (6, (0.03, -0.08)), (11, (-0.05, 0.38)), (12, (0.05, 0.38)), (1, (0.02, -0.25)), (2, (-0.02, -0.25))] {
                (b.0[i].0, b.0[i].1) = p;
            }
            b
        };
        for body in [standing(), crossed] {
            for bits in 0..64u32 {
                let wish: [f32; 6] = std::array::from_fn(|i| if bits >> i & 1 == 1 { 1.0 } else { -1.0 });
                let s = body.shape(&wish);
                const E: f32 = 1e-3;
                for i in 0..80 {
                    for j in 0..100 {
                        let q = (-0.4 + i as f32 * 0.01, -0.5 + j as f32 * 0.01);
                        let (o, a, b) = (moved(&s, q), moved(&s, (q.0 + E, q.1)), moved(&s, (q.0, q.1 + E)));
                        worst = worst.min(((a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)) / E / E);
                    }
                }
                let [from, to] = s.rows;
                for r in [from, to] {
                    assert!(-0.5 <= r[0] && r[0] < r[1] && r[1] < r[2] && r[2] <= 0.5, "{s:?}");
                }
            }
        }
        assert!(worst > 0.1, "{worst}");
    }

    #[test]
    fn whoever_is_largest_is_looked_at() {
        let mut m = vec![0f32; MASK * MASK];
        assert!(largest(&m, 100.0, 100.0).is_none());
        for y in 0..MASK {
            (10..30).filter(|_| y > 200).for_each(|x| m[y * MASK + x] = 1.0);
            (128..192).filter(|_| y >= 64).for_each(|x| m[y * MASK + x] = 1.0);
        }
        let s = largest(&m, 512.0, 256.0).unwrap();
        assert_eq!((s.x, s.y, s.side), (320.0, 160.0, 240.0));
    }
}
