//! Takes painted things out of pictures. For a few seconds of a video at a time it puts together
//! what is behind them: from other moments, where the camera or the thing has moved, and where
//! nothing was ever seen from a small network that continues the surroundings. Drawing then
//! only lays that over each frame, so preview and export agree and nothing flickers.

use crate::follow;
use crate::media::{self, Image, SLOP};
use crate::model::*;
use crate::study::{fetch, store};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use tract_onnx::prelude::*;

type Res<T> = Result<T, String>;

#[cfg(erase)]
static MODEL: &[u8] = include_bytes!("../models/fill.onnx");
#[cfg(not(erase))]
static MODEL: &[u8] = &[];

/// Whether what was never seen can be made up with detail, not only smoothly.
pub fn fills() -> bool {
    !MODEL.is_empty()
}

/// Footage that shares one background.
const PART: Time = 4 * FLICKS;
/// Frames of it that are looked at closely.
const LOOKS: Time = 16;
/// The short side of those, and of the small ones that colours are compared in.
const BIG: u32 = 720;
const SMALL: usize = 108;
/// Longest side of a background and of a painted mask, in pixels.
const PLATE: f32 = 960.0;
const MASK: f32 = 192.0;
/// Places each way at which the background's colour is adjusted.
const TINTS: usize = 16;
/// The network's picture size.
const SIDE: usize = 512;

/// A place goes to `(a·x - b·y + x0, b·x + a·y + y0)`. In picture heights from the centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move([f32; 4]);
const STILL: Move = Move([1.0, 0.0, 0.0, 0.0]);

impl Move {
    fn of([x, y, turn, grow]: [f32; 4]) -> Move {
        let (s, c) = turn.sin_cos();
        Move([grow.exp() * c, grow.exp() * s, x, y])
    }
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let [a, b, u, v] = self.0;
        (a * x - b * y + u, b * x + a * y + v)
    }
    fn then(&self, o: &Move) -> Move {
        let ([a, b, ..], (x, y)) = (self.0, o.at((self.0[2], self.0[3])));
        Move([o.0[0] * a - o.0[1] * b, o.0[1] * a + o.0[0] * b, x, y])
    }
    fn back(&self) -> Move {
        let [a, b, x, y] = self.0;
        let n = (a * a + b * b).max(1e-9);
        let (a, b) = (a / n, -b / n);
        Move([a, b, -(a * x - b * y), -(b * x + a * y)])
    }
}

/// A rectangle in picture heights: left, top, width, height.
type Area = [f32; 4];

fn around(points: impl Iterator<Item = (f32, f32)>) -> Option<Area> {
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for (x, y) in points {
        (lo, hi) = ((lo.0.min(x), lo.1.min(y)), (hi.0.max(x), hi.1.max(y)));
    }
    (lo.0 <= hi.0).then_some([lo.0, lo.1, hi.0 - lo.0, hi.1 - lo.1])
}

