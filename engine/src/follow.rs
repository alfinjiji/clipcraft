//! Follows a thing in a video, so that text and stickers can move with it.

use crate::media;
use crate::model::*;
use crate::study::{self, Grey, Studies};

type Res<T> = Result<T, String>;

/// Pictures this many pixels on the short side are enough to follow small things.
const SHORT: u32 = 270;
/// Footage read at once when going backwards, which must be held in memory.
const PART: Time = FLICKS * 2;
/// Half the side of what is followed, as a part of the picture's short side.
const HALF: f32 = 0.075;

/// Where the thing is in a picture, 0..1, and its size compared to the start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// The look of the thing when it was pointed at, to come back to when small errors add up.
struct Pattern {
    d: Vec<f32>,
    half: f32,
}
const N: i32 = 12;

impl Pattern {
    fn of(g: &Grey, x: f32, y: f32, half: f32) -> Pattern {
        let mut d: Vec<f32> = (-N..=N).flat_map(|j| (-N..=N).map(move |i| (i, j))).map(|(i, j)| g.at(x + i as f32 * half / N as f32, y + j as f32 * half / N as f32)).collect();
        let mean = d.iter().sum::<f32>() / d.len() as f32;
        d.iter_mut().for_each(|v| *v -= mean);
        let power = d.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-3);
        d.iter_mut().for_each(|v| *v /= power);
        Pattern { d, half }
    }
    /// Likeness from -1 to 1, whatever the light.
    fn like(&self, g: &Grey, x: f32, y: f32, size: f32) -> f32 {
        Pattern::of(g, x, y, self.half * size).d.iter().zip(&self.d).map(|(a, b)| a * b).sum()
    }
}

struct Follower {
    pattern: Pattern,
    last: [Grey; 3],
    x: f32,
    y: f32,
    size: f32,
    /// Frames in a row in which it was not recognised.
    lost: u32,
}

impl Follower {
    fn new(first: [Grey; 3], x: f32, y: f32) -> Follower {
        let half = HALF * first[0].w.min(first[0].h) as f32;
        Follower { pattern: Pattern::of(&first[0], x, y, half), last: first, x, y, size: 1.0, lost: 0 }
    }

    /// Whether it is still in view.
    fn step(&mut self, now: [Grey; 3]) -> bool {
        let half = self.pattern.half * self.size;
        let mut moved = vec![];
        for j in -3..=3 {
            for i in -3..=3 {
                let p = (self.x + i as f32 * half / 3.0, self.y + j as f32 * half / 3.0);
                if p.0 < 1.0 || p.1 < 1.0 || p.0 > self.last[0].w as f32 - 2.0 || p.1 > self.last[0].h as f32 - 2.0 {
                    continue;
                }
                let Some(d) = study::follow(&self.last, &now, p) else { continue };
                let to = (p.0 + d.0, p.1 + d.1);
                // A point that does not lead back was mistaken.
                if study::follow(&now, &self.last, to).is_some_and(|b| (d.0 + b.0).hypot(d.1 + b.1) < 1.0) {
                    moved.push((p, to));
                }
            }
        }
        let middle = |mut v: Vec<f32>| {
            let n = v.len() / 2;
            *v.select_nth_unstable_by(n, f32::total_cmp).1
        };
        if moved.len() >= 5 {
            let apart = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
            let grown: Vec<f32> = (0..moved.len())
                .flat_map(|a| (0..a).map(move |b| (a, b)))
                .filter(|&(a, b)| apart(moved[a].0, moved[b].0) > half * 0.5)
                .map(|(a, b)| apart(moved[a].1, moved[b].1) / apart(moved[a].0, moved[b].0))
                .collect();
            if grown.len() > 5 {
                self.size = (self.size * middle(grown).clamp(0.9, 1.1)).clamp(0.2, 5.0);
            }
            self.x += middle(moved.iter().map(|m| m.1.0 - m.0.0).collect());
            self.y += middle(moved.iter().map(|m| m.1.1 - m.0.1).collect());
        }
        // Compare with how it looked at first, close by, or wider when it was lost.
        let reach = if moved.len() >= 5 { 3.0 } else { (half * 1.5).min(24.0) };
        let mut best = (self.pattern.like(&now[0], self.x, self.y, self.size) + 0.01, self.x, self.y);
        for step in [reach / 3.0, reach / 9.0, reach / 27.0] {
            let (cx, cy) = (best.1, best.2);
            for j in -3..=3 {
                for i in -3..=3 {
                    let (x, y) = (cx + i as f32 * step, cy + j as f32 * step);
                    let l = self.pattern.like(&now[0], x, y, self.size);
                    if l > best.0 {
                        best = (l, x, y);
                    }
                }
            }
        }
        if best.0 > 0.75 {
            (self.x, self.y) = (best.1, best.2);
        }
        self.lost = if moved.len() >= 5 || best.0 > 0.6 { 0 } else { self.lost + 1 };
        let (w, h) = (now[0].w as f32, now[0].h as f32);
        self.last = now;
        self.lost < 8 && (0.0..w).contains(&self.x) && (0.0..h).contains(&self.y)
    }

