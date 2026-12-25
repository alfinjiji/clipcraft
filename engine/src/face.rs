//! Finds faces and the places in them that can be reshaped: eyes, nose, mouth, jaw and chin.
//! The shader moves the picture around these places; `warps` says where and how far.

use crate::media::Image;
use std::sync::{Arc, OnceLock};
use tract_onnx::prelude::*;

type Res<T> = Result<T, String>;
type P = (f32, f32);

/// Places kept of each face, by their number in the network's 478 points.
const KEPT: [usize; 19] = [468, 473, 33, 133, 263, 362, 1, 129, 358, 61, 291, 152, 10, 132, 172, 150, 361, 397, 379];
const EYE_L: usize = 0;
const EYE_R: usize = 1;
const NOSE: usize = 6;
const WING_L: usize = 7;
const WING_R: usize = 8;
const MOUTH_L: usize = 9;
const MOUTH_R: usize = 10;
const CHIN: usize = 11;
const JAW: [(usize, usize, f32); 3] = [(13, 16, 0.8), (14, 17, 1.0), (15, 18, 0.7)];
/// Faces followed in one picture.
pub const MOST: usize = 3;
/// Moves for one face.
const MOVES: usize = 13;
pub const WARPS: usize = MOST * MOVES;

/// Places in picture heights from the middle, to the right and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face(pub [P; KEPT.len()]);

/// Moves the picture near a place: centre, reach, growth there; shift.
pub type Warp = [f32; 8];

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn far(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Face {
    pub fn pack(list: &[Face]) -> Vec<u8> {
        list.iter().flat_map(|f| f.0).flat_map(|p| [p.0, p.1]).flat_map(f32::to_le_bytes).collect()
    }
    pub fn unpack(b: &[u8]) -> Vec<Face> {
        let v: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        v.chunks_exact(KEPT.len() * 2)
            .take(MOST)
            .filter(|f| f.iter().all(|v| v.is_finite() && v.abs() < 100.0))
            .map(|f| Face(std::array::from_fn(|i| (f[i * 2], f[i * 2 + 1]))))
            .collect()
    }

    /// `shape`: slimmer, bigger eyes, smaller nose, shorter chin, smile; each -1..1.
    pub fn warps(&self, shape: &[f32; 5]) -> Vec<Warp> {
        let p = &self.0;
        let s = far(p[EYE_L], p[EYE_R]);
        if s < 1e-3 {
            return vec![];
        }
        let x = ((p[EYE_R].0 - p[EYE_L].0) / s, (p[EYE_R].1 - p[EYE_L].1) / s);
        let y = (-x.1, x.0);
        let along = |v: P| v.0 * x.0 + v.1 * x.1;
        // From the side, one half of the face is hidden and must be left alone.
        let (a, b) = (along(sub(p[NOSE], p[EYE_L])), along(sub(p[EYE_R], p[NOSE])));
        let front = ((a.min(b) / a.max(b).max(1e-3) - 0.1) / 0.35).clamp(0.0, 1.0);
        let [slim, eyes, nose, chin, smile] = shape.map(|v| v * front * s);
        let to = |a: f32, b: f32| (x.0 * a + y.0 * b, x.1 * a + y.1 * b);
        let mut out = vec![];
        let mut shift = |at: P, reach: f32, v: P| {
            if v.0 != 0.0 || v.1 != 0.0 {
                out.push([at.0, at.1, reach * s, 0.0, v.0, v.1, 0.0, 0.0]);
            }
        };
        for (l, r, k) in JAW {
            shift(p[l], 0.9, to(slim * 0.09 * k, 0.0));
            shift(p[r], 0.9, to(-slim * 0.09 * k, 0.0));
        }
        shift(p[WING_L], 0.38, to(nose * 0.06, 0.0));
        shift(p[WING_R], 0.38, to(-nose * 0.06, 0.0));
        shift(p[CHIN], 1.0, to(0.0, -chin * 0.22));
        shift(p[MOUTH_L], 0.45, to(-smile * 0.05, -smile * 0.12));
        shift(p[MOUTH_R], 0.45, to(smile * 0.05, -smile * 0.12));
        if eyes != 0.0 {
            for e in [EYE_L, EYE_R] {
                out.push([p[e].0, p[e].1, 0.5 * s, eyes / s * 0.35, 0.0, 0.0, 0.0, 0.0]);
            }
        }
        out
    }
}

type Network = Arc<TypedSimplePlan>;
fn network(which: usize) -> Res<&'static Network> {
    static NETS: [OnceLock<Res<Network>>; 2] = [OnceLock::new(), OnceLock::new()];
    NETS[which]
        .get_or_init(|| {
            let data: &[u8] = if which == 0 { include_bytes!("../models/face.onnx") } else { include_bytes!("../models/mesh.onnx") };
            tract_onnx::onnx()
                .model_for_read(&mut &data[..])
                .and_then(|m| m.into_optimized())
                .and_then(|m| m.into_runnable())
                .map_err(|e| format!("cannot start finding faces: {e}"))
        })
        .as_ref()
        .map_err(|e| e.clone())
}
fn run(which: usize, side: usize, x: &[f32]) -> Res<Vec<Vec<f32>>> {
    let e = |e: TractError| format!("cannot find faces: {e}");
    let x = Tensor::from_shape(&[1, 3, side, side], x).map_err(e)?;
    let out = network(which)?.run(tvec!(x.into())).map_err(e)?;
    out.iter().map(|t| Ok(t.clone().into_tensor().try_as_plain_ram().map_err(e)?.as_slice::<f32>().map_err(e)?.to_vec())).collect()
}