fn corners([x, y, w, h]: Area) -> [(f32, f32); 4] {
    [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

fn wider([x, y, w, h]: Area, by: f32) -> Area {
    [x - by, y - by, w + by * 2.0, h + by * 2.0]
}

/// What was painted, as a picture: 255 where something goes.
pub struct Painted {
    img: Arc<Image>,
    area: Area,
    middle: (f32, f32),
}

impl Painted {
    pub fn new(strokes: &[Stroke], aspect: f32) -> Option<Painted> {
        let place = |p: &[f32; 2]| (p[0] * aspect / 2.0, p[1] / 2.0);
        let ink = strokes.iter().flat_map(|s| {
            let r = s.size / 2.0;
            s.points.iter().flat_map(move |p| {
                let (x, y) = place(p);
                [(x - r, y - r), (x + r, y + r)]
            })
        });
        let tight = around(ink)?;
        // Room to compare the surroundings in, on all sides.
        let area = wider(tight, tight[2].max(tight[3]) * 0.25 + 0.03);
        let k = MASK / area[2].max(area[3]);
        let (w, h) = (((area[2] * k) as u32).max(8), ((area[3] * k) as u32).max(8));
        let mut map = tiny_skia::Pixmap::new(w, h)?;
        let paint = tiny_skia::Paint { anti_alias: true, ..Default::default() };
        for s in strokes {
            let mut b = tiny_skia::PathBuilder::new();
            for (i, p) in s.points.iter().enumerate() {
                let (x, y) = place(p);
                let (x, y) = ((x - area[0]) * k, (y - area[1]) * k);
                if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
                // A tap is a dot.
                if s.points.len() == 1 { b.line_to(x + 0.01, y) }
            }
            let line = tiny_skia::Stroke { width: s.size * k + 5.0, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
            if let Some(path) = b.finish() {
                map.stroke_path(&path, &paint, &line, tiny_skia::Transform::identity(), None);
            }
        }
        // Soft at the edge, so that no line shows.
        let (w, h) = (w as usize, h as usize);
        let mut m: Vec<u8> = map.data().chunks_exact(4).map(|p| p[3]).collect();
        for _ in 0..2 {
            let old = m.clone();
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let sum: u32 = (0..9).map(|i| old[(y + i / 3 - 1) * w + x + i % 3 - 1] as u32).sum();
                    m[y * w + x] = (sum / 9) as u8;
                }
            }
        }
        let middle = (tight[0] + tight[2] / 2.0, tight[1] + tight[3] / 2.0);
        Some(Painted { img: Arc::new(Image::new(w as u32, h as u32, 0, m.iter().flat_map(|v| [*v; 4]).collect())), area, middle })
    }
    /// How painted a place is, 0..1.
    fn at(&self, (x, y): (f32, f32)) -> f32 {
        let (u, v) = ((x - self.area[0]) / self.area[2] * self.img.width as f32, (y - self.area[1]) / self.area[3] * self.img.height as f32);
        if u < 0.0 || v < 0.0 || u >= self.img.width as f32 || v >= self.img.height as f32 {
            return 0.0;
        }
        self.img.data[(v as usize * self.img.width as usize + u as usize) * 4] as f32 / 255.0
    }
}

/// One frame of a part: from the background to the picture, from where the thing was painted to
/// where it is, and how the background's colour differs around it. No tints: nothing to take out.
struct Moment {
    plate: Move,
    thing: Move,
    tints: Vec<u8>,
}

/// The background of some frames.
pub struct Plate {
    img: Arc<Image>,
    area: Area,
    moments: Vec<(Time, Moment)>,
}

/// Everything drawing needs for a moment.
pub struct Gone {
    pub plate: Arc<Image>,
    pub painted: Arc<Image>,
    pub tints: Image,
    /// Places in the picture to places in those: two moves, then what to multiply with.
    pub places: [[f32; 4]; 3],
}

/// All backgrounds of a clip, in order.
pub struct Behind {
    painted: Painted,
    plates: Vec<Arc<Plate>>,
}

impl Behind {
    pub fn at(&self, t: Time) -> Option<Gone> {
        let t = t + SLOP;
        let i = self.plates.partition_point(|p| p.moments[0].0 <= t).max(1) - 1;
        let p = self.plates.get(i)?;
        let m = &p.moments[p.moments.partition_point(|m| m.0 <= t).max(1) - 1].1;
        if m.tints.is_empty() {
            return None;
        }
        let into = |m: &Move, a: &Area| {
            let [p, q, x, y] = m.back().0;
            [p, q, x - a[0], y - a[1]]
        };
        let a = self.painted.area;
        Some(Gone {
            plate: p.img.clone(),
            painted: self.painted.img.clone(),
            tints: Image::new(TINTS as u32, TINTS as u32, 0, m.tints.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect()),
            places: [into(&m.plate, &p.area), into(&m.thing, &a), [1.0 / p.area[2], 1.0 / p.area[3], 1.0 / a[2], 1.0 / a[3]]],
        })
    }
}

/// Says when what was worked out for a clip no longer fits it.
pub fn key(c: &Clip) -> u64 {
    let mut h = DefaultHasher::new();
    let p = &c.props;
    (p.erase_at, p.erase_moves).hash(&mut h);
    for s in &p.erase {
        s.size.to_bits().hash(&mut h);
        s.points.iter().flatten().for_each(|v| v.to_bits().hash(&mut h));
    }
    h.finish()
}

/// A picture made small, for comparing colours: 3 bytes for each pixel.
struct Small {
    w: usize,
    h: usize,
    d: Vec<u8>,
}

impl Small {
    fn of(img: &Image) -> Small {
        let (iw, ih) = (img.width as usize, img.height as usize);
        let k = (SMALL as f32 / iw.min(ih) as f32).min(1.0);
        let (w, h) = (((iw as f32 * k) as usize).max(1), ((ih as f32 * k) as usize).max(1));
        let mut d = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let (x0, x1, y0, y1) = (x * iw / w, ((x + 1) * iw / w).max(x * iw / w + 1), y * ih / h, ((y + 1) * ih / h).max(y * ih / h + 1));
                for c in 0..3 {
                    let p = |x: usize, y: usize| img.data[(y * iw + x) * 4 + c] as u32;
                    let (mx, my) = ((x0 + x1) / 2, (y0 + y1) / 2);
                    d.push(((p(x0, y0) + p(mx, y0) + p(x0, my) + p(mx, my) + 2) / 4) as u8);
                }
            }
        }
        Small { w, h, d }
    }
    fn apart(&self, o: &Small) -> f32 {
        if self.d.len() != o.d.len() {
            return 1.0;
        }
        self.d.iter().zip(&o.d).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() as f32 / self.d.len() as f32 / 255.0
    }
}

/// The colour at a place in pixels, between the four nearest.
fn pick(d: &[u8], (w, h): (usize, usize), step: usize, x: f32, y: f32) -> [f32; 3] {
    let (x, y) = ((x - 0.5).clamp(0.0, (w - 1) as f32), (y - 0.5).clamp(0.0, (h - 1) as f32));
    let (i, j) = (x as usize, y as usize);
    let (i1, j1) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
    let (kx, ky) = (x - i as f32, y - j as f32);
    std::array::from_fn(|c| {
        let p = |i: usize, j: usize| d[(j * w + i) * step + c] as f32;
        let (top, low) = (p(i, j) + (p(i1, j) - p(i, j)) * kx, p(i, j1) + (p(i1, j1) - p(i, j1)) * kx);
        top + (low - top) * ky
    })
}

