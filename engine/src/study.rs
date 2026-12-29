//! What can be learned from a video's pictures ahead of time: where people are and how
//! the camera moved. Results are cached per ten seconds of footage, so only the parts a
//! project uses are ever looked at. Preview and export read the same tables.

use crate::erase::{Behind, Gone};
use crate::media::{self, Image};
use crate::model::*;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tract_onnx::prelude::*;

type Res<T> = Result<T, String>;

const CHUNK: Time = 10 * FLICKS;
/// The network's picture size, and the size of the masks it returns.
pub const SIDE: usize = 256;
/// Footage around a clip that a transition may still show.
const AROUND: Time = 3 * FLICKS;
const SLOP: Time = FLICKS / 1000;

/// A mask per frame: 0 is background, 255 a person. Deflated.
#[derive(Default)]
pub struct Masks(Vec<(Time, Vec<u8>)>);
/// The faces in each frame, packed.
pub type Faces = Vec<(Time, Vec<u8>)>;
/// The body in each frame; nothing where there is none.
pub type Bodies = Vec<(Time, Vec<u8>)>;
/// Motion since the previous frame, about the picture's centre: across and down in
/// picture heights, clockwise angle, and natural logarithm of the growth.
type Moves = Vec<(Time, [f32; 4])>;

/// Where to look in the picture so that the camera seems steady: `[a, b, x, y]` maps
/// `q` to `(a·q.x - b·q.y + x, b·q.x + a·q.y + y)`, in picture heights from the centre.
pub struct Steady(Vec<(Time, [f32; 4])>);

#[derive(Default)]
struct Found {
    masks: HashMap<(String, i64), Arc<Masks>>,
    moves: HashMap<(String, i64), Arc<Moves>>,
    faces: HashMap<(String, i64), Arc<Faces>>,
    bodies: HashMap<(String, i64), Arc<Bodies>>,
    /// By clip, with what it was made for. While that changes, the old one still helps.
    steady: HashMap<String, (u64, Arc<Steady>)>,
    /// Likewise what is behind things that were taken out, and the part of the file it is for.
    behind: HashMap<String, (u64, (Time, Time), Arc<Behind>)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    People,
    Motion,
    Faces,
    Bodies,
    /// What is behind something painted over; see `erase::key`.
    Behind(u64),
}

pub fn wants_faces(c: &Clip) -> bool {
    c.props.face != [0.0; 5] || c.props.makeup != [0.0; 4]
}

fn wants_behind(c: &Clip) -> bool {
    !c.props.erase.is_empty()
}

pub fn wants_body(c: &Clip) -> bool {
    c.props.body != [0.0; 6]
}

/// What a clip asks to be found out.
fn kinds(p: &Project, c: &Clip) -> impl Iterator<Item = Kind> {
    let film = asset_of(p, c).is_some_and(|a| a.kind == AssetKind::Video);
    [
        (c.props.cutout || c.props.portrait > 0.0, Kind::People),
        (wants_steady(p, c) || (wants_behind(c) && film), Kind::Motion),
        (wants_faces(c), Kind::Faces),
        (wants_body(c), Kind::Bodies),
        (wants_behind(c), Kind::Behind(if wants_behind(c) { crate::erase::key(c) } else { 0 })),
    ]
    .into_iter().filter(|k| k.0).map(|k| k.1)
}

#[derive(Default, Clone)]
pub struct Studies(Arc<Mutex<Found>>);

fn asset_of<'a>(p: &'a Project, c: &Clip) -> Option<&'a Asset> {
    let Content::Media { asset, .. } = &c.content else { return None };
    p.assets.get(asset).filter(|a| a.kind != AssetKind::Audio)
}

pub fn wants_steady(p: &Project, c: &Clip) -> bool {
    c.props.stabilise > 0.0
        && asset_of(p, c).is_some_and(|a| a.kind == AssetKind::Video)
        && matches!(c.content, Content::Media { frozen: false, .. })
}

/// Which studies a project asks for. While this stays the same, work under way is useful.
pub fn wanted(p: &Project) -> HashSet<(String, Kind)> {
    p.every_clip()
        .map(|c| c.0)
        .filter_map(|c| Some((asset_of(p, c)?.id.clone(), c)))
        .flat_map(|(id, c)| kinds(p, c).map(move |k| (id.clone(), k)))
        .collect()
}

/// The part of the source a clip can show.
fn span(a: &Asset, c: &Clip) -> (Time, Time) {
    if a.kind == AssetKind::Image {
        return (0, 0);
    }
    let (x, y) = (c.source_time(c.start), c.source_time(c.end()));
    let last = (a.duration - 1).max(0);
    if a.repeats {
        return (0, last);
    }
    ((x.min(y) - AROUND).clamp(0, last), (x.max(y) + AROUND).clamp(0, last))
}

fn steady_key(c: &Clip) -> u64 {
    let mut h = DefaultHasher::new();
    if let Content::Media { asset, source_in, speed, curve, reversed, .. } = &c.content {
        (asset, source_in, speed.to_bits(), reversed, c.duration, c.props.stabilise.to_bits()).hash(&mut h);
        curve.iter().flatten().for_each(|v| v.to_bits().hash(&mut h));
    }
    h.finish()
}

fn at<T>(list: &[(Time, T)], t: Time) -> Option<&(Time, T)> {
    list[..list.partition_point(|x| x.0 <= t + SLOP)].last()
}