/// A turned square of the picture: middle, side and turn, in pixels and radians.
#[derive(Clone, Copy, Debug)]
struct Square {
    x: f32,
    y: f32,
    side: f32,
    turn: f32,
}
impl Square {
    fn place(&self, u: f32, v: f32) -> P {
        let (sin, cos) = self.turn.sin_cos();
        let (u, v) = ((u - 0.5) * self.side, (v - 0.5) * self.side);
        (self.x + u * cos - v * sin, self.y + u * sin + v * cos)
    }
    /// That part of the picture as the networks want it, black outside.
    fn cut(&self, img: &Image, n: usize, map: impl Fn(f32) -> f32) -> Vec<f32> {
        let (w, h) = (img.width as i32, img.height as i32);
        // Several looks per place, or small detail would flicker.
        let many = (self.side / n as f32).ceil().clamp(1.0, 4.0) as usize;
        let mut out = vec![0f32; 3 * n * n];
        for v in 0..n {
            for u in 0..n {
                let mut sum = [0f32; 3];
                for k in 0..many * many {
                    let part = |k: usize| (k as f32 + 0.5) / many as f32;
                    let (x, y) = self.place((u as f32 + part(k % many)) / n as f32, (v as f32 + part(k / many)) / n as f32);
                    let (x, y) = (x - 0.5, y - 0.5);
                    let (i, j) = (x.floor(), y.floor());
                    let (fx, fy) = (x - i, y - j);
                    for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                        let (i, j) = (i as i32 + dx, j as i32 + dy);
                        if (0..w).contains(&i) && (0..h).contains(&j) {
                            let at = (j as usize * w as usize + i as usize) * 4;
                            for c in 0..3 {
                                sum[c] += img.data[at + c] as f32 * k;
                            }
                        }
                    }
                }
                for c in 0..3 {
                    out[(c * n + v) * n + u] = map(sum[c] / (many * many) as f32 / 255.0);
                }
            }
        }
        out
    }
}

/// Where faces seem to be.
fn detect(img: &Image) -> Res<Vec<Square>> {
    const SIDE: usize = 192;
    const GRID: usize = 48;
    let (w, h) = (img.width as f32, img.height as f32);
    let all = Square { x: w / 2.0, y: h / 2.0, side: w.max(h), turn: 0.0 };
    let out = run(0, SIDE, &all.cut(img, SIDE, |v| v * 2.0 - 1.0))?;
    let [places, scores] = &out[..] else { return Err("cannot find faces".into()) };
    if places.len() != GRID * GRID * 16 || scores.len() != GRID * GRID {
        return Err("cannot find faces".into());
    }
    let mut found: Vec<(f32, Square)> = (0..GRID * GRID)
        .filter(|i| scores[*i] > 0.4)
        .map(|i| {
            let mid = ((i % GRID) as f32 + 0.5, (i / GRID) as f32 + 0.5);
            let at = |k: usize| all.place(mid.0 / GRID as f32 + places[i * 16 + k] / SIDE as f32, mid.1 / GRID as f32 + places[i * 16 + k + 1] / SIDE as f32);
            let ((x, y), a, b) = (at(0), at(4), at(6));
            let side = places[i * 16 + 2].max(places[i * 16 + 3]) / SIDE as f32 * all.side * 1.5;
            (scores[i], Square { x, y, side, turn: (b.1 - a.1).atan2(b.0 - a.0) })
        })
        .filter(|(_, s)| s.side.is_finite() && s.side > 24.0 && s.side < all.side * 3.0)
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Square> = vec![];
    for (_, s) in found {
        if out.len() < MOST && out.iter().all(|o| far((o.x, o.y), (s.x, s.y)) > o.side.max(s.side) * 0.35) {
            out.push(s);
        }
    }
    Ok(out)
}

