//! A first cut made by itself: picks the best moments of several videos and lays them out, on the
//! beats of a tune if there is one. The result is an ordinary project to go on with.

use crate::edit;
use crate::media::{Image, VideoDecoder};
use crate::model::*;

type Res<T> = Result<T, String>;

/// Files and moments in each that are looked at, at most.
pub const FILES: usize = 60;
const LOOKS: i64 = 160;
const STEP: Time = FLICKS / 2;
/// The shortest a shot may be, and how long it is without a tune.
const SHORT: f64 = 0.8;
const USUAL: f64 = 2.4;

/// How good a moment is, and how much it differs from the one before.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub t: Time,
    pub good: f32,
    pub change: f32,
}

struct Look {
    grey: Vec<f32>,
    w: usize,
}

fn look(img: &Image) -> (Look, f32, f32) {
    let (iw, ih) = (img.width as usize, img.height as usize);
    let k = iw.max(ih).div_ceil(160).max(1);
    let (w, h) = (iw / k, ih / k);
    let light = |x: usize, y: usize| {
        let p = &img.data[(y * iw + x) * 4..];
        (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0
    };
    let grey: Vec<f32> = (0..w * h).map(|i| light(i % w * k, i / w * k)).collect();
    // Detail that is in focus, and light that is neither lost in black nor in white.
    let (mut fine, mut lost) = (0f32, 0f32);
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let i = y * w + x;
            fine += (4.0 * grey[i] - grey[i - 1] - grey[i + 1] - grey[i - w] - grey[i + w]).abs().min(0.4);
            lost += (grey[i] < 0.03 || grey[i] > 0.98) as u8 as f32;
        }
    }
    let n = (w * h).max(1) as f32;
    (Look { grey, w }, fine / n, lost / n)
}