    fn spot(&self) -> Spot {
        Spot { x: (self.x + 0.5) / self.last[0].w as f32, y: (self.y + 0.5) / self.last[0].h as f32, size: self.size }
    }
}

/// Where the thing at `spot` at `start` is between `from` and `to`, in order of source time.
fn track(a: &Asset, start: Time, (x, y): (f32, f32), (from, to): (Time, Time), stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Vec<(Time, Spot)>> {
    let bound = (SHORT, SHORT);
    let all = (to - from).max(1) as f32;
    let begin = |g: [Grey; 3]| {
        let (w, h) = (g[0].w as f32, g[0].h as f32);
        Follower::new(g, x * w - 0.5, y * h - 0.5)
    };
    // The frame on screen at `start` usually began a little earlier.
    let mut shown: Option<(Time, [Grey; 3])> = None;
    let mut now: Option<Follower> = None;
    let mut after = vec![];
    media::frames(&a.path, bound, (start - FLICKS / 2).max(0), to + 1, &mut |t, img| {
        progress((t - start).max(0) as f32 / all);
        if img.width < 64 || img.height < 64 {
            return Err("this video is too small to follow anything in it".into());
        }
        let g = study::levels(Grey::new(img));
        if t <= start + media::SLOP || shown.is_none() {
            shown = Some((t, g));
            return Ok(!stop());
        }
        let f = now.get_or_insert_with(|| {
            let (t0, g0) = shown.clone().unwrap();
            let f = begin(g0);
            after.push((t0, f.spot()));
            f
        });
        let seen = f.step(g);
        if seen {
            after.push((t, f.spot()));
        }
        Ok(seen && !stop())
    })?;
    let Some((t0, g)) = shown else { return Err("the video could not be read there".into()) };
    if after.is_empty() {
        after.push((t0, begin(g.clone()).spot()));
    }
    // Likewise for the first frame that is needed.
    let from = (from - FLICKS / 10).max(0);
    let mut f = begin(g);
    let mut before = vec![];
    let mut end = t0;
    'back: while end > from && !stop() {
        let begin = (end - PART).max(from);
        let mut held = vec![];
        media::frames(&a.path, bound, begin, end, &mut |t, img| {
            held.push((t, Grey::new(img)));
            Ok(!stop())
        })?;
        if held.is_empty() {
            break;
        }
        for (t, g) in held.into_iter().rev() {
            progress((to - t) as f32 / all);
            if !f.step(study::levels(g)) {
                break 'back;
            }
            before.push((t, f.spot()));
        }
        end = begin;
    }
    before.reverse();
    before.extend(after);
    Ok(before)
}

/// The placing of a clip's picture on the canvas at one moment.
struct View {
    props: Props,
    /// Half the picture's size in pixels, before cropping.
    half: (f32, f32),
    aspect: f32,
    look: [f32; 4],
    canvas: (f32, f32),
}