/// The face in a square, and the square to look in next time.
fn look(img: &Image, s: Square) -> Res<Option<(Face, Square)>> {
    const SIDE: usize = 256;
    let out = run(1, SIDE, &s.cut(img, SIDE, |v| v))?;
    if out.len() < 2 || out[0].len() < 478 * 3 || out[1].is_empty() {
        return Err("cannot find faces".into());
    }
    if out[1][0].is_nan() || out[1][0] < 0.5 {
        return Ok(None);
    }
    let at = |i: usize| s.place(out[0][i * 3] / SIDE as f32, out[0][i * 3 + 1] / SIDE as f32);
    let turn = {
        let (a, b) = (at(33), at(263));
        (b.1 - a.1).atan2(b.0 - a.0)
    };
    // The square around the face when it is upright.
    let (sin, cos) = turn.sin_cos();
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for p in (0..468).map(at) {
        let q = (p.0 * cos + p.1 * sin, p.1 * cos - p.0 * sin);
        (lo, hi) = ((lo.0.min(q.0), lo.1.min(q.1)), (hi.0.max(q.0), hi.1.max(q.1)));
    }
    let (mx, my) = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    let next = Square { x: mx * cos - my * sin, y: mx * sin + my * cos, side: (hi.0 - lo.0).max(hi.1 - lo.1) * 1.5, turn };
    if !(next.x.is_finite() && next.y.is_finite() && (16.0..40_000.0).contains(&next.side)) {
        return Ok(None);
    }
    let (w, h) = (img.width as f32, img.height as f32);
    Ok(Some((Face(KEPT.map(|i| at(i)).map(|p| ((p.0 - w / 2.0) / h, (p.1 - h / 2.0) / h))), next)))
}

/// Follows faces from picture to picture.
#[derive(Default)]
pub struct Finder {
    seen: Vec<(Face, Square)>,
    since: u32,
}
impl Finder {
    pub fn step(&mut self, img: Image) -> Res<Vec<Face>> {
        let img = img.upright();
        let mut now: Vec<(Face, Square)> = vec![];
        let apart = |list: &[(Face, Square)], s: &Square| list.iter().all(|o| far((o.1.x, o.1.y), (s.x, s.y)) > o.1.side.max(s.side) * 0.3);
        for (old, s) in &self.seen {
            let Some((mut f, next)) = look(&img, *s)? else { continue };
            if !apart(&now, &next) {
                continue;
            }
            // Still faces must not tremble; fast ones must not lag.
            let size = far(f.0[EYE_L], f.0[EYE_R]).max(1e-3);
            for (n, o) in f.0.iter_mut().zip(&old.0) {
                let k = (0.25 + far(*n, *o) / size * 12.0).min(1.0);
                *n = (o.0 + (n.0 - o.0) * k, o.1 + (n.1 - o.1) * k);
            }
            now.push((f, next));
        }
        self.since += 1;
        if now.is_empty() || now.len() < self.seen.len() || self.since >= 12 {
            self.since = 0;
            for s in detect(&img)? {
                if now.len() < MOST && apart(&now, &s) && let Some(f) = look(&img, s)? && apart(&now, &f.1) {
                    now.push(f);
                }
            }
        }
        self.seen = now;
        Ok(self.seen.iter().map(|f| f.0).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face() -> Face {
        let mut p = [(0.0, 0.0); 19];
        for (i, q) in [(EYE_L, (-0.05, 0.0)), (EYE_R, (0.05, 0.0)), (NOSE, (0.0, 0.05)), (WING_L, (-0.02, 0.05)), (WING_R, (0.02, 0.05)), (MOUTH_L, (-0.03, 0.09)), (MOUTH_R, (0.03, 0.09)), (CHIN, (0.0, 0.15))] {
            p[i] = q;
        }
        for (i, (l, r, _)) in JAW.into_iter().enumerate() {
            p[l] = (-0.08 + i as f32 * 0.015, 0.06 + i as f32 * 0.03);
            p[r] = (0.08 - i as f32 * 0.015, 0.06 + i as f32 * 0.03);
        }
        Face(p)
    }

    #[test]
    fn faces_are_kept_exactly_and_rubbish_is_not() {
        let f = [face(), face()];
        assert_eq!(Face::unpack(&Face::pack(&f)), f);
        assert!(Face::unpack(&[0xff; 500]).is_empty());
        assert_eq!(Face::unpack(&Face::pack(&[face(); 9])).len(), MOST);
        assert!(Face([(0.0, 0.0); 19]).warps(&[1.0; 5]).is_empty());
    }

    #[test]
    fn the_picture_never_folds_over() {
        assert!(face().warps(&[0.0; 5]).is_empty());
        // The same sum as in the shader.
        let moved = |w: &[Warp], q: P| {
            let mut out = q;
            for w in w {
                let d = far(q, (w[0], w[1])) / w[2];
                let k = (1.0 - d * d).max(0.0).powi(2);
                out.0 -= (w[4] + w[3] * (q.0 - w[0])) * k;
                out.1 -= (w[5] + w[3] * (q.1 - w[1])) * k;
            }
            out
        };
        for shape in [[1.0; 5], [-1.0; 5], [1.0, -1.0, 1.0, -1.0, 1.0], [1.0, 1.0, 1.0, 1.0, -1.0]] {
            let w = face().warps(&shape);
            assert!(w.len() <= MOVES);
            const E: f32 = 1e-3;
            for i in 0..100 {
                for j in 0..100 {
                    let q = (-0.2 + i as f32 * 0.004, -0.12 + j as f32 * 0.004);
                    let (o, a, b) = (moved(&w, q), moved(&w, (q.0 + E, q.1)), moved(&w, (q.0, q.1 + E)));
                    let turn = ((a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)) / E / E;
                    assert!(turn > 0.05, "{shape:?} at {q:?}: {turn}");
                }
            }
        }
    }
}
