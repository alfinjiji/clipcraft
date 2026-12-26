//! Looks at the colours of a clip and works out settings that improve them, or that make them
//! like another clip's. What comes out are ordinary settings, to be changed further by hand.

use crate::media::FramePool;
use crate::model::*;
use crate::render::{Renderer, fit_size};
use crate::study::Studies;
use serde_json::{Value, json};

type Res<T> = Result<T, String>;

/// Moments of a clip that are looked at.
const LOOKS: [f64; 5] = [0.08, 0.3, 0.5, 0.7, 0.92];

/// How often each level of red, green, blue and brightness occurs, and how colourful it is.
pub struct Tone {
    levels: [Vec<f32>; 4],
    chroma: f32,
    /// Average red, green and blue of what is nearly grey.
    grey: Option<[f32; 3]>,
}

const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

impl Tone {
    /// From four bytes for each pixel.
    pub fn of(pictures: &[Vec<u8>]) -> Tone {
        let mut levels: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; 256]);
        let (mut chroma, mut grey, mut greys, mut n) = (0f32, [0f32; 3], 0f32, 0f32);
        for p in pictures.iter().flat_map(|p| p.chunks_exact(4)) {
            let c = [p[0], p[1], p[2]].map(|v| v as f32 / 255.0);
            let light: f32 = (0..3).map(|i| c[i] * LUMA[i]).sum();
            (0..3).for_each(|i| levels[i][p[i] as usize] += 1.0);
            levels[3][(light * 255.0).round() as usize] += 1.0;
            let s = c.iter().fold(0f32, |a, b| a.max(*b)) - c.iter().fold(1f32, |a, b| a.min(*b));
            (chroma, n) = (chroma + s, n + 1.0);
            if s < 0.22 && (0.2..0.85).contains(&light) {
                (0..3).for_each(|i| grey[i] += c[i]);
                greys += 1.0;
            }
        }
        let n = n.max(1.0);
        levels.iter_mut().flatten().for_each(|v| *v /= n);
        Tone { levels, chroma: chroma / n, grey: (greys > n * 0.06).then(|| grey.map(|v| v / greys)) }
    }

    /// The level below which this part of the picture lies, 0..1.
    fn level(&self, which: usize, part: f32) -> f32 {
        let mut sum = 0.0;
        for (i, v) in self.levels[which].iter().enumerate() {
            if sum + v >= part {
                return (i as f32 - 0.5 + (part - sum) / v.max(1e-9)).clamp(0.0, 255.0) / 255.0;
            }
            sum += v;
        }
        1.0
    }
}

const PLACES: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// All that this decides about, as it is when nothing is changed.
fn plain() -> Value {
    json!({ "brightness": 0.0, "contrast": 0.0, "saturation": 0.0, "temperature": 0.0, "tint": 0.0, "highlights": 0.0, "shadows": 0.0, "curves": ([STRAIGHT; 4]), "wheels": ([[0.0; 3]; 3]) })
}

/// Uses the full range of light, evens out a colour cast and makes dull colours a little richer.
/// Each only partly: a sunset stays one.
pub fn improved(t: &Tone) -> Value {
    let (lo, hi, mid) = (t.level(3, 0.005), t.level(3, 0.995), t.level(3, 0.5));
    let (lo, hi) = ((lo * 0.85).min(0.2), (hi + (1.0 - hi) * 0.15).max(0.5));
    let stretch = |x: f32| ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    let middle = stretch(mid).clamp(0.03, 0.97);
    let bend = ((middle + (0.46 - middle) * 0.45).ln() / middle.ln()).clamp(0.62, 1.45);
    let mut curves = [STRAIGHT; 4];
    curves[0] = PLACES.map(|x| stretch(x).powf(bend));
    if let Some(g) = t.grey {
        let mean = (g[0] + g[1] + g[2]) / 3.0;
        for i in 0..3 {
            let k = (1.0 + (mean / g[i].max(0.05) - 1.0) * 0.6).clamp(0.87, 1.15);
            curves[i + 1] = PLACES.map(|x| (x * k).min(1.0));
        }
    }
    let mut out = plain();
    out["saturation"] = json!(((0.2 - t.chroma) / 0.2 * 0.35).clamp(0.0, 0.3));
    out["curves"] = json!(curves);
    out
}