/// The part whose frame is on screen at `t`.
fn shown<T>(parts: &HashMap<(String, i64), Arc<T>>, list: impl Fn(&T) -> &[(Time, Vec<u8>)], asset: &str, t: Time) -> Option<Arc<T>> {
    let get = |n: i64| parts.get(&(asset.to_string(), n)).filter(|m| !list(m).is_empty());
    let n = t / CHUNK;
    // Just after a boundary the last frame before it is still on screen.
    match get(n).filter(|m| list(m)[0].0 <= t + SLOP) {
        Some(m) => Some(m.clone()),
        None => get(n - 1).or_else(|| get(n)).cloned(),
    }
}

impl Studies {
    /// The mask for source time `t` as a picture whose every channel is the mask.
    pub fn mask(&self, asset: &str, t: Time) -> Option<Image> {
        let part = {
            let f = self.0.lock().unwrap();
            shown(&f.masks, |m| &m.0, asset, t)?
        };
        let packed = &at(&part.0, t).or(part.0.first())?.1;
        let m = miniz_oxide::inflate::decompress_to_vec_with_limit(packed, SIDE * SIDE).ok()?;
        if m.len() != SIDE * SIDE {
            return None;
        }
        Some(Image::new(SIDE as u32, SIDE as u32, 0, m.iter().flat_map(|v| [*v; 4]).collect()))
    }

    pub fn faces(&self, asset: &str, t: Time) -> Vec<crate::face::Face> {
        let part = {
            let f = self.0.lock().unwrap();
            shown(&f.faces, |m| &m[..], asset, t)
        };
        let Some(part) = part else { return vec![] };
        at(&part, t).or(part.first()).map(|f| crate::face::Face::unpack(&f.1)).unwrap_or_default()
    }

    pub fn body(&self, asset: &str, t: Time) -> Option<crate::body::Body> {
        let part = {
            let f = self.0.lock().unwrap();
            shown(&f.bodies, |m| &m[..], asset, t)?
        };
        crate::body::Body::unpack(&at(&part, t).or(part.first())?.1)
    }

    /// What to draw where something was taken out.
    pub fn gone(&self, c: &Clip, t: Time) -> Option<Gone> {
        let b = self.0.lock().unwrap().behind.get(&c.id)?.2.clone();
        b.at(t)
    }

    pub fn steady(&self, c: &Clip, t: Time) -> Option<[f32; 4]> {
        let s = self.0.lock().unwrap().steady.get(&c.id)?.1.clone();
        at(&s.0, t).or(s.0.first()).map(|x| x.1)
    }

    pub fn clear(&self) {
        *self.0.lock().unwrap() = Default::default();
    }
    pub fn forget(&self, asset: &str) {
        let mut f = self.0.lock().unwrap();
        f.masks.retain(|k, _| k.0 != asset);
        f.moves.retain(|k, _| k.0 != asset);
        f.faces.retain(|k, _| k.0 != asset);
        f.bodies.retain(|k, _| k.0 != asset);
        f.steady.clear();
        f.behind.clear();
    }

