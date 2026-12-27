//! Follows a thing in a video, so that text and stickers can move with it.

use crate::media;
use crate::model::*;
use crate::plane;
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
    /// Clockwise turn in degrees since the start.
    pub turn: f32,
}

/// The look of the thing when it was pointed at, to come back to when small errors add up.
struct Pattern {
    d: Vec<f32>,
    half: f32,
}
const N: i32 = 12;

impl Pattern {
    /// Every `skip`th place of a square turned by `turn` radians.
    fn of(g: &Grey, x: f32, y: f32, half: f32, turn: f32, skip: i32) -> Pattern {
        let (sin, cos) = turn.sin_cos();
        let k = half / N as f32;
        let row = || (-N..=N).step_by(skip as usize);
        let mut d: Vec<f32> = row()
            .flat_map(|j| row().map(move |i| (i as f32 * k, j as f32 * k)))
            .map(|(i, j)| g.at(x + i * cos - j * sin, y + i * sin + j * cos))
            .collect();
        let mean = d.iter().sum::<f32>() / d.len() as f32;
        d.iter_mut().for_each(|v| *v -= mean);
        let power = d.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-3);
        d.iter_mut().for_each(|v| *v /= power);
        Pattern { d, half }
    }
    /// Likeness from -1 to 1, whatever the light.
    fn like(&self, g: &Grey, x: f32, y: f32, size: f32, turn: f32) -> f32 {
        Pattern::of(g, x, y, self.half * size, turn, 1).d.iter().zip(&self.d).map(|(a, b)| a * b).sum()
    }
}

/// What a new picture says about the thing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Seen {
    Yes,
    /// Something is there, but it looks less and less like the thing: it may be getting covered.
    Unsure,
    /// Covered, or out of the picture.
    No,
}

struct Follower {
    pattern: Pattern,
    last: [Grey; 3],
    x: f32,
    y: f32,
    size: f32,
    turn: f32,
    /// How it looked lately, oldest first. Things change slowly; what covers them does not.
    lately: std::collections::VecDeque<Pattern>,
    /// How it was when it was last recognised.
    known: (Pattern, Spot),
    hidden: bool,
}
/// Pictures after which something that covered it has shown itself.
const BACK: usize = 10;

impl Follower {
    fn new(first: [Grey; 3], x: f32, y: f32) -> Follower {
        let half = HALF * first[0].w.min(first[0].h) as f32;
        let pattern = || Pattern::of(&first[0], x, y, half, 0.0, 1);
        let mut f = Follower {
            pattern: pattern(), known: (pattern(), Spot { x: 0.0, y: 0.0, size: 1.0, turn: 0.0 }), last: first,
            x, y, size: 1.0, turn: 0.0, lately: Default::default(), hidden: false,
        };
        f.known.1 = f.spot();
        f
    }