/// Gives a clip the light and colours of another.
pub fn alike(own: &Tone, other: &Tone) -> Value {
    let mut curves = [STRAIGHT; 4];
    for i in 0..3 {
        // Where equally large parts of both pictures lie.
        let mut pairs = vec![(0f32, 0f32)];
        for k in 1..24 {
            let (a, b) = (own.level(i, k as f32 / 24.0), other.level(i, k as f32 / 24.0));
            let last = *pairs.last().unwrap();
            if a > last.0 + 0.02 && a < 0.98 {
                // No steeper than what still looks natural.
                let b = b.clamp(last.1, last.1 + (a - last.0) * 3.0).min(1.0);
                pairs.push((a, b));
            }
        }
        let last = *pairs.last().unwrap();
        pairs.push((1.0, (last.1 + (1.0 - last.0) * 1.2).min(1.0).max(last.1)));
        let first = pairs[1];
        pairs[0].1 = (first.1 - first.0).max(0.0);
        curves[i + 1] = PLACES.map(|x| {
            let j = pairs.partition_point(|p| p.0 < x).clamp(1, pairs.len() - 1);
            let (a, b) = (pairs[j - 1], pairs[j]);
            (a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0)
        });
    }
    let mut out = plain();
    out["curves"] = json!(curves);
    (out["filter"], out["lut"], out["mixer"]) = (json!("none"), json!(""), json!(vec![[0.0; 3]; 6]));
    out
}

/// Adds what is missing in colourfulness, after everything else.
fn richer(patch: &mut Value, now: f32, wanted: f32) {
    let k = (wanted / now.max(0.01)).clamp(0.3, 2.2);
    patch["saturation"] = json!(if k > 1.0 { (k - 1.0) / 1.5 } else { k - 1.0 } * 0.9);
}

/// The pictures of a clip by itself, with `patch` instead of its own settings.
fn pictures(p: &Project, c: &Clip, patch: Option<&Value>, studies: &Studies, r: &mut Renderer) -> Res<Vec<Vec<u8>>> {
    let at: Vec<Time> = LOOKS.iter().map(|x| (c.duration as f64 * x) as Time).collect();
    Ok(images(p, c, patch, &at, studies, r)?.into_iter().map(|i| i.data).collect())
}

/// The colour around a place on the canvas, from its middle, as removing a colour sees it.
pub fn pick(p: &Project, c: &Clip, at: Time, place: [f32; 2], studies: &Studies) -> Res<[f32; 3]> {
    let at = at.clamp(c.start, (c.end() - p.frame()).max(c.start));
    let [x, y] = crate::follow::into_picture(p, c, at, &[place], studies).ok_or("choose a video or photo")?[0];
    if !(-1.0..=1.0).contains(&x) || !(-1.0..=1.0).contains(&y) {
        return Err("tap a place in the picture of this clip".into());
    }
    // Whole and the right way round, as places are given.
    let mut before = plain();
    for (k, v) in [("filter", json!("none")), ("lut", json!("")), ("mixer", json!(vec![[0.0; 3]; 6])), ("flip_h", json!(false)), ("flip_v", json!(false)), ("stabilise", json!(0.0))] {
        before[k] = v;
    }
    let i = images(p, c, Some(&before), &[at - c.start], studies, &mut Renderer::new()?)?.remove(0);
    let spot = |v: f32, side: u32| (((v + 1.0) / 2.0 * side as f32) as i64, side as i64);
    let ((x, w), (y, h)) = (spot(x, i.width), spot(y, i.height));
    let (mut sum, mut n) = ([0f32; 3], 0f32);
    for (x, y) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (x + a, y + b))).filter(|q| (0..w).contains(&q.0) && (0..h).contains(&q.1)) {
        let k = (y * w + x) as usize * 4;
        (0..3).for_each(|j| sum[j] += i.data[k + j] as f32 / 255.0);
        n += 1.0;
    }
    if n == 0.0 {
        return Err("tap a place in the picture of this clip".into());
    }
    Ok(sum.map(|v| v / n))
}