    /// Works out whatever the clips of `p` need and is not known yet. `progress` hears
    /// 0..1. Returns whether anything changed; `stop` ends early.
    pub fn prepare(&self, p: &Project, cache: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<bool> {
        // Preview and export may both ask; they must not write the same file at once.
        static ONE: Mutex<()> = Mutex::new(());
        let _turn = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let clips = || p.every_clip().filter(|c| c.1).map(|c| c.0);
        let mut jobs: Vec<(&Asset, i64, Kind)> = vec![];
        for c in clips() {
            let Some(a) = asset_of(p, c).filter(|a| Path::new(&a.path).is_file()) else { continue };
            let (from, to) = span(a, c);
            for n in from / CHUNK..=to / CHUNK {
                jobs.extend(kinds(p, c).filter(|k| !matches!(k, Kind::Behind(_))).map(|k| (a, n, k)));
            }
        }
        let mut seen = HashSet::new();
        jobs.retain(|(a, n, kind)| seen.insert((&a.id, *n, *kind)));
        {
            let mut f = self.0.lock().unwrap();
            let needed = |k: &(String, i64), kind| seen.contains(&(&k.0, k.1, kind));
            f.masks.retain(|k, _| needed(k, Kind::People));
            f.moves.retain(|k, _| needed(k, Kind::Motion));
            f.faces.retain(|k, _| needed(k, Kind::Faces));
            f.bodies.retain(|k, _| needed(k, Kind::Bodies));
            let ids: HashSet<&String> = clips().filter(|c| wants_steady(p, c)).map(|c| &c.id).collect();
            f.steady.retain(|k, _| ids.contains(k));
            let ids: HashSet<&String> = clips().filter(|c| wants_behind(c)).map(|c| &c.id).collect();
            f.behind.retain(|k, _| ids.contains(k));
            jobs.retain(|(a, n, kind)| {
                let k = (a.id.clone(), *n);
                !match kind {
                    Kind::People => f.masks.contains_key(&k),
                    Kind::Motion => f.moves.contains_key(&k),
                    Kind::Faces => f.faces.contains_key(&k),
                    Kind::Bodies => f.bodies.contains_key(&k),
                    Kind::Behind(_) => true,
                }
            });
        }
        let mut changed = false;
        let all = jobs.len() as f32;
        for (i, (a, n, kind)) in jobs.into_iter().enumerate() {
            let part = |x: f32| progress((i as f32 + x) / all);
            part(0.0);
            let key = (a.id.clone(), n);
            match kind {
                Kind::People => {
                    let Some(m) = masks(a, n, cache, stop, &part)? else { return Ok(changed) };
                    self.0.lock().unwrap().masks.insert(key, Arc::new(m));
                }
                Kind::Motion => {
                    let Some(m) = moves(a, n, cache, stop, &part)? else { return Ok(changed) };
                    self.0.lock().unwrap().moves.insert(key, Arc::new(m));
                }
                Kind::Faces => {
                    let Some(m) = faces(a, n, cache, stop, &part)? else { return Ok(changed) };
                    self.0.lock().unwrap().faces.insert(key, Arc::new(m));
                }
                Kind::Bodies => {
                    let Some(m) = bodies(a, n, cache, stop, &part)? else { return Ok(changed) };
                    self.0.lock().unwrap().bodies.insert(key, Arc::new(m));
                }
                Kind::Behind(_) => {}
            }
            changed = true;
        }
        for c in clips().filter(|c| wants_steady(p, c)) {
            let key = steady_key(c);
            let mut f = self.0.lock().unwrap();
            if f.steady.get(&c.id).is_some_and(|s| s.0 == key) {
                continue;
            }
            let a = asset_of(p, c).ok_or("unknown media")?;
            let (from, to) = span(a, c);
            let steps: Moves = (from / CHUNK..=to / CHUNK)
                .filter_map(|n| f.moves.get(&(a.id.clone(), n)))
                .flat_map(|m| m.iter().copied())
                .filter(|m| (from..=to).contains(&m.0))
                .collect();
            let aspect = a.width.max(1) as f32 / a.height.max(1) as f32;
            let s = Steady(steady(&steps, c.props.stabilise, aspect));
            f.steady.insert(c.id.clone(), (key, Arc::new(s)));
            changed = true;
        }
        for c in clips().filter(|c| wants_behind(c)) {
            let Some(a) = asset_of(p, c).filter(|a| Path::new(&a.path).is_file()) else { continue };
            let (key, (from, to)) = (crate::erase::key(c), span(a, c));
            let moves: Moves = {
                let f = self.0.lock().unwrap();
                if f.behind.get(&c.id).is_some_and(|b| b.0 == key && b.1.0 <= from && b.1.1 >= to) {
                    continue;
                }
                (from / CHUNK..=to / CHUNK).filter_map(|n| f.moves.get(&(a.id.clone(), n))).flat_map(|m| m.iter().copied()).collect()
            };
            let Some(b) = crate::erase::work_out(a, c, (from, to), &moves, cache, stop, progress)? else { return Ok(changed) };
            self.0.lock().unwrap().behind.insert(c.id.clone(), (key, (from, to), Arc::new(b)));
            changed = true;
        }
        Ok(changed)
    }

    /// Where the people in a clip are: `[time from its start, across, down]`, 0..1.
    pub fn subject(&self, p: &Project, c: &Clip) -> Vec<(Time, f32, f32)> {
        let Some(a) = asset_of(p, c) else { return vec![] };
        let step = FLICKS / 10;
        (0..=c.duration / step)
            .filter_map(|i| {
                let t = i * step;
                let m = self.mask(&a.id, c.shown_time(c.start + t, p.frame(), a))?;
                let (mut n, mut x, mut y) = (0u64, 0u64, 0u64);
                for (i, v) in m.data.chunks_exact(4).enumerate().filter(|(_, v)| v[0] > 127) {
                    (n, x, y) = (n + v[0] as u64, x + (i % SIDE) as u64 * v[0] as u64, y + (i / SIDE) as u64 * v[0] as u64);
                }
                // Less than one part in two hundred is noise, not a person.
                let mean = |v: u64| (v as f32 / n as f32 + 0.5) / SIDE as f32;
                (n > (SIDE * SIDE * 255 / 200) as u64).then(|| (t, mean(x), mean(y)))
            })
            .collect()
    }
}

// ---------------------------------------------------------------- cache files

fn file(cache: &Path, a: &Asset, n: i64, kind: &str) -> PathBuf {
    cache.join(format!("{}.{n}.{kind}", a.id))
}

pub fn store(to: &Path, list: &[(Time, Vec<u8>)]) -> Res<()> {
    let mut out = vec![];
    for (t, b) in list {
        out.extend(t.to_le_bytes());
        out.extend((b.len() as u32).to_le_bytes());
        out.extend(b);
    }
    let tmp = to.with_extension("tmp");
    std::fs::write(&tmp, out)
        .and_then(|_| std::fs::rename(&tmp, to))
        .map_err(|e| format!("cannot write the cache: {e}"))
}

pub fn fetch(from: &Path) -> Option<Vec<(Time, Vec<u8>)>> {
    let b = std::fs::read(from).ok()?;
    let (mut rest, mut out) = (&b[..], vec![]);
    while !rest.is_empty() {
        let t = Time::from_le_bytes(rest.get(..8)?.try_into().ok()?);
        let n = u32::from_le_bytes(rest.get(8..12)?.try_into().ok()?) as usize;
        out.push((t, rest.get(12..)?.get(..n)?.to_vec()));
        rest = &rest[12 + n..];
    }
    Some(out)
}

/// Calls `see` with every frame of a chunk, and those shortly before it.
fn look(a: &Asset, n: i64, bound: (u32, u32), stop: &dyn Fn() -> bool, progress: &dyn Fn(f32), see: &mut dyn FnMut(Time, Image) -> Res<()>) -> Res<bool> {
    let from = n * CHUNK;
    if a.kind == AssetKind::Image {
        see(0, media::still(a, bound)?)?;
        return Ok(true);
    }
    media::frames(&a.path, bound, (from - FLICKS / 5).max(0), from + CHUNK, &mut |t, img| {
        progress(((t - from) as f32 / CHUNK as f32).clamp(0.0, 1.0));
        see(t, img)?;
        Ok(!stop())
    })
}

// ---------------------------------------------------------------- people

type Network = Arc<TypedSimplePlan>;

fn network() -> Res<&'static Network> {
    static NET: OnceLock<Res<Network>> = OnceLock::new();
    NET.get_or_init(|| {
        tract_onnx::onnx()
            .model_for_read(&mut &include_bytes!("../models/person.onnx")[..])
            .and_then(|m| m.into_optimized())
            .and_then(|m| m.into_runnable())
            .map_err(|e| format!("cannot start finding people: {e}"))
    })
    .as_ref()
    .map_err(|e| e.clone())
}