    fn step(&mut self, now: [Grey; 3]) -> Seen {
        if self.hidden {
            self.find(&now[0]);
            self.last = now;
            return if self.hidden { Seen::No } else { Seen::Yes };
        }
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
            let away = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0, a.1 - b.1);
            let pairs: Vec<_> = (0..moved.len())
                .flat_map(|a| (0..a).map(move |b| (a, b)))
                .map(|(a, b)| (away(moved[a].0, moved[b].0), away(moved[a].1, moved[b].1)))
                .filter(|(a, _)| a.0.hypot(a.1) > half * 0.5)
                .collect();
            if pairs.len() > 5 {
                self.size = (self.size * middle(pairs.iter().map(|(a, b)| b.0.hypot(b.1) / a.0.hypot(a.1)).collect()).clamp(0.9, 1.1)).clamp(0.2, 5.0);
                self.turn += middle(pairs.iter().map(|(a, b)| (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1)).collect()).clamp(-0.5, 0.5);
            }
            // The points lie evenly around the middle, so what they share is how that moved.
            self.x += middle(moved.iter().map(|m| m.1.0 - m.0.0).collect());
            self.y += middle(moved.iter().map(|m| m.1.1 - m.0.1).collect());
        }
        // Compare with how it looked at first, close by, or wider when it was lost.
        let reach = if moved.len() >= 5 { 3.0 } else { (half * 1.5).min(24.0) };
        let mut best = (self.pattern.like(&now[0], self.x, self.y, self.size, self.turn) + 0.01, self.x, self.y);
        for step in [reach / 3.0, reach / 9.0, reach / 27.0] {
            let (cx, cy) = (best.1, best.2);
            for j in -3..=3 {
                for i in -3..=3 {
                    let (x, y) = (cx + i as f32 * step, cy + j as f32 * step);
                    let l = self.pattern.like(&now[0], x, y, self.size, self.turn);
                    if l > best.0 {
                        best = (l, x, y);
                    }
                }
            }
        }
        if best.0 > 0.75 {
            (self.x, self.y) = (best.1, best.2);
            // Small errors add up in the turn and size too.
            best.0 = self.fit(&now[0], [0.04, 0.02, 0.01]);
        }
        let look = Pattern::of(&now[0], self.x, self.y, self.pattern.half * self.size, self.turn, 1);
        let same = |p: &Pattern| p.d.iter().zip(&look.d).map(|(a, b)| a * b).sum::<f32>();
        let lately = self.lately.front().map_or(1.0, same);
        let (w, h) = (now[0].w as f32, now[0].h as f32);
        let inside = (0.0..w).contains(&self.x) && (0.0..h).contains(&self.y);
        self.last = now;
        let seen = if !inside || (best.0 < 0.4 && lately < 0.45) || (moved.len() < 5 && best.0 < 0.6) {
            Seen::No
        } else if best.0 > 0.7 || lately > 0.7 {
            Seen::Yes
        } else {
            Seen::Unsure
        };
        match seen {
            Seen::No => {
                self.hidden = true;
                self.lately.clear();
                (self.size, self.turn) = (self.known.1.size, self.known.1.turn.to_radians());
            }
            Seen::Yes => {
                // As it was before anything could have begun to cover it.
                if self.lately.len() >= BACK {
                    self.known.0 = self.lately.pop_front().unwrap();
                }
                self.known.1 = self.spot();
                self.lately.push_back(look);
            }
            Seen::Unsure => {}
        }
        seen
    }

    /// Looks for it everywhere, as it was at first or before it went.
    fn find(&mut self, g: &Grey) {
        const SKIP: i32 = 4;
        let (w, h) = (g.w as f32, g.h as f32);
        let mut best: Option<(f32, f32, f32, f32, f32)> = None;
        let mut second = 0f32;
        let ways = [(true, 1.0, 0.0), (false, self.size, self.turn), (true, self.size, self.turn), (true, self.size, self.turn + 0.35), (true, self.size, self.turn - 0.35)];
        for (n, (first, size, turn)) in ways.into_iter().enumerate() {
            if n > 0 && first && (size - 1.0).abs() < 0.05 && turn.abs() < 0.05 {
                continue;
            }
            let p = if first { &self.pattern } else { &self.known.0 };
            let half = self.pattern.half * size;
            // Fewer places to look at a glance.
            let few: Vec<f32> = (0..=2 * N as usize).step_by(SKIP as usize).flat_map(|j| (0..=2 * N as usize).step_by(SKIP as usize).map(move |i| j * (2 * N as usize + 1) + i)).map(|i| p.d[i]).collect();
            let mean = few.iter().sum::<f32>() / few.len() as f32;
            let power = few.iter().map(|v| (v - mean).powi(2)).sum::<f32>().sqrt().max(1e-6);
            let step = (half / 5.0).max(1.5);
            let mut y = half * 0.5;
            while y < h - half * 0.5 {
                let mut x = half * 0.5;
                while x < w - half * 0.5 {
                    let l: f32 = Pattern::of(g, x, y, half, turn, SKIP).d.iter().zip(&few).map(|(a, b)| a * (b - mean) / power).sum();
                    if l > 0.5 {
                        let (l, x, y) = settle(p, g, (l, x, y), size, turn, step);
                        match &mut best {
                            Some(b) if (b.1 - x).hypot(b.2 - y) < half => {
                                if l > b.0 {
                                    *b = (l, x, y, size, turn);
                                }
                            }
                            Some(b) if l > b.0 => {
                                second = b.0;
                                *b = (l, x, y, size, turn);
                            }
                            None => best = Some((l, x, y, size, turn)),
                            _ => second = second.max(l),
                        }
                    }
                    x += step;
                }
                y += step;
            }
        }
        // Two places that look alike could be either.
        if let Some((l, x, y, size, turn)) = best
            && l > 0.8 && l - second > 0.08
        {
            (self.x, self.y, self.size, self.turn, self.hidden) = (x, y, size, turn, false);
            // Close the last of the difference in size and turn.
            self.fit(g, [0.08, 0.04, 0.02]);
        }
    }

    /// Improves the size and turn a little. Answers with the likeness.
    fn fit(&mut self, g: &Grey, steps: [f32; 3]) -> f32 {
        let mut best = self.pattern.like(g, self.x, self.y, self.size, self.turn);
        for k in steps {
            for (size, turn) in [(1.0, k), (1.0, -k), (1.0 + k, 0.0), (1.0 - k, 0.0)] {
                let (size, turn) = ((self.size * size).clamp(0.2, 5.0), self.turn + turn);
                let l = self.pattern.like(g, self.x, self.y, size, turn);
                if l > best {
                    (best, self.size, self.turn) = (l, size, turn);
                }
            }
        }
        best
    }

    fn spot(&self) -> Spot {
        Spot { x: (self.x + 0.5) / self.last[0].w as f32, y: (self.y + 0.5) / self.last[0].h as f32, size: self.size, turn: self.turn.to_degrees() }
    }
}