impl View {
    fn of(p: &Project, c: &Clip, a: &Asset, t: Time, studies: &Studies) -> View {
        let props = c.props_at(t.clamp(c.start, c.end()));
        let (w, h) = (p.width as f32, p.height as f32);
        let (aw, ah) = (a.width.max(1) as f32, a.height.max(1) as f32);
        let fit = if props.fill { (w / aw).max(h / ah) } else { (w / aw).min(h / ah) } * props.scale / 2.0;
        let steady = study::wants_steady(p, c).then(|| studies.steady(c, c.shown_time(t, p.frame(), a.duration))).flatten();
        View { half: (aw * fit, ah * fit), aspect: aw / ah, look: steady.unwrap_or([1.0, 0.0, 0.0, 0.0]), canvas: (w, h), props }
    }
    fn centre(&self) -> (f32, f32) {
        (self.props.x + self.props.shift_x, self.props.y + self.props.shift_y)
    }
    /// From canvases off the middle to a place in the picture, 0..1.
    fn inside(&self, x: f32, y: f32) -> (f32, f32) {
        let (sin, cos) = self.props.rotation.to_radians().sin_cos();
        let (cx, cy) = self.centre();
        let (dx, dy) = ((x - cx) * self.canvas.0, (y - cy) * self.canvas.1);
        let (mut u, mut v) = ((dx * cos + dy * sin) / self.half.0 / 2.0, (dy * cos - dx * sin) / self.half.1 / 2.0);
        if self.props.flip_h { u = -u }
        if self.props.flip_v { v = -v }
        let [a, b, tx, ty] = self.look;
        let q = u * self.aspect;
        ((a * q - b * v + tx) / self.aspect + 0.5, b * q + a * v + ty + 0.5)
    }
    fn outside(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, tx, ty] = self.look;
        let (qx, qy) = ((x - 0.5) * self.aspect - tx, y - 0.5 - ty);
        let n = (a * a + b * b).max(1e-6);
        let (mut u, mut v) = ((a * qx + b * qy) / n / self.aspect, (a * qy - b * qx) / n);
        if self.props.flip_h { u = -u }
        if self.props.flip_v { v = -v }
        let (sin, cos) = self.props.rotation.to_radians().sin_cos();
        let (lx, ly) = (u * 2.0 * self.half.0, v * 2.0 * self.half.1);
        let (cx, cy) = self.centre();
        (cx + (lx * cos - ly * sin) / self.canvas.0, cy + (ly * cos + lx * sin) / self.canvas.1)
    }
}

/// Fewest keyframes that stay within `off` of the path when joined by straight lines.
fn simplify(path: &[(Time, f32)], off: f32) -> Vec<Key> {
    let mut keep = vec![false; path.len()];
    let mut open = vec![(0, path.len().saturating_sub(1))];
    while let Some((i, j)) = open.pop() {
        let Some((&a, &b)) = path.get(i).zip(path.get(j)) else { continue };
        (keep[i], keep[j]) = (true, true);
        let far = |k: usize| (a.1 + (b.1 - a.1) * (path[k].0 - a.0) as f32 / (b.0 - a.0).max(1) as f32 - path[k].1).abs();
        if let Some(k) = (i + 1..j).max_by(|&x, &y| far(x).total_cmp(&far(y))).filter(|&k| far(k) > off) {
            open.extend([(i, k), (k, j)]);
        }
    }
    path.iter().zip(keep).filter(|(_, k)| *k).map(|((t, v), _)| Key { ease: Ease::Steady, ..Key::new(*t, *v) }).collect()
}

/// The video that can be seen under `c` at `at`, and the place in it that `c` covers.
pub fn beneath<'a>(p: &'a Project, c: &Clip, at: Time, studies: &Studies) -> Option<(&'a Clip, &'a Asset, (f32, f32))> {
    let (ti, _) = p.find(&c.id)?;
    let own = c.props_at(at);
    let (x, y) = (own.x + own.shift_x, own.y + own.shift_y);
    p.tracks[..ti].iter().rev().filter(|t| !t.hidden && t.kind != TrackKind::Audio).find_map(|t| {
        let v = t.clips.iter().find(|v| v.start <= at && at < v.end())?;
        let Content::Media { asset, frozen: false, .. } = &v.content else { return None };
        let a = p.assets.get(asset).filter(|a| a.kind == AssetKind::Video)?;
        let q = View::of(p, v, a, at, studies).inside(x, y);
        ((0.0..1.0).contains(&q.0) && (0.0..1.0).contains(&q.1)).then_some((v, a, q))
    })
}