/// How likely each spot belongs to a person, 0..1.
pub(crate) fn people(img: Image) -> Res<Vec<f32>> {
    let img = img.upright();
    let (w, h) = (img.width as usize, img.height as usize);
    let mut x = vec![0f32; 3 * SIDE * SIDE];
    for v in 0..SIDE {
        for u in 0..SIDE {
            let at = |c: usize, n: usize| ((c as f32 + 0.5) * n as f32 / SIDE as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let (fx, fy) = (at(u, w), at(v, h));
            let (x0, y0) = (fx as usize, fy as usize);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (kx, ky) = (fx - x0 as f32, fy - y0 as f32);
            for c in 0..3 {
                let p = |x: usize, y: usize| img.data[(y * w + x) * 4 + c] as f32;
                let top = p(x0, y0) + (p(x1, y0) - p(x0, y0)) * kx;
                let low = p(x0, y1) + (p(x1, y1) - p(x0, y1)) * kx;
                x[(c * SIDE + v) * SIDE + u] = (top + (low - top) * ky) / 255.0;
            }
        }
    }
    let e = |e: TractError| format!("cannot find people: {e}");
    let x = Tensor::from_shape(&[1, 3, SIDE, SIDE], &x).map_err(e)?;
    let out = network()?.run(tvec!(x.into())).map_err(e)?;
    let plain = out[0].clone().into_tensor();
    let y = plain.try_as_plain_ram().map_err(e)?.as_slice::<f32>().map_err(e)?.to_vec();
    if y.len() == SIDE * SIDE { Ok(y) } else { Err("cannot find people".into()) }
}

/// The longer side of a sticker made from a picture.
const STICKER: u32 = 1024;

/// A picture's file as a PNG, or only the person in it with nothing around.
pub fn cut_out(path: &str, person: bool) -> Res<Vec<u8>> {
    let img = media::VideoDecoder::open(path, STICKER, STICKER)?.step()?.map(|x| x.1).ok_or("no picture could be decoded")?.upright();
    let (w, h) = (img.width as usize, img.height as usize);
    let mut data = img.data.clone();
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, w, h);
    if person {
        let light: Vec<f32> = data.chunks_exact(4).map(|p| (0.3 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32) / 255.0).collect();
        let coarse = people(img)?;
        let mask = sharpen(&enlarge(&coarse, w, h), &light, w, h);
        (x0, y0, x1, y1) = (w, h, 0, 0);
        let mut sure = 0;
        for (i, (p, m)) in data.chunks_exact_mut(4).zip(&mask).enumerate() {
            // Unsure places are cut, so that no haze stays around the person.
            let k = ((m - 0.35) / 0.4).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            p.iter_mut().for_each(|v| *v = (*v as f32 * k).round() as u8);
            if k > 0.5 {
                let (x, y) = (i % w, i / w);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                sure += 1;
            }
        }
        if sure * 200 < w * h {
            return Err("no person was found in this picture".into());
        }
        (x0, y0, x1, y1) = (x0.saturating_sub(4), y0.saturating_sub(4), (x1 + 4).min(w), (y1 + 4).min(h));
    }
    let rows: Vec<u8> = (y0..y1).flat_map(|y| data[(y * w + x0) * 4..(y * w + x1) * 4].iter().copied()).collect();
    let size = tiny_skia::IntSize::from_wh((x1 - x0) as u32, (y1 - y0) as u32).ok_or("the picture is empty")?;
    tiny_skia::Pixmap::from_vec(rows, size).ok_or("the picture is damaged")?.encode_png().map_err(|e| e.to_string())
}

/// A mask of the network at the size of the picture.
fn enlarge(m: &[f32], w: usize, h: usize) -> Vec<f32> {
    let at = |c: usize, n: usize| ((c as f32 + 0.5) * SIDE as f32 / n as f32 - 0.5).clamp(0.0, (SIDE - 1) as f32);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let fy = at(y, h);
        let (y0, ky) = (fy as usize, fy.fract());
        let y1 = (y0 + 1).min(SIDE - 1);
        for x in 0..w {
            let fx = at(x, w);
            let (x0, kx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(SIDE - 1);
            let line = |y: usize| m[y * SIDE + x0] + (m[y * SIDE + x1] - m[y * SIDE + x0]) * kx;
            out.push(line(y0) + (line(y1) - line(y0)) * ky);
        }
    }
    out
}