/// Looks through a video. Nothing if it was stopped.
pub fn study(a: &Asset, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Res<Vec<Moment>> {
    let mut d = VideoDecoder::open(&a.path, 256, 256)?;
    let step = STEP.max(a.duration / LOOKS);
    let n = (a.duration / step).max(1);
    let mut out: Vec<(Moment, f32)> = vec![];
    let mut last: Option<Look> = None;
    let mut people = 0f32;
    for i in 0..n {
        if stop() {
            return Ok(vec![]);
        }
        progress(i as f32 / n as f32);
        let t = i * step + step / 2;
        // A damaged stretch is no reason to give up on the rest.
        let Ok(img) = d.frame_at(t) else { continue };
        let (now, fine, lost) = look(&img);
        let change = last.as_ref().filter(|l| l.w == now.w && l.grey.len() == now.grey.len()).map_or(0.0, |l| {
            l.grey.iter().zip(&now.grey).map(|(a, b)| (a - b).abs()).sum::<f32>() / now.grey.len().max(1) as f32
        });
        if i % 2 == 0 {
            let img = Image::new(img.width, img.height, img.quarter_turns, img.data.clone());
            let m = crate::study::people(img)?;
            people = m.iter().filter(|v| **v > 0.6).count() as f32 / m.len() as f32;
        }
        // Some movement is better than none, much of it is a camera being swung around.
        let lively = (change / 0.05).min(1.0) - ((change - 0.12) / 0.1).clamp(0.0, 1.0);
        let good = 0.25 * lively - 0.8 * lost + 0.35 * (people * 8.0).min(1.0) - 0.15 * ((people - 0.7) * 4.0).clamp(0.0, 1.0);
        out.push((Moment { t, good, change }, fine));
        last = Some(now);
    }
    // Sharp compared to the rest of the same video: blur in one is texture in another.
    let mut sorted: Vec<f32> = out.iter().map(|m| m.1).collect();
    sorted.sort_by(f32::total_cmp);
    let high = sorted.get(sorted.len() * 9 / 10).copied().unwrap_or(1.0).max(1e-4);
    Ok(out.into_iter().map(|(m, fine)| Moment { good: m.good + 0.6 * (fine / high).min(1.0), ..m }).collect())
}

/// The best stretches of these lengths that do not touch, each within one shot, in order of time.
fn best(moments: &[Moment], whole: Time, lengths: &[Time]) -> Vec<(Time, Time)> {
    let mut taken: Vec<(Time, Time)> = vec![];
    let step = moments.windows(2).map(|w| w[1].t - w[0].t).min().unwrap_or(STEP);
    for &len in lengths {
        let free = |from: Time, apart: Time| taken.iter().all(|(a, b)| from >= *b + apart || from + len + apart <= *a);
        let value = |from: Time| {
            let inside = || moments.iter().filter(|m| m.t >= from - step / 2 && m.t < from + len + step / 2);
            let n = inside().count().max(1) as f32;
            let mean = inside().map(|m| m.good).sum::<f32>() / n;
            // Another shot begins in between.
            let cut = inside().skip(1).any(|m| m.change > 0.2);
            mean - if cut { 1.5 } else { 0.0 } - if from < FLICKS / 3 { 0.08 } else { 0.0 }
        };
        let starts = || (0..=((whole - len).max(0) / (step / 2).max(1))).map(|i| i * (step / 2));
        let pick = |apart: Time| starts().filter(|f| f + len <= whole && free(*f, apart)).max_by(|a, b| value(*a).total_cmp(&value(*b)));
        if let Some(from) = pick(FLICKS).or_else(|| pick(0)) {
            taken.push((from, from + len));
        }
    }
    taken.sort();
    taken
}

/// Lengths of `n` or more shots that together fill about `length`, changing on beats.
fn rhythm(beats: &[Time], length: Time, n: usize) -> Vec<Time> {
    if beats.len() < 4 {
        // Not all alike: that would tire.
        let each = (seconds(length) / n as f64).clamp(SHORT, USUAL);
        let count = ((seconds(length) / each).round() as usize).max(n);
        return (0..count).map(|i| from_seconds(each * [1.0, 0.8, 1.2][i % 3])).collect();
    }
    let gap = seconds(beats[beats.len() - 1] - beats[0]) / (beats.len() - 1) as f64;
    let wanted = (seconds(length) / n as f64).min(USUAL).max(SHORT);
    let every = ((wanted / gap).round() as usize).max((SHORT / gap).ceil() as usize).max(1);
    let mut out = vec![];
    let (mut at, mut i) = (0, 0);
    while at < length || out.len() < n {
        // Now and then two short ones instead of one long.
        let half = every / 2;
        let many = if half > 0 && half as f64 * gap >= SHORT && out.len() % 5 > 2 { half } else { every };
        i += many;
        let Some(next) = beats.get(i).copied() else { break };
        if next > at {
            out.push(next - at);
            at = next;
        }
    }
    out
}

pub struct Tune {
    pub asset: Asset,
    pub beats: Vec<Time>,
}

/// Lays out a film of about `length`. `studied` are the moments of each file; photos have none.
pub fn cut(mut p: Project, files: &[(Asset, Vec<Moment>)], tune: Option<Tune>, length: Time) -> Res<Project> {
    if files.is_empty() || files.iter().any(|f| f.0.kind == AssetKind::Audio) {
        return Err("choose videos or photos".into());
    }
    // A tune that has a slow beginning still starts with a shot at once.
    let first = tune.as_ref().and_then(|t| t.beats.first()).copied().unwrap_or(0);
    let beats: Vec<Time> = tune.iter().flat_map(|t| &t.beats).map(|b| b - first).collect();
    let length = tune.as_ref().map_or(length, |t| length.min(t.asset.duration - first)).max(FLICKS);
    let lengths = rhythm(&beats, length, files.len());
    // Each file gets one; long videos get more, but not as many more as they are longer.
    let weight = |a: &Asset| if a.kind == AssetKind::Image { 0.0 } else { seconds(a.duration).sqrt() };
    let mut shares = vec![1usize; files.len()];
    for _ in files.len()..lengths.len() {
        let i = (0..files.len()).max_by(|&i, &j| {
            let v = |i: usize| weight(&files[i].0) / (shares[i] as f64 + 0.5);
            v(i).total_cmp(&v(j)).then(j.cmp(&i))
        });
        let i = i.unwrap_or(0);
        if weight(&files[i].0) == 0.0 {
            break; // Only photos: each is shown once.
        }
        shares[i] += 1;
    }
    let mut next = lengths.into_iter();
    let frame = p.frame();
    let mut at = 0;
    let mut clips: Vec<Clip> = vec![];
    for ((a, moments), n) in files.iter().zip(shares) {
        let own: Vec<Time> = next.by_ref().take(n).collect();
        if own.is_empty() {
            break;
        }
        p.assets.insert(a.id.clone(), a.clone());
        let media = |from: Time| Content::Media { asset: a.id.clone(), source_in: from, speed: 1.0, curve: vec![], reversed: false, frozen: false };
        // Ends are rounded, not lengths, so that shots stay on the beat to the end.
        let mut add = |from: Time, exact: Time, zoom: bool| {
            let start = clips.last().map_or(0, Clip::end);
            let end = p.snap(at + exact).max(start + frame);
            at += exact;
            let room = if a.kind == AssetKind::Image { MAX_TIME } else { (a.duration - from).div_euclid(frame) * frame };
            let mut c = edit::clip(media(from), start, (end - start).min(room).max(frame));
            c.props.fill = true;
            c.props.volume = if tune.is_some() { 0.0 } else { 1.0 };
            if zoom {
                let (a, b) = if clips.len() % 2 == 0 { (1.0, 1.12) } else { (1.12, 1.0) };
                c.keys.insert("scale".into(), vec![Key { ease: Ease::Steady, ..Key::new(0, a) }, Key::new(c.duration, b)]);
            }
            clips.push(c);
        };
        if a.kind == AssetKind::Image {
            own.iter().for_each(|l| add(0, *l, true));
        } else {
            let mut sorted = own.clone();
            sorted.sort_by_key(|l| std::cmp::Reverse(*l));
            let sorted: Vec<Time> = sorted.into_iter().map(|l| l.min(a.duration)).collect();
            let found = best(moments, a.duration, &sorted);
            // The stretches are at least as long as what is laid on them, if there is room.
            for (l, (from, to)) in own.iter().zip(&found) {
                let from = if from + l > a.duration { (a.duration - l).max(0) } else { (*from).min(to - (*l).min(to - from)) };
                add(from, *l, false);
            }
        }
    }
    if clips.is_empty() {
        return Err("nothing in these files could be used".into());
    }
    p.tracks[0].clips = clips;
    edit::tidy(&mut p);
    if let Some(t) = tune {
        let end = p.duration();
        let mut c = edit::clip(Content::Media { asset: t.asset.id.clone(), source_in: first, speed: 1.0, curve: vec![], reversed: false, frozen: false }, 0, end.min((t.asset.duration - first).div_euclid(frame) * frame).max(frame));
        c.props.fade_out = from_seconds(1.5).min(c.duration / 2);
        c.beats = t.beats;
        p.assets.insert(t.asset.id.clone(), t.asset);
        let mut track = Track::new(TrackKind::Audio);
        track.clips.push(c);
        p.tracks.push(track);
    }
    p.validate()?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(id: u32, kind: AssetKind, length: f64) -> Asset {
        Asset { id: format!("{id:032x}"), path: "x".into(), name: "x".into(), kind, duration: from_seconds(length), width: 1920, height: 1080, has_audio: true, repeats: false, credit: String::new() }
    }
    fn moments(length: f64, good: impl Fn(f64) -> f32) -> Vec<Moment> {
        (0..(length * 2.0) as i64).map(|i| i as f64 / 2.0 + 0.25).map(|t| Moment { t: from_seconds(t), good: good(t), change: if (t - 10.25).abs() < 0.01 { 0.5 } else { 0.02 } }).collect()
    }

    #[test]
    fn the_best_moments_are_cut_to_the_beat() {
        let videos = [
            (file(1, AssetKind::Video, 30.0), moments(30.0, |t| if (20.0..24.0).contains(&t) { 1.0 } else { 0.1 })),
            (file(2, AssetKind::Image, 0.0), vec![]),
            (file(3, AssetKind::Video, 8.0), moments(8.0, |t| t as f32 / 8.0)),
        ];
        let beats: Vec<Time> = (0..80).map(|i| from_seconds(0.4 + i as f64 * 0.5)).collect();
        let tune = Tune { asset: file(9, AssetKind::Audio, 60.0), beats: beats.clone() };
        let p = cut(Project::new("x", 1080, 1920, 30), &videos, Some(tune), 15 * FLICKS).unwrap();
        let clips = &p.tracks[0].clips;
        assert!((13.0..18.0).contains(&seconds(p.duration())), "{}", seconds(p.duration()));
        assert!(clips.len() >= 5);
        // Each change is on a beat, heard where the tune now starts.
        for c in &clips[1..] {
            let near = beats.iter().map(|b| (b - beats[0] - c.start).abs()).min().unwrap();
            assert!(near <= p.frame(), "{} is off the beat", seconds(c.start));
        }
        let from = |c: &Clip| c.source_time(c.start);
        assert!(clips.iter().any(|c| (from_seconds(19.0)..from_seconds(23.0)).contains(&from(c))), "the best part is missing");
        assert!(clips.iter().filter(|c| c.end() - c.start > FLICKS).all(|c| !(from(c) < from_seconds(9.7) && from(c) + c.duration > from_seconds(10.6)) || c.duration > 10 * FLICKS || !matches!(&c.content, Content::Media { asset, .. } if asset.ends_with('1'))));
        assert_eq!(p.tracks.last().unwrap().kind, TrackKind::Audio);
    }

    #[test]
    fn odd_choices_still_make_a_film() {
        let new = || Project::new("x", 1920, 1080, 30);
        // Short videos, no tune, more files than fit.
        let many: Vec<_> = (1..40).map(|i| (file(i, AssetKind::Video, 0.5), moments(0.5, |_| 0.5))).collect();
        let p = cut(new(), &many, None, 10 * FLICKS).unwrap();
        assert_eq!(p.tracks[0].clips.len(), 39);
        let photos: Vec<_> = (1..4).map(|i| (file(i, AssetKind::Image, 0.0), vec![])).collect();
        assert_eq!(cut(new(), &photos, None, 30 * FLICKS).unwrap().tracks[0].clips.len(), 3);
        // Everything fails to be studied, and the tune is hardly there.
        let tune = Tune { asset: file(9, AssetKind::Audio, 0.6), beats: vec![] };
        cut(new(), &[(file(1, AssetKind::Video, 3.0), vec![])], Some(tune), 30 * FLICKS).unwrap();
        assert!(cut(new(), &[], None, FLICKS).is_err());
    }
}