/// The best place near a promising one.
fn settle(p: &Pattern, g: &Grey, (_, x, y): (f32, f32, f32), size: f32, turn: f32, reach: f32) -> (f32, f32, f32) {
    let mut best = (p.like(g, x, y, size, turn), x, y);
    for step in [reach / 2.0, reach / 4.0, reach / 8.0] {
        let (cx, cy) = (best.1, best.2);
        for (i, j) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)] {
            let (x, y) = (cx + i * step, cy + j * step);
            let l = p.like(g, x, y, size, turn);
            if l > best.0 {
                best = (l, x, y);
            }
        }
    }
    best
}

/// Notes where it was seen. Places from just before it was covered are doubtful and left out.
#[derive(Default)]
struct Path {
    sure: Vec<(Time, Spot)>,
    doubt: Vec<(Time, Spot)>,
}
impl Path {
    fn add(&mut self, t: Time, seen: Seen, at: Spot) {
        match seen {
            Seen::Yes => {
                self.sure.append(&mut self.doubt);
                self.sure.push((t, at));
            }
            Seen::Unsure => self.doubt.push((t, at)),
            Seen::No => self.doubt.clear(),
        }
    }
}

/// Where the thing at `spot` at `start` is between `from` and `to`, in order of source time.
pub fn track(a: &Asset, start: Time, (x, y): (f32, f32), (from, to): (Time, Time), stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Vec<(Time, Spot)>> {
    let bound = (SHORT, SHORT);
    let all = (to - from).max(1) as f32;
    let begin = |g: [Grey; 3]| {
        let (w, h) = (g[0].w as f32, g[0].h as f32);
        Follower::new(g, x * w - 0.5, y * h - 0.5)
    };
    // The frame on screen at `start` usually began a little earlier.
    let mut shown: Option<(Time, [Grey; 3])> = None;
    let mut now: Option<Follower> = None;
    let mut after = Path::default();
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
            after.add(t0, Seen::Yes, f.spot());
            f
        });
        let seen = f.step(g);
        after.add(t, seen, f.spot());
        Ok(!stop())
    })?;
    let Some((t0, g)) = shown else { return Err("the video could not be read there".into()) };
    let mut after = after.sure;
    if after.is_empty() {
        after.push((t0, begin(g.clone()).spot()));
    }
    // Likewise for the first frame that is needed.
    let from = (from - FLICKS / 10).max(0);
    let mut f = begin(g);
    let mut before = Path::default();
    let mut end = t0;
    while end > from && !stop() {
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
            if stop() {
                break;
            }
            let seen = f.step(study::levels(g));
            before.add(t, seen, f.spot());
        }
        end = begin;
    }
    let mut before = before.sure;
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
        let steady = study::wants_steady(p, c).then(|| studies.steady(c, c.shown_time(t, p.frame(), a))).flatten();
        View { half: (aw * fit, ah * fit), aspect: aw / ah, look: steady.unwrap_or([1.0, 0.0, 0.0, 0.0]), canvas: (w, h), props }
    }
    fn centre(&self) -> (f32, f32) {
        (self.props.x + self.props.shift_x, self.props.y + self.props.shift_y)
    }
    /// From canvases off the middle to a place in the picture, 0..1.
    fn inside(&self, x: f32, y: f32) -> (f32, f32) {
        let (cx, cy) = self.centre();
        let at = (((x - cx) * self.canvas.0) as f64, ((y - cy) * self.canvas.1) as f64);
        // Behind whoever looks there is nothing.
        let at = plane::back(&self.props, self.half).and_then(|m| plane::put(&m, at)).unwrap_or((-9.0, -9.0));
        let (mut u, mut v) = (at.0 as f32 - 0.5, at.1 as f32 - 0.5);
        if self.props.flip_h { u = -u }
        if self.props.flip_v { v = -v }
        let [a, b, tx, ty] = self.look;
        let q = u * self.aspect;
        ((a * q - b * v + tx) / self.aspect + 0.5, b * q + a * v + ty + 0.5)
    }
    /// How far something that turned in the source seems turned on the canvas, in degrees.
    fn turned(&self, turn: f32) -> f32 {
        let own = turn - self.look[1].atan2(self.look[0]).to_degrees();
        self.props.rotation + if self.props.flip_h != self.props.flip_v { -own } else { own }
    }
    fn outside(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, tx, ty] = self.look;
        let (qx, qy) = ((x - 0.5) * self.aspect - tx, y - 0.5 - ty);
        let n = (a * a + b * b).max(1e-6);
        let (mut u, mut v) = ((a * qx + b * qy) / n / self.aspect, (a * qy - b * qx) / n);
        if self.props.flip_h { u = -u }
        if self.props.flip_v { v = -v }
        let (cx, cy) = self.centre();
        let at = plane::put(&plane::forward(&self.props, self.half), (u as f64 * 2.0, v as f64 * 2.0)).unwrap_or_default();
        (cx + at.0 as f32 / self.canvas.0, cy + at.1 as f32 / self.canvas.1)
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