/// Continues what surrounds unknown places smoothly into them.
fn spread(v: &mut [[f32; 3]], known: &[bool], w: usize, h: usize, rounds: usize) {
    let n = known.iter().filter(|k| **k).count();
    let mut mean = [0f32; 3];
    v.iter().zip(known).filter(|x| *x.1).for_each(|(p, _)| (0..3).for_each(|c| mean[c] += p[c] / n.max(1) as f32));
    v.iter_mut().zip(known).filter(|x| !*x.1).for_each(|(p, _)| *p = mean);
    if n == 0 || n == v.len() {
        return;
    }
    for _ in 0..rounds {
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if known[i] {
                    continue;
                }
                let near = [i - (x > 0) as usize, i + (x + 1 < w) as usize, if y > 0 { i - w } else { i }, if y + 1 < h { i + w } else { i }];
                v[i] = std::array::from_fn(|c| near.iter().map(|n| v[*n][c]).sum::<f32>() / 4.0);
            }
        }
    }
}

type Network = Arc<TypedSimplePlan>;

fn network() -> Option<&'static Network> {
    static NET: OnceLock<Option<Network>> = OnceLock::new();
    NET.get_or_init(|| {
        let bytes = |n| InferenceFact::dt_shape(u8::datum_type(), tvec!(1, n, SIDE, SIDE));
        let m = tract_onnx::onnx().model_for_read(&mut &MODEL[..]).ok()?;
        m.with_input_fact(0, bytes(3)).ok()?.with_input_fact(1, bytes(1)).ok()?.into_optimized().ok()?.into_runnable().ok()
    })
    .as_ref()
}

/// Smooth colours everywhere that agree with `d` in these places, except where `kept` says that
/// nobody will look. Coarse, so that they reach across large holes.
fn across(d: &[[f32; 3]], from: &[bool], kept: &[bool], w: usize, h: usize) -> Vec<[f32; 3]> {
    let k = (w.max(h) / 48).max(1);
    let (sw, sh) = (w.div_ceil(k), h.div_ceil(k));
    let (mut coarse, mut some) = (vec![[0f32; 3]; sw * sh], vec![0f32; sw * sh]);
    for i in (0..w * h).filter(|i| from[*i]) {
        let j = i / w / k * sw + i % w / k;
        some[j] += 1.0;
        (0..3).for_each(|c| coarse[j][c] += d[i][c]);
    }
    coarse.iter_mut().zip(&some).for_each(|(v, n)| *v = v.map(|v| v / n.max(1.0)));
    spread(&mut coarse, &some.iter().map(|n| *n > 0.0).collect::<Vec<_>>(), sw, sh, 200);
    (0..w * h)
        .map(|i| {
            if kept[i] {
                return [0.0; 3];
            }
            let at = |v: usize, n: usize| ((v as f32 + 0.5) / k as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let (u, v) = (at(i % w, sw), at(i / w, sh));
            let (a, b) = (u as usize, v as usize);
            let (a1, b1) = ((a + 1).min(sw - 1), (b + 1).min(sh - 1));
            std::array::from_fn(|c| {
                let mix = |p: f32, q: f32, k: f32| p + (q - p) * k;
                let row = |b: usize| mix(coarse[b * sw + a][c], coarse[b * sw + a1][c], u - a as f32);
                mix(row(b), row(b1), v - b as f32)
            })
        })
        .collect()
}

/// Makes up what is in the unknown places of a picture. `needed` are those that will be seen.
fn imagine(d: &mut [[f32; 3]], known: &[bool], needed: &[bool], w: usize, h: usize) {
    let holes = || (0..w * h).filter(|i| needed[*i] && !known[*i]);
    let Some([x, y, bw, bh]) = around(holes().map(|i| ((i % w) as f32, (i / w) as f32))) else {
        return spread(d, known, w, h, 1);
    };
    // Something smooth everywhere first.
    let smooth = across(d, known, known, w, h);
    (0..w * h).filter(|i| !known[*i]).for_each(|i| d[i] = smooth[i]);
    let Some(net) = network() else { return };
    // A square with as much around the hole as fits.
    let side = (bw.max(bh) * 2.2).max(160.0);
    let (cx, cy) = (x + bw / 2.0, y + bh / 2.0);
    let left = if side >= w as f32 { (w as f32 - side) / 2.0 } else { (cx - side / 2.0).clamp(0.0, w as f32 - side) };
    let top = if side >= h as f32 { (h as f32 - side) / 2.0 } else { (cy - side / 2.0).clamp(0.0, h as f32 - side) };
    let step = side / SIDE as f32;
    let (mut img, mut mask) = (vec![0u8; 3 * SIDE * SIDE], vec![0u8; SIDE * SIDE]);
    for v in 0..SIDE {
        for u in 0..SIDE {
            let (x, y) = (left + (u as f32 + 0.5) * step, top + (v as f32 + 0.5) * step);
            if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
                continue;
            }
            let i = y as usize * w + x as usize;
            if known[i] {
                mask[v * SIDE + u] = 255;
                (0..3).for_each(|c| img[(c * SIDE + v) * SIDE + u] = d[i][c].clamp(0.0, 255.0) as u8);
            }
        }
    }
    let run = || -> TractResult<Vec<u8>> {
        let img = Tensor::from_shape(&[1, 3, SIDE, SIDE], &img)?;
        let mask = Tensor::from_shape(&[1, 1, SIDE, SIDE], &mask)?;
        let out = net.run(tvec!(img.into(), mask.into()))?[0].clone().into_tensor();
        Ok(out.try_as_plain_ram()?.as_slice::<u8>()?.to_vec())
    };
    let Some(out) = run().ok().filter(|o| o.len() == 3 * SIDE * SIDE) else { return };
    let rgb: Vec<u8> = (0..SIDE * SIDE).flat_map(|i| [out[i], out[SIDE * SIDE + i], out[2 * SIDE * SIDE + i]]).collect();
    for i in (0..w * h).filter(|i| !known[*i]) {
        let (u, v) = (((i % w) as f32 + 0.5 - left) / step, ((i / w) as f32 + 0.5 - top) / step);
        if u >= 0.0 && v >= 0.0 && u < SIDE as f32 && v < SIDE as f32 {
            d[i] = pick(&rgb, (SIDE, SIDE), 3, u, v);
        }
    }
    // Its colours are a little off. Shift them so that they meet what is around the hole.
    let mut off = vec![[0f32; 3]; w * h];
    let mut edge = vec![false; w * h];
    for i in (0..w * h).filter(|i| !known[*i]) {
        let (x, y) = (i % w, i / w);
        let near = [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i.wrapping_sub(w)), (y + 1 < h).then_some(i + w)];
        if let Some(n) = near.into_iter().flatten().find(|n| known[*n]) {
            off[i] = std::array::from_fn(|c| d[n][c] - d[i][c]);
            edge[i] = true;
        }
    }
    let off = across(&off, &edge, known, w, h);
    for i in (0..w * h).filter(|i| !known[*i]) {
        d[i] = std::array::from_fn(|c| (d[i][c] + off[i][c]).clamp(0.0, 255.0));
    }
}