/// Keyframes that make `c` move with what is beneath it at `at`.
pub fn keys(p: &Project, c: &Clip, at: Time, resize: bool, studies: &Studies, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Vec<(&'static str, Vec<Key>)>> {
    let (v, a, spot) = beneath(p, c, at, studies).ok_or("put it over the thing to follow in a video first, and the playhead where both can be seen")?;
    let (from, to) = (c.start.max(v.start), c.end().min(v.end()));
    let source = |t: Time| v.shown_time(t, p.frame(), a.duration);
    let (s0, s1) = (source(from), source(to));
    let found = track(a, source(at), spot, (s0.min(s1), s0.max(s1)), stop, progress)?;
    let (Some(first), Some(end)) = (found.first(), found.last()) else { return Err("nothing could be followed there".into()) };
    if end.0 - first.0 < (s1 - s0).abs().min(FLICKS / 2) / 2 {
        return Err("that could not be followed; try a spot with more detail".into());
    }
    let (sx, sy) = (c.props.shift_x, c.props.shift_y);
    let start_scale = c.props_at(at).scale / View::of(p, v, a, at, studies).props.scale;
    let slop = p.frame() / 2;
    let mut path = [vec![], vec![], vec![]];
    let mut t = from;
    while t < to {
        let s = source(t);
        if (first.0 - slop..=end.0 + slop).contains(&s) {
            let i = found.partition_point(|f| f.0 <= s).max(1) - 1;
            // Between two frames of the video the earlier one is on screen.
            let q = found[i].1;
            let view = View::of(p, v, a, t, studies);
            let (x, y) = view.outside(q.x, q.y);
            for (list, val) in path.iter_mut().zip([(x - sx).clamp(-10.0, 10.0), (y - sy).clamp(-10.0, 10.0), (start_scale * q.size * view.props.scale).clamp(0.01, 20.0)]) {
                list.push((t - c.start, val));
            }
        }
        t += p.frame();
    }
    let mut out = vec![];
    for ((name, list), off) in ["x", "y", "scale"].into_iter().zip(&path).zip([0.0015, 0.0015, start_scale * 0.01]) {
        if name == "scale" && !resize {
            continue;
        }
        let mut k = simplify(list, off);
        let mut loose = off;
        while k.len() > 2_000 {
            loose *= 2.0;
            k = simplify(list, loose);
        }
        out.push((name, k));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_go_into_the_picture_and_back() {
        let p = Project::new("t", 1080, 1920, 30);
        let a = Asset { id: "a".into(), path: "".into(), name: "".into(), kind: AssetKind::Video, duration: FLICKS, width: 1600, height: 900, has_audio: false };
        let content = Content::Media { asset: "a".into(), source_in: 0, speed: 1.0, curve: vec![], reversed: false, frozen: false };
        let mut c = crate::edit::clip(content, 0, FLICKS);
        c.props = Props { x: 0.1, y: -0.2, rotation: 25.0, scale: 1.7, flip_h: true, ..Default::default() };
        let mut v = View::of(&p, &c, &a, 0, &Studies::default());
        v.look = [0.9, 0.05, 0.02, -0.03];
        for q in [(0.5, 0.5), (0.1, 0.8), (0.9, 0.3)] {
            let (x, y) = v.outside(q.0, q.1);
            let b = v.inside(x, y);
            assert!((b.0 - q.0).abs() < 1e-4 && (b.1 - q.1).abs() < 1e-4, "{q:?} {b:?}");
        }
        // The middle of a plain clip is where its centre is.
        let plain = View::of(&p, &Clip { props: Props { x: 0.25, ..Default::default() }, ..c }, &a, 0, &Studies::default());
        assert_eq!(plain.outside(0.5, 0.5), (0.25, 0.0));
    }

    #[test]
    fn paths_need_few_keyframes() {
        let line: Vec<(Time, f32)> = (0..100).map(|i| (i, i as f32 * 0.01)).collect();
        assert_eq!(simplify(&line, 0.001).len(), 2);
        let wave: Vec<(Time, f32)> = (0..300).map(|i| (i, (i as f32 * 0.05).sin() * 0.2)).collect();
        let k = simplify(&wave, 0.002);
        assert!(k.len() < 90);
        assert!(wave.iter().all(|(t, v)| (sample_keys(&k, *t).unwrap() - v).abs() < 0.0021));
        assert!(simplify(&[], 0.1).is_empty());
        assert_eq!(simplify(&[(0, 1.0)], 0.1).len(), 1);
    }
}