fn images(p: &Project, c: &Clip, patch: Option<&Value>, at: &[Time], studies: &Studies, r: &mut Renderer) -> Res<Vec<crate::render::Frame>> {
    let Content::Media { asset, .. } = &c.content else { return Err("choose a video or photo".into()) };
    let a = p.assets.get(asset).filter(|a| a.kind != AssetKind::Audio).ok_or("choose a video or photo")?;
    let mut own = c.clone();
    let mut props = serde_json::to_value(&own.props).map_err(|e| e.to_string())?;
    for (k, v) in patch.and_then(|p| p.as_object()).into_iter().flatten() {
        props[k] = v.clone();
    }
    own.props = serde_json::from_value(props).map_err(|e| e.to_string())?;
    // Only the picture itself, whole.
    own.keys.clear();
    own.transition = None;
    let q = &mut own.props;
    (q.x, q.y, q.shift_x, q.shift_y, q.scale, q.rotation, q.tilt_x, q.tilt_y, q.opacity, q.crop, q.cutout, q.chroma, q.portrait) = (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, [0.0; 4], false, false, 0.0);
    q.pin.clear();
    (q.mask, q.effect, q.anim_in, q.anim_out, q.anim_loop, q.blend) = ("none".into(), "none".into(), "none".into(), "none".into(), "none".into(), "normal".into());
    (q.vignette, q.grain, q.blur, q.round, q.outline, q.shade, q.motion_blur) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let k = 320.0 / a.width.min(a.height).max(1) as f32;
    let side = |v: u32| ((v as f32 * k / 2.0).round() as u32 * 2).clamp(16, 4096);
    let mut film = Project { width: side(a.width), height: side(a.height), backdrop: 0.0, ..p.clone() };
    own.start = 0;
    film.tracks = vec![Track::new(TrackKind::Main)];
    film.tracks[0].clips.push(own);
    let size = fit_size(&film, 180);
    let mut pool = FramePool::new(size);
    pool.studies = studies.clone();
    let mut out = vec![];
    for &t in at {
        let (f, errors) = r.render(&film, film.snap(t).min((film.duration() - film.frame()).max(0)), size, &mut pool, 0)?;
        if let Some(e) = errors.into_iter().next() {
            return Err(e);
        }
        out.push(f);
    }
    Ok(out)
}

/// Settings that improve `c`, or make it look like `other`.
pub fn settings(p: &Project, c: &Clip, other: Option<&Clip>, studies: &Studies) -> Res<Value> {
    let mut r = Renderer::new()?;
    let Some(other) = other else {
        let mut before = plain();
        before["filter"] = json!("none");
        before["lut"] = json!("");
        return Ok(improved(&Tone::of(&pictures(p, c, Some(&before), studies, &mut r)?)));
    };
    let wanted = Tone::of(&pictures(p, other, None, studies, &mut r)?);
    let mut before = plain();
    (before["filter"], before["lut"], before["mixer"]) = (json!("none"), json!(""), json!(vec![[0.0; 3]; 6]));
    let own = Tone::of(&pictures(p, c, Some(&before), studies, &mut r)?);
    let mut out = alike(&own, &wanted);
    let after = Tone::of(&pictures(p, c, Some(&out), studies, &mut r)?);
    richer(&mut out, after.chroma, wanted.chroma);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(f: impl Fn(f32) -> [f32; 3]) -> Vec<Vec<u8>> {
        vec![(0..5000).flat_map(|i| { let c = f(i as f32 / 5000.0).map(|v| (v * 255.0).round() as u8); [c[0], c[1], c[2], 255] }).collect()]
    }
    fn curve(v: &Value, i: usize) -> Vec<f32> {
        serde_json::from_value(v["curves"][i].clone()).unwrap()
    }

    #[test]
    fn a_flat_bluish_picture_gets_range_and_neutral_greys() {
        let t = Tone::of(&picture(|x| [0.3 + x * 0.25, 0.32 + x * 0.25, 0.38 + x * 0.25]));
        let v = improved(&t);
        let all = curve(&v, 0);
        assert!(all[1] < 0.2 && all[3] > 0.8, "{all:?}");
        assert!(curve(&v, 1)[2] > 0.5 && curve(&v, 3)[2] < 0.5);
        serde_json::from_value::<Props>(v).unwrap().validate().unwrap();
        // A good one is hardly changed.
        let v = improved(&Tone::of(&picture(|x| [x, (x * 1.1).min(1.0), x * 0.8])));
        assert!(curve(&v, 0).iter().zip(STRAIGHT).all(|(a, b)| (a - b).abs() < 0.07));
    }

    #[test]
    fn one_picture_takes_on_the_light_of_another() {
        let (own, other) = (Tone::of(&picture(|x| [x * 0.5, x * 0.5, x * 0.5])), Tone::of(&picture(|x| [0.2 + x * 0.7, x * 0.6, x * 0.4])));
        let v = alike(&own, &other);
        // What was at 0.25, the middle of the one, comes near the middle of the other.
        assert!((curve(&v, 1)[1] - 0.55).abs() < 0.05 && (curve(&v, 3)[1] - 0.2).abs() < 0.05, "{v}");
        for i in 1..4 {
            assert!(curve(&v, i).windows(2).all(|w| w[1] >= w[0]));
        }
        serde_json::from_value::<Props>(v).unwrap().validate().unwrap();
    }

    #[test]
    fn black_and_white_pictures_do_no_harm() {
        for c in [0.0, 1.0] {
            let t = Tone::of(&picture(|_| [c; 3]));
            for v in [improved(&t), alike(&t, &t)] {
                serde_json::from_value::<Props>(v).unwrap().validate().unwrap();
            }
        }
    }
}
