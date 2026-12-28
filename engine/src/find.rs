//! Finds things in a clip that are worth an edit: pauses, new scenes and how loud it is.

use crate::audio;
use crate::media::{self, SAMPLE};
use crate::model::*;
use crate::sound::Bank;

const PART: Time = FLICKS / 50;

/// How loud `c` is by itself every 1/50 s, at full volume.
fn loudness(p: &Project, bank: &Bank, c: &Clip, stop: &dyn Fn() -> bool) -> Option<Vec<f32>> {
    let mut alone = p.clone();
    let mut own = c.clone();
    own.transition = None;
    own.keys.remove("volume");
    (own.props.volume, own.props.fade_in, own.props.fade_out) = (1.0, 0, 0);
    alone.tracks = vec![Track { clips: vec![own], ..Track::new(TrackKind::Audio) }];
    let mut block = vec![0f32; (PART / SAMPLE) as usize * 2];
    let list: Vec<f32> = (0..c.duration / PART)
        .map_while(|i| {
            audio::mix(&alone, bank, (c.start + i * PART) / SAMPLE, &mut block);
            (!stop()).then(|| (block.iter().map(|v| v * v).sum::<f32>() / block.len() as f32).sqrt())
        })
        .collect();
    (list.len() as Time == c.duration / PART).then_some(list)
}

fn share(list: &[f32], part: usize) -> f32 {
    let mut s = list.to_vec();
    s.sort_by(f32::total_cmp);
    s.get(s.len() * part / 100).copied().unwrap_or(0.0)
}

/// Stretches of the timeline in which nobody speaks for at least `least`.
pub fn pauses(p: &Project, bank: &Bank, c: &Clip, least: Time, stop: &dyn Fn() -> bool) -> Vec<(Time, Time)> {
    /// Left on both sides, so that words keep their beginnings and ends.
    const MARGIN: Time = FLICKS * 3 / 25;
    let Some(list) = loudness(p, bank, c, stop) else { return vec![] };
    let (loud, floor) = (share(&list, 90), share(&list, 5));
    // Between the noise of the room and the voice, nearer to the room.
    let limit = (floor * 2.5).max(loud * 0.07).max(0.002);
    if limit > loud * 0.5 {
        return vec![];
    }
    let mut out = vec![];
    let mut from = None;
    for i in 0..=list.len() {
        let quiet = list.get(i).is_some_and(|v| *v < limit);
        // A click does not end a pause.
        let click = !quiet && i + 3 < list.len() && list[i..i + 4].iter().filter(|v| **v < limit).count() >= 2 && from.is_some();
        if quiet || click {
            from.get_or_insert(i);
        } else if let Some(f) = from.take() {
            let (a, b) = (f as Time * PART, i as Time * PART);
            if b - a >= least {
                let a = if f == 0 { 0 } else { a + MARGIN };
                let b = if i == list.len() { c.duration } else { b - MARGIN };
                out.push((c.start + a, c.start + b));
            }
        }
    }
    out.retain(|s| s.1 - s.0 >= p.frame() * 2);
    out
}

/// The volume at which `c` is as loud as others treated the same way.
pub fn level(p: &Project, bank: &Bank, c: &Clip, stop: &dyn Fn() -> bool) -> Option<f32> {
    const WANT: f32 = 0.12;
    let list = loudness(p, bank, c, stop)?;
    let gate = share(&list, 95) * 0.15;
    let heard: Vec<f32> = list.into_iter().filter(|v| *v > gate.max(0.0005)).collect();
    if heard.len() < 5 {
        return None;
    }
    let level = (heard.iter().map(|v| v * v).sum::<f32>() / heard.len() as f32).sqrt();
    Some(((WANT / level).clamp(0.1, 4.0) * 100.0).round() / 100.0)
}

/// What a frame looks like, coarsely: a little picture and how its colours are spread.
struct Sight {
    small: [f32; 48],
    spread: [f32; 24],
}
impl Sight {
    fn of(img: &crate::media::Image) -> Sight {
        let (w, h) = (img.width as usize, img.height as usize);
        let (mut small, mut spread) = ([0f32; 48], [0f32; 24]);
        for (i, px) in img.data.chunks_exact(4).enumerate() {
            let cell = (i / w * 4 / h) * 4 + i % w * 4 / w;
            for k in 0..3 {
                small[cell * 3 + k] += px[k] as f32 / 255.0;
                spread[k * 8 + px[k] as usize / 32] += 1.0;
            }
        }
        let n = (w * h) as f32;
        small.iter_mut().for_each(|v| *v /= n / 16.0);
        spread.iter_mut().for_each(|v| *v /= n);
        Sight { small, spread }
    }
    fn apart(&self, o: &Sight) -> f32 {
        let d = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>();
        d(&self.small, &o.small) / 48.0 + d(&self.spread, &o.spread) / 6.0
    }
}