/// What was read of a frame.
struct Seen {
    t: Time,
    /// From the frame before.
    step: Move,
    small: Small,
    big: Option<Image>,
    /// Where the thing is, if it is in the picture.
    thing: Option<Move>,
}

/// The end of the part before: its background, and from there to its last frame.
type Before = Option<(Arc<Plate>, Move)>;

/// Puts the background of some frames of one shot together.
fn assemble(seen: &[Seen], painted: &Painted, aspect: f32, before: &Before) -> Option<(Plate, Move)> {
    // Where the camera was, seen from the middle frame.
    let middle = seen.len() / 2;
    let mut cameras = vec![STILL];
    for s in &seen[1..] {
        cameras.push(cameras.last().unwrap().then(&s.step));
    }
    let origin = cameras[middle].back();
    cameras.iter_mut().for_each(|c| *c = origin.then(c));
    let (hw, hh) = (aspect / 2.0, 0.5);
    let swept = seen.iter().zip(&cameras).filter_map(|(s, c)| Some((s.thing?, c.back()))).flat_map(|(m, back)| {
        corners(painted.area).map(|p| {
            let (x, y) = m.at(p);
            back.at((x.clamp(-hw, hw), y.clamp(-hh, hh)))
        })
    });
    let nothing = || Plate {
        img: Arc::new(Image::new(1, 1, 0, vec![0; 4])),
        area: [0.0, 0.0, 1.0, 1.0],
        moments: seen.iter().map(|s| (s.t, Moment { plate: STILL, thing: STILL, tints: vec![] })).collect(),
    };
    let last = *cameras.last()?;
    let Some(area) = around(swept).filter(|a| a[2] > 0.0 && a[3] > 0.0) else { return Some((nothing(), last)) };
    let area = wider(area, area[2].max(area[3]) * 0.35 + 0.04);
    if area[2].max(area[3]) > 12.0 {
        return Some((nothing(), last)); // The camera was measured wrongly.
    }
    let looks: Vec<(&Image, &Move, Option<Move>)> = seen.iter().zip(&cameras).filter_map(|(s, c)| Some((s.big.as_ref()?, c, s.thing.map(|m| m.back())))).collect();
    let k = (looks.first()?.0.height as f32).min(PLATE / area[2].max(area[3]));
    let (w, h) = (((area[2] * k) as usize).max(8), ((area[3] * k) as usize).max(8));
    let place = |x: usize, y: usize| (area[0] + (x as f32 + 0.5) / k, area[1] + (y as f32 + 0.5) / k);

    let mut d = vec![[0f32; 3]; w * h];
    let mut known = vec![false; w * h];
    let mut needed = vec![false; w * h];
    let rows = h.div_ceil(std::thread::available_parallelism().map_or(2, |n| n.get()).min(4));
    std::thread::scope(|s| {
        for (n, ((d, known), needed)) in d.chunks_mut(rows * w).zip(known.chunks_mut(rows * w)).zip(needed.chunks_mut(rows * w)).enumerate() {
            let looks = &looks;
            s.spawn(move || {
                let mut list: Vec<[f32; 3]> = vec![];
                for i in 0..d.len() {
                    let p = place(i % w, n * rows + i / w);
                    list.clear();
                    for (img, camera, thing) in looks {
                        let q = camera.at(p);
                        if q.0.abs() >= hw || q.1.abs() >= hh {
                            continue;
                        }
                        if thing.is_some_and(|m| painted.at(m.at(q)) > 0.02) {
                            needed[i] = true;
                            continue;
                        }
                        let size = (img.width as usize, img.height as usize);
                        list.push(pick(&img.data, size, 4, (q.0 / aspect + 0.5) * size.0 as f32, (q.1 + 0.5) * size.1 as f32));
                    }
                    if !list.is_empty() {
                        // The most ordinary colour: what passed through for a moment is not it.
                        let m = list.len() / 2;
                        d[i] = std::array::from_fn(|c| {
                            list.sort_unstable_by(|a, b| a[c].total_cmp(&b[c]));
                            if list.len() % 2 == 1 { list[m][c] } else { (list[m - 1][c] + list[m][c]) / 2.0 }
                        });
                        known[i] = true;
                    }
                }
            });
        }
    });
    // Between the frames looked at, the thing covers places of its own.
    for (s, c) in seen.iter().zip(&cameras) {
        let Some(m) = s.thing else { continue };
        let Some([x, y, aw, ah]) = around(corners(painted.area).map(|p| c.back().at(m.at(p))).into_iter()) else { continue };
        let back = m.back();
        let span = |from: f32, len: f32, zero: f32, n: usize| (((from - zero) * k).max(0.0) as usize).min(n)..(((from + len - zero) * k).max(0.0) as usize + 1).min(n);
        for j in span(y, ah, area[1], h) {
            for i in span(x, aw, area[0], w) {
                needed[j * w + i] |= painted.at(back.at(c.at(place(i, j)))) > 0.02;
            }
        }
    }
    // What was found or made up a moment ago is better than making it up again.
    if let Some((old, end)) = before {
        let across = cameras[0].then(&end.then(&seen[0].step).back());
        let size = (old.img.width as usize, old.img.height as usize);
        let from = |i: usize| {
            let (x, y) = across.at(place(i % w, i / w));
            let (u, v) = ((x - old.area[0]) / old.area[2], (y - old.area[1]) / old.area[3]);
            ((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v)).then(|| pick(&old.img.data, size, 4, u * size.0 as f32, v * size.1 as f32))
        };
        let (mut off, mut n) = (0f32, 0f32);
        for i in (0..w * h).step_by(37).filter(|i| known[*i]) {
            if let Some(c) = from(i) {
                off += (0..3).map(|j| (c[j] - d[i][j]).abs()).sum::<f32>() / 3.0;
                n += 1.0;
            }
        }
        if n > 20.0 && off / n < 14.0 {
            for i in (0..w * h).filter(|i| !known[*i]).collect::<Vec<_>>() {
                if let Some(c) = from(i) {
                    (d[i], known[i]) = (c, true);
                }
            }
        }
    }
    imagine(&mut d, &known, &needed, w, h);
    let img = Image::new(w as u32, h as u32, 0, d.iter().flat_map(|c| [c[0].round() as u8, c[1].round() as u8, c[2].round() as u8, 255]).collect());
    let moments = seen
        .iter()
        .zip(&cameras)
        .map(|(s, camera)| {
            let tints = s.thing.map(|m| tints(&s.small, &img, area, painted, &m, camera, aspect)).unwrap_or_default();
            (s.t, Moment { plate: *camera, thing: s.thing.unwrap_or(STILL), tints })
        })
        .collect();
    Some((Plate { img: Arc::new(img), area, moments }, last))
}