/// The mean around each spot, up to `r` away.
fn spread(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let line = |get: &dyn Fn(usize) -> f32, n: usize, put: &mut dyn FnMut(usize, f32)| {
        let mut sums = vec![0f64; n + 1];
        (0..n).for_each(|i| sums[i + 1] = sums[i] + get(i) as f64);
        for i in 0..n {
            let (a, b) = (i.saturating_sub(r), (i + r + 1).min(n));
            put(i, ((sums[b] - sums[a]) / (b - a) as f64) as f32);
        }
    };
    let mut half = vec![0f32; w * h];
    (0..h).for_each(|y| line(&|x| v[y * w + x], w, &mut |x, s| half[y * w + x] = s));
    let mut out = vec![0f32; w * h];
    (0..w).for_each(|x| line(&|y| half[y * w + x], h, &mut |y, s| out[y * w + x] = s));
    out
}

/// Lets a soft mask follow the edges in the picture it is for (a guided filter).
fn sharpen(mask: &[f32], light: &[f32], w: usize, h: usize) -> Vec<f32> {
    let r = (w.max(h) / 80).max(2);
    let mean = |v: &[f32]| spread(v, w, h, r);
    let times = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).collect::<Vec<f32>>();
    let (mi, mp) = (mean(light), mean(mask));
    let (ip, ii) = (mean(&times(light, mask)), mean(&times(light, light)));
    let (mut a, mut b) = (vec![0f32; w * h], vec![0f32; w * h]);
    for i in 0..w * h {
        a[i] = (ip[i] - mi[i] * mp[i]) / (ii[i] - mi[i] * mi[i] + 1e-3);
        b[i] = mp[i] - a[i] * mi[i];
    }
    let (a, b) = (mean(&a), mean(&b));
    (0..w * h).map(|i| (a[i] * light[i] + b[i]).clamp(0.0, 1.0)).collect()
}

fn masks(a: &Asset, n: i64, cache: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Option<Masks>> {
    let path = file(cache, a, n, "person");
    if let Some(m) = fetch(&path) {
        return Ok(Some(Masks(m)));
    }
    let mut out = vec![];
    let mut last: Option<(Time, Vec<f32>)> = None;
    let done = look(a, n, (SIDE as u32, SIDE as u32), stop, progress, &mut |t, img| {
        // Thirty masks a second are enough for any frame rate.
        if last.as_ref().is_some_and(|l| t - l.0 < FLICKS / 40) {
            return Ok(());
        }
        let mut m = people(img)?;
        if let Some((_, old)) = &last {
            // Where the network is unsure, lean on the previous frame: less flicker.
            for (v, o) in m.iter_mut().zip(old) {
                let unsure = 1.0 - (2.0 * *v - 1.0).abs();
                *v += (o - *v) * 0.6 * unsure;
            }
        }
        if t >= n * CHUNK {
            let bytes: Vec<u8> = m.iter().map(|v| (v * 255.0).round() as u8).collect();
            out.push((t, miniz_oxide::deflate::compress_to_vec(&bytes, 4)));
        }
        last = Some((t, m));
        Ok(())
    })?;
    if !done {
        return Ok(None);
    }
    store(&path, &out)?;
    Ok(Some(Masks(out)))
}

fn faces(a: &Asset, n: i64, cache: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Option<Faces>> {
    let path = file(cache, a, n, "faces");
    if let Some(f) = fetch(&path) {
        return Ok(Some(f));
    }
    let mut finder = crate::face::Finder::default();
    let mut out: Faces = vec![];
    let done = look(a, n, (640, 640), stop, progress, &mut |t, img| {
        let list = finder.step(img)?;
        if t >= n * CHUNK {
            out.push((t, crate::face::Face::pack(&list)));
        }
        Ok(())
    })?;
    if !done {
        return Ok(None);
    }
    store(&path, &out)?;
    Ok(Some(out))
}

fn bodies(a: &Asset, n: i64, cache: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Option<Bodies>> {
    let path = file(cache, a, n, "body");
    if let Some(b) = fetch(&path) {
        return Ok(Some(b));
    }
    let mut finder = crate::body::Finder::default();
    let mut out: Bodies = vec![];
    let done = look(a, n, (640, 640), stop, progress, &mut |t, img| {
        let body = finder.step(img)?;
        if t >= n * CHUNK {
            out.push((t, body.map(|b| b.pack()).unwrap_or_default()));
        }
        Ok(())
    })?;
    if !done {
        return Ok(None);
    }
    store(&path, &out)?;
    Ok(Some(out))
}

// ---------------------------------------------------------------- camera motion

#[derive(Clone)]
pub struct Grey {
    pub w: usize,
    pub h: usize,
    d: Vec<f32>,
}

impl Grey {
    pub fn new(img: Image) -> Grey {
        let img = img.upright();
        let d = img.data.chunks_exact(4).map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect();
        Grey { w: img.width as usize, h: img.height as usize, d }
    }
    /// Small, and lying as the picture is stored.
    pub fn small(img: &Image, side: usize) -> Grey {
        let (iw, ih) = (img.width as usize, img.height as usize);
        let k = (side as f32 / iw.max(ih) as f32).min(1.0);
        let (w, h) = (((iw as f32 * k) as usize).max(2), ((ih as f32 * k) as usize).max(2));
        let light = |x: usize, y: usize| {
            let i = y * iw + x;
            let p = |c: usize| {
                if img.deep {
                    crate::media::whole(u16::from_le_bytes([img.data[i * 8 + c * 2], img.data[i * 8 + c * 2 + 1]])).min(1.0) * 255.0
                } else {
                    img.data[i * 4 + c] as f32
                }
            };
            0.299 * p(0) + 0.587 * p(1) + 0.114 * p(2)
        };
        let span = |i: usize, n: usize, all: usize| (i * all / n, ((i + 1) * all / n).max(i * all / n + 1));
        let d = (0..w * h)
            .map(|i| {
                let ((x0, x1), (y0, y1)) = (span(i % w, w, iw), span(i / w, h, ih));
                // Four places say enough about each part.
                let (mx, my) = ((x0 + x1) / 2, (y0 + y1) / 2);
                (light(x0, y0) + light(mx, y0) + light(x0, my) + light(mx, my)) / 4.0
            })
            .collect();
        Grey { w, h, d }
    }
    fn half(&self) -> Grey {
        let (w, h) = (self.w / 2, self.h / 2);
        let p = |x, y| self.d[y * self.w + x];
        let d = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w * 2, i / w * 2);
                (p(x, y) + p(x + 1, y) + p(x, y + 1) + p(x + 1, y + 1)) / 4.0
            })
            .collect();
        Grey { w, h, d }
    }
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.clamp(0.0, (self.w - 1) as f32), y.clamp(0.0, (self.h - 1) as f32));
        let (i, j) = ((x as usize).min(self.w - 2), (y as usize).min(self.h - 2));
        let (kx, ky) = (x - i as f32, y - j as f32);
        let r = &self.d[j * self.w + i..];
        let (a, b, c, d) = (r[0], r[1], r[self.w], r[self.w + 1]);
        let top = a + (b - a) * kx;
        top + (c + (d - c) * kx - top) * ky
    }
}