/// Where another shot begins, as moments of the timeline inside `c`.
pub fn scenes(p: &Project, c: &Clip, a: &Asset, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Result<Vec<Time>, String> {
    let shown = |t: Time| c.shown_time(t, p.frame(), a);
    let (s0, s1) = (shown(c.start), shown(c.end() - p.frame()));
    let (lo, hi) = (s0.min(s1), s0.max(s1));
    let mut last: Option<Sight> = None;
    let mut steps: Vec<(Time, f32)> = vec![];
    media::frames(&a.path, (96, 96), lo, hi + 1, &mut |t, img| {
        progress((t - lo) as f32 / (hi - lo).max(1) as f32);
        let now = Sight::of(&img);
        if let Some(l) = &last {
            steps.push((t, now.apart(l)));
        }
        last = Some(now);
        Ok(!stop())
    })?;
    // A cut stands out from the movement around it.
    let mut cuts: Vec<Time> = vec![];
    for (i, (t, d)) in steps.iter().enumerate() {
        let near = &steps[i.saturating_sub(6)..(i + 7).min(steps.len())];
        let usual = near.iter().map(|s| s.1).filter(|v| v != d).sum::<f32>() / (near.len() as f32 - 1.0).max(1.0);
        if *d > 0.12 && *d > usual * 4.0 && near.iter().all(|s| s.1 <= *d) && cuts.last().is_none_or(|l| t - l > FLICKS / 4) {
            cuts.push(*t);
        }
    }
    let side = |t: Time| cuts.partition_point(|cut| *cut <= shown(t) + media::SLOP);
    let mut out = vec![];
    let mut t = c.start + p.frame();
    let mut before = side(c.start);
    while t < c.end() {
        let now = side(t);
        if now != before {
            out.push(t);
            before = now;
        }
        t += p.frame();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Edit, Editor};
    use crate::media::{Pcm, RATE};
    use std::sync::Arc;

    fn with(sound: &dyn Fn(f32) -> f32, seconds: i64) -> (Editor, String, Bank) {
        let mut e = Editor::new(Project::new("t", 64, 64, 30));
        let mut bank = Bank::default();
        let pcm = (0..RATE as i64 * seconds).map(|i| [(sound(i as f32 / RATE as f32) * 32000.0) as i16; 2]).collect();
        e.add_asset(Asset { id: "a".into(), path: "".into(), name: "a".into(), kind: AssetKind::Audio, duration: seconds * FLICKS, width: 0, height: 0, has_audio: true, repeats: false, credit: String::new() });
        bank.pcm.insert("a".into(), Arc::new(Pcm::made(pcm)));
        let id = e.apply(Edit::AddMedia { asset: "a".into(), at: FLICKS, overlay: false, sound: false }, "").unwrap().unwrap();
        (e, id, bank)
    }

    #[test]
    fn pauses_are_found_over_room_noise() {
        let speech = [1.0..3.0, 3.3..5.0, 7.0..9.0f32];
        let sound = |t: f32| if speech.iter().any(|s| s.contains(&t)) { (t * 1400.0).sin() * 0.3 } else { (t * 31_000.0).sin() * 0.004 };
        let (e, id, bank) = with(&sound, 10);
        let c = e.project.clip(&id).unwrap();
        let got: Vec<(f64, f64)> = pauses(&e.project, &bank, c, FLICKS / 2, &|| false).iter().map(|s| (seconds(s.0), seconds(s.1))).collect();
        let want = [(1.0, 1.88), (6.12, 7.88), (10.12, 11.0)];
        assert_eq!(got.len(), 3, "{got:?}");
        assert!(got.iter().zip(want).all(|(a, b)| (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05), "{got:?}");
        // Steady sound and silence hold no pauses.
        for f in [|t: f32| (t * 900.0).sin() * 0.2, |_: f32| 0.0] {
            let (e, id, bank) = with(&f, 4);
            assert!(pauses(&e.project, &bank, e.project.clip(&id).unwrap(), FLICKS / 2, &|| false).is_empty());
        }
    }

    #[test]
    fn loud_and_quiet_end_up_alike() {
        let mut out = vec![];
        for g in [0.05f32, 0.6] {
            let (e, id, bank) = with(&|t| if t < 2.0 { (t * 900.0).sin() * g } else { 0.0 }, 4);
            out.push(level(&e.project, &bank, e.project.clip(&id).unwrap(), &|| false).unwrap() * g);
        }
        assert!((out[0] / out[1] - 1.0).abs() < 0.05, "{out:?}");
        let (e, id, bank) = with(&|_| 0.0, 1);
        assert!(level(&e.project, &bank, e.project.clip(&id).unwrap(), &|| false).is_none());
    }
}