/// How the frame's colours differ from the background's around the thing, continued across it.
fn tints(small: &Small, plate: &Image, area: Area, painted: &Painted, thing: &Move, camera: &Move, aspect: f32) -> Vec<u8> {
    let back = camera.back();
    let mut v = vec![[0f32; 3]; TINTS * TINTS];
    let mut known = vec![false; TINTS * TINTS];
    let a = painted.area;
    for i in 0..TINTS * TINTS {
        let (mut sum, mut n) = ([0f32; 3], 0f32);
        for j in 0..16 {
            let u = ((i % TINTS) as f32 + (j % 4) as f32 / 4.0 + 0.125) / TINTS as f32;
            let w = ((i / TINTS) as f32 + (j / 4) as f32 / 4.0 + 0.125) / TINTS as f32;
            let p = (a[0] + u * a[2], a[1] + w * a[3]);
            // A pixel of the small picture around it must not show any of the thing.
            let e = 1.2 / small.h as f32;
            if [(0.0, 0.0), (e, 0.0), (-e, 0.0), (0.0, e), (0.0, -e)].iter().any(|o| painted.at((p.0 + o.0, p.1 + o.1)) > 0.02) {
                continue;
            }
            let q = thing.at(p);
            if q.0.abs() >= aspect / 2.0 || q.1.abs() >= 0.5 {
                continue;
            }
            let b = back.at(q);
            let (pu, pv) = ((b.0 - area[0]) / area[2], (b.1 - area[1]) / area[3]);
            if !(0.0..1.0).contains(&pu) || !(0.0..1.0).contains(&pv) {
                continue;
            }
            let now = pick(&small.d, (small.w, small.h), 3, (q.0 / aspect + 0.5) * small.w as f32, (q.1 + 0.5) * small.h as f32);
            let was = pick(&plate.data, (plate.width as usize, plate.height as usize), 4, pu * plate.width as f32, pv * plate.height as f32);
            (0..3).for_each(|c| sum[c] += now[c] - was[c]);
            n += 1.0;
        }
        if n > 0.0 {
            (v[i], known[i]) = (sum.map(|s| s / n), true);
        }
    }
    spread(&mut v, &known, TINTS, TINTS, 80);
    v.iter().flatten().map(|v| (v / 2.0 + 128.0).round().clamp(0.0, 255.0) as u8).collect()
}