/// The picture at full, half and quarter size.
pub fn levels(g: Grey) -> [Grey; 3] {
    let half = g.half();
    let quarter = half.half();
    [g, half, quarter]
}

const REACH: i32 = 6;

/// Follows the detail around `p` from one picture to the next.
pub fn follow(a: &[Grey; 3], b: &[Grey; 3], p: (f32, f32)) -> Option<(f32, f32)> {
    const N: usize = (2 * REACH as usize + 1).pow(2);
    let (mut dx, mut dy) = (0f32, 0f32);
    let mut error = f32::MAX;
    for l in (0..3).rev() {
        (dx, dy) = (dx * 2.0, dy * 2.0);
        let k = (1 << l) as f32;
        let (cx, cy) = ((p.0 + 0.5) / k - 0.5, (p.1 + 0.5) / k - 0.5);
        let mut spot = [(0f32, 0f32, 0f32); N];
        let (mut xx, mut xy, mut yy) = (0f32, 0f32, 0f32);
        for (i, s) in spot.iter_mut().enumerate() {
            let (x, y) = (cx + (i as i32 % (2 * REACH + 1) - REACH) as f32, cy + (i as i32 / (2 * REACH + 1) - REACH) as f32);
            let gx = (a[l].at(x + 1.0, y) - a[l].at(x - 1.0, y)) / 2.0;
            let gy = (a[l].at(x, y + 1.0) - a[l].at(x, y - 1.0)) / 2.0;
            *s = (a[l].at(x, y), gx, gy);
            (xx, xy, yy) = (xx + gx * gx, xy + gx * gy, yy + gy * gy);
        }
        let det = xx * yy - xy * xy;
        // Flat areas and straight edges do not say how things moved.
        if det < 1.0 || det < 0.02 * (xx + yy) * (xx + yy) / 4.0 {
            return None;
        }
        for _ in 0..12 {
            let (mut bx, mut by) = (0f32, 0f32);
            error = 0.0;
            for (i, (v, gx, gy)) in spot.iter().enumerate() {
                let (x, y) = (cx + (i as i32 % (2 * REACH + 1) - REACH) as f32, cy + (i as i32 / (2 * REACH + 1) - REACH) as f32);
                let e = v - b[l].at(x + dx, y + dy);
                error += e.abs() / N as f32;
                (bx, by) = (bx + e * gx, by + e * gy);
            }
            let (sx, sy) = ((yy * bx - xy * by) / det, (xx * by - xy * bx) / det);
            (dx, dy) = (dx + sx, dy + sy);
            if sx * sx + sy * sy < 1e-4 {
                break;
            }
        }
    }
    let (w, h) = (a[0].w as f32, a[0].h as f32);
    let inside = (0.0..w).contains(&(p.0 + dx)) && (0.0..h).contains(&(p.1 + dy));
    (inside && error < 12.0).then_some((dx, dy))
}