/// Places on the canvas, from its middle, as places in the file's own picture: from its centre,
/// 1 being its edge.
pub fn into_picture(p: &Project, c: &Clip, at: Time, places: &[[f32; 2]], studies: &Studies) -> Option<Vec<[f32; 2]>> {
    let Content::Media { asset, .. } = &c.content else { return None };
    let v = View::of(p, c, p.assets.get(asset)?, at, studies);
    Some(places.iter().map(|q| v.inside(q[0], q[1])).map(|(x, y)| [x * 2.0 - 1.0, y * 2.0 - 1.0]).collect())
}

/// How many picture heights one canvas height is where `c` is shown.
pub fn picture_scale(p: &Project, c: &Clip, at: Time, studies: &Studies) -> Option<f32> {
    let Content::Media { asset, .. } = &c.content else { return None };
    let v = View::of(p, c, p.assets.get(asset)?, at, studies);
    Some(v.canvas.1 / (v.half.1 * 2.0).max(1.0) * v.look[0].hypot(v.look[1]))
}

/// Keyframes that make `c` move with what is beneath it at `at`.
pub fn keys(p: &Project, c: &Clip, at: Time, resize: bool, turn: bool, studies: &Studies, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Vec<(&'static str, Vec<Key>)>> {
    let (v, a, spot) = beneath(p, c, at, studies).ok_or("put it over the thing to follow in a video first, and the playhead where both can be seen")?;
    let (from, to) = (c.start.max(v.start), c.end().min(v.end()));
    let source = |t: Time| v.shown_time(t, p.frame(), a);
    let (s0, s1) = (source(from), source(to));
    let found = track(a, source(at), spot, (s0.min(s1), s0.max(s1)), stop, progress)?;
    let (Some(first), Some(end)) = (found.first(), found.last()) else { return Err("nothing could be followed there".into()) };
    if end.0 - first.0 < (s1 - s0).abs().min(FLICKS / 2) / 2 {
        return Err("that could not be followed; try a spot with more detail".into());
    }
    let (sx, sy) = (c.props.shift_x, c.props.shift_y);
    let start_scale = c.props_at(at).scale / View::of(p, v, a, at, studies).props.scale;
    let slop = p.frame() / 2;
    let mut path = [vec![], vec![], vec![], vec![]];
    let start_turn = c.props_at(at).rotation - View::of(p, v, a, at, studies).turned(0.0);
    let mut t = from;
    while t < to {
        let s = source(t);
        if (first.0 - slop..=end.0 + slop).contains(&s) {
            let i = found.partition_point(|f| f.0 <= s).max(1) - 1;
            // Between two frames of the video the earlier one is on screen. While the thing was
            // hidden, go evenly to where it came back.
            let mut q = found[i].1;
            if let Some(n) = found.get(i + 1).filter(|n| n.0 - found[i].0 > FLICKS / 8) {
                let k = ((s - found[i].0).max(0) as f32 / (n.0 - found[i].0) as f32).min(1.0);
                let mix = |a: f32, b: f32| a + (b - a) * k;
                q = Spot { x: mix(q.x, n.1.x), y: mix(q.y, n.1.y), size: mix(q.size, n.1.size), turn: mix(q.turn, n.1.turn) };
            }
            let view = View::of(p, v, a, t, studies);
            let (x, y) = view.outside(q.x, q.y);
            for (list, val) in path.iter_mut().zip([(x - sx).clamp(-10.0, 10.0), (y - sy).clamp(-10.0, 10.0), (start_scale * q.size * view.props.scale).clamp(0.01, 20.0), (start_turn + view.turned(q.turn)).clamp(-36_000.0, 36_000.0)]) {
                list.push((t - c.start, val));
            }
        }
        t += p.frame();
    }
    let mut out = vec![];
    for ((name, list), off) in ["x", "y", "scale", "rotation"].into_iter().zip(&path).zip([0.0015, 0.0015, start_scale * 0.01, 0.5]) {
        if (name == "scale" && !resize) || (name == "rotation" && !turn) {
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
        let a = Asset { id: "a".into(), path: "".into(), name: "".into(), kind: AssetKind::Video, duration: FLICKS, width: 1600, height: 900, has_audio: false, repeats: false, credit: String::new() };
        let content = Content::Media { asset: "a".into(), source_in: 0, speed: 1.0, curve: vec![], reversed: false, frozen: false };
        let mut c = crate::edit::clip(content, 0, FLICKS);
        c.props = Props { x: 0.1, y: -0.2, rotation: 25.0, scale: 1.7, flip_h: true, ..Default::default() };
        let mut v = View::of(&p, &c, &a, 0, &Studies::default());
        v.look = [0.9, 0.05, 0.02, -0.03];
        v.props.tilt_x = 30.0;
        v.props.pin = vec![[-0.9, -1.0], [1.0, -0.8], [1.1, 1.0], [-1.0, 0.7]];
        for q in [(0.5, 0.5), (0.1, 0.8), (0.9, 0.3)] {
            let (x, y) = v.outside(q.0, q.1);
            let b = v.inside(x, y);
            assert!((b.0 - q.0).abs() < 1e-4 && (b.1 - q.1).abs() < 1e-4, "{q:?} {b:?}");
        }
        // The middle of a plain clip is where its centre is.
        let plain = View::of(&p, &Clip { props: Props { x: 0.25, ..Default::default() }, ..c }, &a, 0, &Studies::default());
        assert_eq!(plain.outside(0.5, 0.5), (0.25, 0.0));
    }

    /// A patch of detail before another; it can turn, move, and go behind a bar.
    fn scene(x: f32, y: f32, turn: f32, bar: Option<f32>) -> [Grey; 3] {
        let noise = |i: i32, j: i32, seed: i32| {
            let v = (i.wrapping_mul(374_761_393) ^ j.wrapping_mul(668_265_263) ^ seed.wrapping_mul(951_274_213)).wrapping_mul(1_274_126_177);
            ((v ^ (v >> 13)) & 255) as f32
        };
        let soft = |x: f32, y: f32, seed: i32| {
            let (i, j) = (x.floor(), y.floor());
            let (u, v) = (x - i, y - j);
            let n = |a, b| noise(i as i32 + a, j as i32 + b, seed);
            (n(0, 0) * (1.0 - u) + n(1, 0) * u) * (1.0 - v) + (n(0, 1) * (1.0 - u) + n(1, 1) * u) * v
        };
        let (w, h) = (480usize, 270usize);
        let (sin, cos) = turn.sin_cos();
        let mut data = Vec::with_capacity(w * h * 4);
        for j in 0..h {
            for i in 0..w {
                let (dx, dy) = (i as f32 - x, j as f32 - y);
                let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
                let mut c = soft(i as f32 / 14.0, j as f32 / 14.0, 1) * 0.5 + 40.0;
                if u.abs() < 30.0 && v.abs() < 30.0 {
                    c = soft(u / 9.0 + 50.0, v / 9.0 + 50.0, 2);
                }
                if bar.is_some_and(|b| (i as f32 - b).abs() < 50.0) {
                    c = soft(i as f32 / 20.0, j as f32 / 5.0, 3) * 0.4 + 90.0;
                }
                data.extend([c as u8, c as u8, c as u8, 255]);
            }
        }
        study::levels(Grey::new(media::Image::new(w as u32, h as u32, 0, data)))
    }

    #[test]
    fn a_turning_thing_is_followed_all_the_way_round() {
        let at = |i: i32| (120.0 + i as f32 * 2.0, 130.0 + (i as f32 * 0.1).sin() * 20.0, i as f32 * 0.08);
        let (x, y, r) = at(0);
        let mut f = Follower::new(scene(x, y, r, None), x, y);
        for i in 1..100 {
            let (x, y, r) = at(i);
            assert_eq!(f.step(scene(x, y, r, None)), Seen::Yes, "{i}");
            assert!((f.x - x).hypot(f.y - y) < 2.0, "{i}: {} {} is not {x} {y}", f.x, f.y);
            assert!((f.turn - r).abs() < 0.06 && (f.size - 1.0).abs() < 0.06, "{i}: turn {} {r} size {}", f.turn, f.size);
        }
    }

    #[test]
    fn a_hidden_thing_is_found_again_and_nothing_else_is() {
        let at = |i: i32| (60.0 + i as f32 * 3.0, 130.0);
        let mut f = Follower::new(scene(60.0, 130.0, 0.0, Some(240.0)), 60.0, 130.0);
        let mut path = Path::default();
        for i in 1..110 {
            let (x, y) = at(i);
            let seen = f.step(scene(x, y, 0.0, Some(240.0)));
            path.add(i as Time, seen, f.spot());
        }
        for (t, s) in &path.sure {
            let x = (at(*t as i32).0 + 0.5) / 480.0;
            assert!((s.x - x).abs() < 0.03, "{t}: {} is not {x}", s.x);
        }
        let seen = |r: std::ops::Range<Time>| path.sure.iter().filter(|s| r.contains(&s.0)).count();
        assert!(seen(0..35) > 25, "before {}", seen(0..35));
        assert_eq!(seen(48..72), 0, "while covered");
        assert!(seen(88..110) > 18, "after {}", seen(88..110));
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