/// Says in a file that this part of the video has no frames.
const NOTHING: Time = -3;

fn pack(plates: &[Arc<Plate>], last: &Move) -> Vec<(Time, Vec<u8>)> {
    let numbers = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    if plates.is_empty() {
        return vec![(NOTHING, vec![])];
    }
    let mut out = vec![];
    for p in plates {
        let head = [&p.area[..], &last.0, &[p.img.width as f32, p.img.height as f32]].concat();
        out.push((-1, numbers(&head)));
        let rgb: Vec<u8> = p.img.data.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
        out.push((-2, miniz_oxide::deflate::compress_to_vec(&rgb, 3)));
        for (t, m) in &p.moments {
            out.push((*t, [numbers(&m.plate.0), numbers(&m.thing.0), m.tints.clone()].concat()));
        }
    }
    out
}

fn unpack(list: Vec<(Time, Vec<u8>)>) -> Option<(Vec<Arc<Plate>>, Move)> {
    fn numbers<const N: usize>(b: &[u8]) -> Option<[f32; N]> {
        let v: Vec<f32> = b.get(..N * 4)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        v.iter().all(|v| v.is_finite()).then(|| v.try_into().ok())?
    }
    let mut plates: Vec<Plate> = vec![];
    let mut last = STILL;
    if list.first().is_some_and(|l| l.0 == NOTHING) {
        return Some((vec![], last));
    }
    let mut size = (0, 0);
    for (t, b) in list {
        match t {
            -1 => {
                let [x, y, w, h, l0, l1, l2, l3, pw, ph] = numbers::<10>(&b)?;
                if !(1.0..=PLATE + 1.0).contains(&pw) || !(1.0..=PLATE + 1.0).contains(&ph) || w <= 0.0 || h <= 0.0 {
                    return None;
                }
                (last, size) = (Move([l0, l1, l2, l3]), (pw as u32, ph as u32));
                plates.push(Plate { img: Arc::new(Image::new(1, 1, 0, vec![0; 4])), area: [x, y, w, h], moments: vec![] });
            }
            -2 => {
                let n = (size.0 * size.1 * 3) as usize;
                let rgb = miniz_oxide::inflate::decompress_to_vec_with_limit(&b, n).ok().filter(|v| v.len() == n)?;
                plates.last_mut()?.img = Arc::new(Image::new(size.0, size.1, 0, rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect()));
            }
            _ => {
                let tints = b.get(32..)?.to_vec();
                if !tints.is_empty() && tints.len() != TINTS * TINTS * 3 {
                    return None;
                }
                plates.last_mut()?.moments.push((t, Moment { plate: Move(numbers(&b)?), thing: Move(numbers(&b[16..])?), tints }));
            }
        }
    }
    (!plates.is_empty() && plates.iter().all(|p| !p.moments.is_empty())).then(|| (plates.into_iter().map(Arc::new).collect(), last))
}