/// The one shift, turn and growth that explains most of the picture's movement.
/// Things that move on their own are outvoted.
fn motion(a: &[Grey; 3], b: &[Grey; 3]) -> [f32; 4] {
    let (w, h) = (a[0].w, a[0].h);
    let (cx, cy) = ((w as f32 - 1.0) / 2.0, (h as f32 - 1.0) / 2.0);
    let cell = (w * h / 140).isqrt().max(8);
    let edge = REACH as usize + 1;
    let mut pts = vec![]; // from x, from y, to x, to y, about the centre
    for y0 in (edge..h.saturating_sub(edge)).step_by(cell) {
        for x0 in (edge..w.saturating_sub(edge)).step_by(cell) {
            // The busiest spot of each cell.
            let busy = |x: usize, y: usize| {
                let g = |x: usize, y: usize| a[0].d[y * w + x];
                (g(x + 2, y) - g(x - 2, y)).abs().min((g(x, y + 2) - g(x, y - 2)).abs())
            };
            let spots = (y0..(y0 + cell).min(h - edge)).step_by(3).flat_map(|y| (x0..(x0 + cell).min(w - edge)).step_by(3).map(move |x| (x, y)));
            let Some((x, y)) = spots.max_by(|p, q| busy(p.0, p.1).total_cmp(&busy(q.0, q.1))) else { continue };
            if let Some((dx, dy)) = follow(a, b, (x as f32, y as f32)) {
                let (fx, fy) = (x as f32 - cx, y as f32 - cy);
                pts.push([fx, fy, fx + dx, fy + dy]);
            }
        }
    }
    if pts.len() < 8 {
        return [0.0; 4];
    }
    let middle = |mut v: Vec<f32>| {
        let n = v.len() / 2;
        *v.select_nth_unstable_by(n, f32::total_cmp).1
    };
    let (mut p, mut q) = (1f32, 0f32);
    let mut tx = middle(pts.iter().map(|p| p[2] - p[0]).collect());
    let mut ty = middle(pts.iter().map(|p| p[3] - p[1]).collect());
    let off = |[x, y, u, v]: &[f32; 4], p: f32, q: f32, tx: f32, ty: f32| (p * x - q * y + tx - u).hypot(q * x + p * y + ty - v);
    let mut spread = 0.0;
    for _ in 0..10 {
        spread = middle(pts.iter().map(|m| off(m, p, q, tx, ty)).collect::<Vec<_>>());
        let k = (spread * 2.0).max(0.05);
        let weights: Vec<f32> = pts.iter().map(|m| 1.0 / (1.0 + (off(m, p, q, tx, ty) / k).powi(4))).collect();
        let sum: f32 = weights.iter().sum();
        let mut mean = [0f32; 4];
        for (m, w) in pts.iter().zip(&weights) {
            (0..4).for_each(|i| mean[i] += m[i] * w / sum);
        }
        let (mut dot, mut cross, mut size) = (0f32, 0f32, 1e-6f32);
        for (m, w) in pts.iter().zip(&weights) {
            let [x, y, u, v] = std::array::from_fn(|i| m[i] - mean[i]);
            dot += w * (x * u + y * v);
            cross += w * (x * v - y * u);
            size += w * (x * x + y * y);
        }
        (p, q) = (dot / size, cross / size);
        tx = mean[2] - (p * mean[0] - q * mean[1]);
        ty = mean[3] - (q * mean[0] + p * mean[1]);
    }
    let grow = p.hypot(q);
    // Agreement this poor, or a jump this large, is a cut and not a camera move.
    if spread > 3.0 || !(0.8..1.25).contains(&grow) || tx.hypot(ty) > h as f32 * 0.4 {
        return [0.0; 4];
    }
    [tx / h as f32, ty / h as f32, q.atan2(p), grow.ln()]
}

fn moves(a: &Asset, n: i64, cache: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Option<Moves>> {
    let path = file(cache, a, n, "moves");
    if let Some(m) = fetch(&path) {
        let list: Option<Moves> = m
            .iter()
            .map(|(t, b)| {
                let b: [u8; 16] = b[..].try_into().ok()?;
                let v: [f32; 4] = std::array::from_fn(|i| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()));
                v.iter().all(|x| x.is_finite()).then_some((*t, v))
            })
            .collect();
        if let Some(l) = list {
            return Ok(Some(l));
        }
    }
    let mut out = vec![];
    let mut last: Option<[Grey; 3]> = None;
    // 216 pixels on the short side: small enough to be quick, large enough for detail.
    let done = look(a, n, (216, 216), stop, progress, &mut |t, img| {
        if img.width < 64 || img.height < 64 {
            return Ok(());
        }
        let now = levels(Grey::new(img));
        let m = last.as_ref().filter(|l| (l[0].w, l[0].h) == (now[0].w, now[0].h)).map_or([0.0; 4], |l| motion(l, &now));
        if t >= n * CHUNK {
            out.push((t, m));
        }
        last = Some(now);
        Ok(())
    })?;
    if !done {
        return Ok(None);
    }
    let bytes: Vec<_> = out.iter().map(|(t, v)| (*t, v.iter().flat_map(|x| x.to_le_bytes()).collect())).collect();
    store(&path, &bytes)?;
    Ok(Some(out))
}

/// Smooths the camera's path and says where to look instead, never past the edges.
fn steady(steps: &Moves, strength: f32, aspect: f32) -> Vec<(Time, [f32; 4])> {
    // Adds up the steps: position, angle, growth since the start.
    let mut path: Vec<[f32; 4]> = Vec::with_capacity(steps.len());
    let mut now = [0f32; 4];
    for (i, (_, [x, y, turn, grow])) in steps.iter().enumerate() {
        if i > 0 {
            let (s, c) = turn.sin_cos();
            let k = grow.exp();
            now = [k * (c * now[0] - s * now[1]) + x, k * (s * now[0] + c * now[1]) + y, now[2] + turn, now[3] + grow];
        }
        path.push(now);
    }
    let width = (0.15 + strength as f64 * 0.85) * FLICKS as f64;
    let mut from = 0;
    let smooth: Vec<[f32; 4]> = steps
        .iter()
        .map(|(t, _)| {
            while ((t - steps[from].0) as f64) > width * 2.5 {
                from += 1;
            }
            let (mut sum, mut out) = (0f64, [0f64; 4]);
            for (s, p) in steps[from..].iter().zip(&path[from..]) {
                let d = (s.0 - t) as f64 / width;
                if d > 2.5 {
                    break;
                }
                let w = (-0.5 * d * d).exp();
                sum += w;
                (0..4).for_each(|i| out[i] += p[i] as f64 * w);
            }
            out.map(|v| (v / sum) as f32)
        })
        .collect();
    let mut looks: Vec<[f32; 4]> = path
        .iter()
        .zip(&smooth)
        .map(|(p, s)| {
            // The raw view of what the smooth camera would have placed at each spot.
            let (sin, cos) = (p[2] - s[2]).sin_cos();
            let k = (p[3] - s[3]).exp();
            let (a, b) = (k * cos, k * sin);
            [a, b, p[0] - (a * s[0] - b * s[1]), p[1] - (b * s[0] + a * s[1])]
        })
        .collect();
    // How much of the picture must be left out so that no edge shows.
    let spare = |[a, b, x, y]: &[f32; 4]| {
        let (hw, hh) = (aspect / 2.0, 0.5);
        let across = (hw - x.abs()) / (a.abs() * hw + b.abs() * hh);
        let down = (hh - y.abs()) / (a.abs() * hh + b.abs() * hw);
        across.min(down)
    };
    let most = 1.0 / (1.05 + 0.25 * strength);
    let keep = looks.iter().map(spare).fold(1.0f32, f32::min).max(most);
    for l in &mut looks {
        // A jolt too large to hide is only partly corrected.
        let plain = [1.0, 0.0, 0.0, 0.0];
        let (mut lo, mut hi) = (0f32, 1f32);
        let mix = |f: f32, l: &[f32; 4]| -> [f32; 4] { std::array::from_fn(|i| plain[i] + (l[i] - plain[i]) * f) };
        if spare(l) < keep {
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if spare(&mix(mid, l)) < keep { hi = mid } else { lo = mid }
            }
            *l = mix(lo, l);
        }
        l[0] *= keep;
        l[1] *= keep;
    }
    steps.iter().map(|s| s.0).zip(looks).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Smooth random detail, seen through a camera that is off by `m`.
    fn view(m: [f32; 4]) -> [Grey; 3] {
        let (w, h) = (384usize, 216usize);
        let (s, c) = m[2].sin_cos();
        let k = (-m[3]).exp();
        let d = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 - 191.5 - m[0] * h as f32, (i / w) as f32 - 107.5 - m[1] * h as f32);
                let (u, v) = (k * (c * x + s * y), k * (c * y - s * x));
                let wave = |a: f32, b: f32, f: f32| (u * a + v * b + f).sin();
                128.0 + 30.0 * (wave(0.21, 0.05, 1.0) + wave(-0.07, 0.24, 2.0) + wave(0.16, -0.19, 0.3) + wave(0.031, 0.043, 4.0))
            })
            .collect();
        levels(Grey { w, h, d })
    }

    #[test]
    fn camera_motion_is_measured() {
        for m in [[0.01, -0.02, 0.0, 0.0], [0.0, 0.0, 0.02, 0.0], [0.03, 0.015, -0.01, 0.02], [0.0; 4]] {
            let got = motion(&view([0.0; 4]), &view(m));
            for i in 0..4 {
                assert!((got[i] - m[i]).abs() < 0.0012, "{m:?} {got:?}");
            }
        }
    }

    #[test]
    fn a_shaky_path_becomes_steady_without_showing_edges() {
        let noise = |i: i64, k: f32| ((i as f32 * k).sin() + (i as f32 * k * 2.7).cos()) * 0.004;
        let steps: Moves = (0..300).map(|i| (i * FLICKS / 30, [0.002 + noise(i, 1.9), noise(i, 2.3), noise(i, 1.1) * 0.5, 0.0])).collect();
        let out = steady(&steps, 0.6, 16.0 / 9.0);
        // Follow one spot of the scene through the raw and the steadied picture.
        let mut raw = (0f32, 0f32);
        let (mut before, mut after) = (vec![], vec![]);
        for (s, l) in steps.iter().zip(&out) {
            let [x, y, t, _] = s.1;
            raw = (t.cos() * raw.0 - t.sin() * raw.1 + x, t.sin() * raw.0 + t.cos() * raw.1 + y);
            let [a, b, tx, ty] = l.1;
            let (u, v, n) = (raw.0 - tx, raw.1 - ty, a * a + b * b);
            before.push(raw.1);
            after.push((a * v - b * u) / n);
            for (qx, qy) in [(-0.8889, -0.5), (0.8889, -0.5), (0.8889, 0.5), (-0.8889, 0.5)] {
                let (sx, sy) = (a * qx - b * qy + tx, b * qx + a * qy + ty);
                assert!(sx.abs() < 0.8895 && sy.abs() < 0.5005, "edge {sx} {sy}");
            }
        }
        let jitter = |v: &[f32]| v.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).sum::<f32>();
        assert!(jitter(&after) < jitter(&before) / 8.0, "{} {}", jitter(&after), jitter(&before));
    }

    #[test]
    fn empty_and_damaged_tables_are_harmless() {
        assert!(steady(&vec![], 1.0, 1.0).is_empty());
        let path = std::env::temp_dir().join(format!("clipcraft-table-{}", new_id()));
        std::fs::write(&path, [1u8; 30]).unwrap();
        assert!(fetch(&path).is_none());
        store(&path, &[(5, vec![1, 2, 3])]).unwrap();
        assert_eq!(fetch(&path).unwrap(), [(5, vec![1, 2, 3])]);
        std::fs::remove_file(path).unwrap();
    }
}