/// Works out all that is behind what was painted over in `c`, between two moments of its file.
/// `moves` is how the camera moved, frame by frame. Nothing if it was stopped.
pub fn work_out(a: &Asset, c: &Clip, (from, to): (Time, Time), moves: &[(Time, [f32; 4])], cache: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Option<Behind>> {
    let aspect = a.width.max(1) as f32 / a.height.max(1) as f32;
    let painted = Painted::new(&c.props.erase, aspect).ok_or("nothing is painted over")?;
    let key = key(c);
    let file = |n: i64| cache.join(format!("{}.{n}.{key:016x}.behind", a.id));
    let parts: Vec<i64> = if a.kind == AssetKind::Image { vec![0] } else { (from / PART..=to / PART).collect() };
    let had: Vec<_> = parts.iter().map(|n| fetch(&file(*n)).and_then(unpack)).collect();
    // Where the thing is, for the parts that are not known yet.
    let missing = |i: &usize| had[*i].is_none();
    let spots = match ((0..parts.len()).find(missing), (0..parts.len()).rfind(missing)) {
        (Some(i), Some(j)) if c.props.erase_moves && a.kind == AssetKind::Video => {
            let (x, y) = (painted.middle.0 / aspect + 0.5, painted.middle.1 + 0.5);
            let span = ((parts[i] * PART).max(from), ((parts[j] + 1) * PART).min(to));
            let at = c.props.erase_at.min(a.duration - 1);
            let list = follow::track(a, at, (x.clamp(0.01, 0.99), y.clamp(0.01, 0.99)), (span.0.min(at), span.1.max(at)), stop, &|x| progress(x * 0.4))?;
            Some(list.into_iter().map(|(t, s)| {
                let grow = Move::of([0.0, 0.0, s.turn.to_radians(), s.size.max(0.01).ln()]);
                let (cx, cy) = grow.at(painted.middle);
                (t, Move([grow.0[0], grow.0[1], (s.x - 0.5) * aspect - cx, s.y - 0.5 - cy]))
            }).collect::<Vec<_>>())
        }
        _ => None,
    };
    let thing = |t: Time| -> Option<Move> {
        let Some(list) = &spots else { return Some(STILL) };
        let i = list.partition_point(|s| s.0 <= t + SLOP);
        let (a, b) = (i.checked_sub(1).map(|i| list[i]), list.get(i));
        match (a, b) {
            (Some(a), _) if t - a.0 < FLICKS / 50 => Some(a.1),
            // Lost for a moment: evenly on to where it is seen again.
            (Some(a), Some(b)) if b.0 - a.0 < FLICKS => {
                let k = (t - a.0) as f32 / (b.0 - a.0) as f32;
                Some(Move(std::array::from_fn(|i| a.1.0[i] + (b.1.0[i] - a.1.0[i]) * k)))
            }
            (Some(a), None) if t - a.0 < FLICKS / 4 => Some(a.1),
            (None, Some(b)) if b.0 - t < FLICKS / 4 => Some(b.1),
            _ => None,
        }
    };
    let mut plates = vec![];
    let mut before: Before = None;
    let all = parts.len() as f32;
    for (i, (n, had)) in parts.iter().zip(had).enumerate() {
        if let Some((list, last)) = had {
            before = list.last().map(|p| (p.clone(), last));
            plates.extend(list);
            continue;
        }
        let part = |x: f32| progress(0.4 + 0.6 * (i as f32 + x) / all);
        let mut seen: Vec<Seen> = vec![];
        let start = n * PART;
        let mut read = |t: Time, img: Image| -> Res<bool> {
            part((t - start) as f32 / PART as f32 * 0.7);
            let img = img.upright();
            let near = moves.partition_point(|m| m.0 < t - SLOP);
            let step = moves.get(near).filter(|m| m.0 <= t + SLOP).map_or(STILL, |m| Move::of(m.1));
            let close = seen.iter().rev().find(|s| s.big.is_some()).is_none_or(|s| t - s.t >= PART / LOOKS);
            seen.push(Seen { t, step, small: Small::of(&img), big: close.then_some(img), thing: thing(t) });
            Ok(!stop())
        };
        let done = if a.kind == AssetKind::Image { read(0, media::still(a, (BIG, BIG))?)? } else { media::frames(&a.path, (BIG, BIG), start, start + PART, &mut read)? };
        if !done {
            return Ok(None);
        }
        // Another shot has another background.
        let steps: Vec<f32> = seen.windows(2).map(|s| s[1].small.apart(&s[0].small)).collect();
        let usual = steps.iter().sum::<f32>() / steps.len().max(1) as f32;
        let mut made = vec![];
        let mut last = STILL;
        let mut from = 0;
        for end in 1..=seen.len() {
            if end < seen.len() && !(steps[end - 1] > 0.12 && steps[end - 1] > usual * 4.0) {
                continue;
            }
            if from > 0 || plates.is_empty() {
                before = None;
            }
            // Every shot needs a frame to look at closely.
            if seen[from..end].iter().any(|s| s.big.is_some())
                && let Some((p, l)) = assemble(&seen[from..end], &painted, aspect, &before)
            {
                let p = Arc::new(p);
                last = l;
                before = Some((p.clone(), l));
                made.push(p);
            }
            from = end;
            if stop() {
                return Ok(None);
            }
            part(0.7 + 0.3 * end as f32 / seen.len() as f32);
        }
        store(&file(*n), &pack(&made, &last))?;
        plates.extend(made);
    }
    Ok(Some(Behind { painted, plates }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_add_up_and_go_back() {
        let (a, b) = (Move::of([0.1, -0.05, 0.2, 0.1]), Move::of([-0.3, 0.2, -0.5, -0.2]));
        let p = (0.4, -0.3);
        let (q, r) = (a.then(&b).at(p), b.at(a.at(p)));
        assert!((q.0 - r.0).abs() < 1e-5 && (q.1 - r.1).abs() < 1e-5);
        let o = a.back().at(a.at(p));
        assert!((o.0 - p.0).abs() < 1e-5 && (o.1 - p.1).abs() < 1e-5);
    }

    fn colour(x: f32, y: f32) -> [u8; 3] {
        [(128.0 + 90.0 * (x * 9.0).sin()) as u8, (128.0 + 90.0 * (y * 11.0).cos()) as u8, (128.0 + 60.0 * ((x + y) * 7.0).sin()) as u8]
    }

    /// A dark thing passes over a pattern while the camera pans and the light changes.
    fn film(moving: bool) -> (Vec<Seen>, Painted, f32) {
        let (w, h) = (320usize, 180usize);
        let aspect = w as f32 / h as f32;
        let painted = Painted::new(&[Stroke { size: 0.2, points: vec![[-0.5, 0.0], [-0.4, 0.0]] }], aspect).unwrap();
        let seen = (0..40).map(|i| {
            let pan = i as f32 * 0.002;
            let thing = Move([1.0, 0.0, if moving { i as f32 * 0.02 } else { 0.0 }, 0.0]);
            let back = thing.back();
            let light = i / 2;
            let d = (0..w * h).flat_map(|j| {
                let q = (((j % w) as f32 + 0.5) / h as f32 - aspect / 2.0, ((j / w) as f32 + 0.5) / h as f32 - 0.5);
                if painted.at(back.at(q)) > 0.5 { return [10, 10, 10, 255] }
                let [r, g, b] = colour(q.0 - pan, q.1).map(|v| v + light as u8);
                [r, g, b, 255]
            }).collect();
            let img = Image::new(w as u32, h as u32, 0, d);
            Seen { t: i as Time * FLICKS / 30, step: Move([1.0, 0.0, 0.002, 0.0]), small: Small::of(&img), big: (i % 3 == 0).then_some(img), thing: Some(thing) }
        }).collect();
        (seen, painted, aspect)
    }

    /// What is drawn at a place of a frame.
    fn drawn(g: &Gone, q: (f32, f32)) -> [f32; 3] {
        let at = |m: [f32; 4], k: (f32, f32)| {
            let p = Move(m).at(q);
            (p.0 * k.0, p.1 * k.1)
        };
        let [a, b, k] = g.places;
        let (p, m) = (at(a, (k[0], k[1])), at(b, (k[2], k[3])));
        let look = |i: &Image, p: (f32, f32)| pick(&i.data, (i.width as usize, i.height as usize), 4, p.0 * i.width as f32, p.1 * i.height as f32);
        let (c, t) = (look(&g.plate, p), look(&g.tints, m));
        std::array::from_fn(|i| c[i] + (t[i] - 128.0) * 2.0)
    }

    #[test]
    fn what_was_seen_at_other_moments_comes_back() {
        let (seen, painted, aspect) = film(true);
        let (plate, last) = assemble(&seen, &painted, aspect, &None).unwrap();
        let (plates, again) = unpack(pack(&[Arc::new(plate)], &last)).unwrap();
        assert_eq!(again, last);
        let b = Behind { painted, plates };
        let mut worst = 0f32;
        for i in [0usize, 13, 39] {
            let g = b.at(i as Time * FLICKS / 30).unwrap();
            for (x, y) in [(0.0, 0.0), (0.05, 0.05), (-0.05, -0.06)] {
                let q = (b.painted.middle.0 + i as f32 * 0.02 + x, y);
                let want = colour(q.0 - i as f32 * 0.002, q.1).map(|v| v as f32 + (i / 2) as f32);
                let got = drawn(&g, q);
                worst = (0..3).fold(worst, |w, c| w.max((got[c] - want[c]).abs()));
            }
        }
        assert!(worst < 14.0, "off by {worst}");
    }

    #[test]
    fn what_was_never_seen_is_made_up_from_around_it() {
        let (mut seen, painted, aspect) = film(false);
        seen.iter_mut().for_each(|s| s.step = STILL);
        let one = vec![seen.swap_remove(0)];
        let (plate, _) = assemble(&one, &painted, aspect, &None).unwrap();
        let b = Behind { painted, plates: vec![Arc::new(plate)] };
        let g = b.at(0).unwrap();
        let c = drawn(&g, b.painted.middle);
        assert!(c.iter().all(|v| *v > 40.0), "still dark: {c:?}");
    }

    #[test]
    fn damaged_files_are_refused() {
        assert!(unpack(vec![]).is_none());
        assert!(unpack(vec![(-1, vec![0; 40])]).is_none());
        assert!(unpack(vec![(-1, vec![255; 40]), (0, vec![0; 32])]).is_none());
        assert!(unpack(vec![(-2, vec![1, 2, 3])]).is_none());
        assert!(unpack(vec![(5, vec![0; 3])]).is_none());
    }
}
