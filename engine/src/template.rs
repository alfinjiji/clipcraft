//! Templates: whole projects whose pictures are places to fill. No I/O.

use crate::edit;
use crate::model::*;
use serde_json::{Value, json};

fn slot(i: usize) -> String {
    format!("{:032x}", i + 1)
}

/// Pictures to fill, in the order they first appear.
pub fn slots(p: &Project) -> Vec<String> {
    let mut seen: Vec<(Time, usize, String)> = vec![];
    for (ti, t) in p.tracks.iter().enumerate().filter(|(_, t)| t.kind != TrackKind::Audio) {
        for c in &t.clips {
            let Content::Media { asset, .. } = &c.content else { continue };
            match seen.iter_mut().find(|s| s.2 == *asset) {
                Some(s) => (s.0, s.1) = (s.0, s.1).min((c.start, ti)),
                None => seen.push((c.start, ti, asset.clone())),
            }
        }
    }
    seen.sort();
    seen.into_iter().map(|s| s.2).collect()
}

/// A new project with `files` in the places. Too few files are used again.
pub fn fill(t: &Project, files: &[Asset], name: &str) -> Result<Project, String> {
    if files.is_empty() || files.iter().any(|a| a.kind == AssetKind::Audio) {
        return Err("choose photos or videos for this template".into());
    }
    let mut p = t.clone();
    p.id = new_id();
    p.name = name.into();
    let places = slots(t);
    let find = |id: &str| places.iter().position(|s| s == id).map(|i| &files[i % files.len()]);
    // Music that came with a saved template stays.
    p.assets.retain(|id, _| !places.contains(id));
    for a in files.iter().take(places.len()) {
        p.assets.insert(a.id.clone(), a.clone());
    }
    let frame = p.frame();
    for t in &mut p.tracks {
        let sound = t.kind == TrackKind::Audio;
        t.clips.retain_mut(|c| {
            let before = c.clone();
            let Content::Media { asset, source_in, speed, curve, reversed, frozen } = &mut c.content else { return true };
            let Some(a) = find(asset) else { return true };
            (*asset, *source_in) = (a.id.clone(), 0);
            c.beats.clear();
            c.angles.clear();
            if a.kind == AssetKind::Image {
                (*speed, *reversed, *frozen) = (1.0, false, false);
                curve.clear();
            } else if !*frozen && before.source_offset(c.duration) > a.lasts() as f64 {
                *speed = 1.0;
                curve.clear();
                c.duration = c.duration.min(a.duration.div_euclid(frame) * frame).max(frame);
            }
            !sound || a.has_audio
        });
        for i in 1..t.clips.len() {
            let most = t.clips[i].duration.min(t.clips[i - 1].duration).max(frame * 2);
            if let Some(x) = &mut t.clips[i].transition {
                x.duration = x.duration.min(most);
            }
        }
    }
    edit::tidy(&mut p);
    p.validate()?;
    Ok(p)
}

struct Plan(Project);

impl Plan {
    fn new(i: u32, name: &str, (width, height): (u32, u32)) -> Plan {
        let mut p = Project::new(name, width, height, 30);
        p.id = format!("{:032x}", 0xc11b_0000 + i);
        Plan(p)
    }
    fn clip(content: Content, start: f64, length: f64, props: Value) -> Clip {
        let mut c = edit::clip(content, from_seconds(start), from_seconds(length));
        c.props = serde_json::from_value(props).expect("built-in template");
        c
    }
    fn on(&mut self, kind: TrackKind, c: Clip) {
        let free = |t: &Track| t.kind == kind && t.clips.last().is_none_or(|l| l.end() <= c.start);
        match self.0.tracks.iter_mut().find(|t| free(t)) {
            Some(t) => t.clips.push(c),
            None => {
                let mut t = Track::new(kind);
                t.clips.push(c);
                self.0.tracks.push(t);
            }
        }
    }
    fn media(&mut self, i: usize) -> Content {
        let id = slot(i);
        self.0.assets.entry(id.clone()).or_insert_with(|| Asset {
            id: id.clone(),
            path: String::new(),
            name: format!("Place {}", i + 1),
            kind: AssetKind::Image,
            duration: 0,
            width: 1600,
            height: 1600,
            has_audio: false, repeats: false, credit: String::new(),
        });
        Content::Media { asset: id, source_in: 0, speed: 1.0, curve: vec![], reversed: false, frozen: false }
    }
    /// Place `i` on the main track.
    fn shot(&mut self, i: usize, length: f64, mut props: Value, join: Option<(&str, f64)>) -> &mut Clip {
        props["fill"] = json!(true);
        let content = self.media(i);
        let mut c = Self::clip(content, 0.0, length, props);
        c.start = self.0.tracks[0].clips.last().map_or(0, Clip::end);
        c.transition = join.filter(|_| c.start > 0).map(|(k, d)| Transition { kind: k.into(), duration: from_seconds(d) });
        let clips = &mut self.0.tracks[0].clips;
        clips.push(c);
        clips.last_mut().unwrap()
    }
    fn over(&mut self, i: usize, start: f64, length: f64, props: Value) {
        let content = self.media(i);
        self.on(TrackKind::Overlay, Self::clip(content, start, length, props));
    }
    fn text(&mut self, start: f64, length: f64, style: Value, props: Value) {
        let style = serde_json::from_value(style).expect("built-in template");
        self.on(TrackKind::Text, Self::clip(Content::Text(style), start, length, props));
    }
}

fn grow(c: &mut Clip, from: f32, to: f32) {
    c.keys.insert("scale".into(), vec![Key::new(0, from), Key::new(c.duration, to)]);
}

/// The templates that come with ClipCraft.
pub fn built_in() -> Vec<Project> {
    const TALL: (u32, u32) = (1080, 1920);
    const WIDE: (u32, u32) = (1920, 1080);
    let lime = [0.84, 0.93, 0.31, 1.0];
    let ink = [0.07, 0.07, 0.09, 1.0];
    let mut all = vec![];

    let mut p = Plan::new(1, "Quick cuts", TALL);
    for i in 0..8 {
        let c = p.shot(i, 0.7, json!({ "filter": "punch", "filter_amount": 0.7 }), Some(("zoom", 0.2)));
        grow(c, 1.0, 1.15);
    }
    p.text(0.2, 2.0, json!({ "text": "Your title", "size": 0.14, "color": lime, "outline": 0.06, "outline_color": ink }), json!({ "anim_in": "pop", "anim_out": "fade" }));
    all.push(p.0);

    let mut p = Plan::new(2, "Slow story", WIDE);
    for i in 0..5 {
        let c = p.shot(i, 3.0, json!({ "filter": "faded", "filter_amount": 0.8 }), Some(("dissolve", 0.8)));
        if i % 2 == 0 { grow(c, 1.0, 1.12) } else { grow(c, 1.12, 1.0) }
    }
    p.text(0.6, 3.0, json!({ "text": "A quiet story", "size": 0.11, "bold": false, "shadow": 0.6 }), json!({ "anim_in": "fade", "anim_out": "fade", "anim_in_time": FLICKS }));
    p.text(12.0, 2.6, json!({ "text": "The end", "size": 0.09, "bold": false, "shadow": 0.6 }), json!({ "anim_in": "fade" }));
    all.push(p.0);

    let mut p = Plan::new(3, "Photo memories", (1080, 1080));
    for i in 0..6 {
        p.shot(i, 2.0, json!({ "blur": 0.6, "brightness": -0.25, "scale": 1.1 }), Some(("slide_left", 0.5)));
        let turn = [-4.0, 3.0, -2.0, 5.0, -3.0, 2.0][i];
        p.over(i, i as f64 * 2.0 + 0.1, 1.9, json!({ "scale": 0.72, "rotation": turn, "anim_in": "pop", "anim_loop": "breathe" }));
    }
    p.text(0.2, 2.6, json!({ "text": "Memories", "size": 0.12, "background": [1.0, 1.0, 1.0, 1.0], "color": ink }), json!({ "y": 0.38, "anim_in": "slide_up", "anim_out": "fade" }));
    all.push(p.0);

    let mut p = Plan::new(4, "Before and after", TALL);
    p.shot(0, 3.0, json!({ "saturation": -0.4 }), None);
    let c = p.shot(1, 4.0, json!({}), Some(("wipe", 0.8)));
    grow(c, 1.0, 1.08);
    let tag = |t: &str| json!({ "text": t, "size": 0.09, "background": lime, "color": ink });
    p.text(0.2, 2.3, tag("Before"), json!({ "y": 0.36, "anim_in": "slide_up" }));
    p.text(3.4, 3.4, tag("After"), json!({ "y": 0.36, "anim_in": "pop", "anim_loop": "breathe" }));
    all.push(p.0);

    let mut p = Plan::new(5, "Weekend vlog", WIDE);
    for i in 0..6 {
        p.shot(i, 2.2, json!({ "filter": "ember", "filter_amount": 0.6 }), Some(("push", 0.4)));
    }
    p.text(0.4, 3.4, json!({ "text": "The weekend\nWhere we went", "size": 0.07, "align": "left", "background": [0.07, 0.07, 0.09, 0.85] }), json!({ "x": -0.28, "y": 0.32, "anim_in": "slide_right", "anim_out": "fade" }));
    p.text(10.8, 2.2, json!({ "text": "See you next time", "size": 0.09, "shadow": 0.7 }), json!({ "anim_in": "pop" }));
    all.push(p.0);

    let mut p = Plan::new(6, "Night lights", TALL);
    for i in 0..6 {
        p.shot(i, 1.0, json!({ "effect": "rgb_split", "effect_amount": 0.45, "filter": "dusk", "filter_amount": 0.5, "contrast": 0.3 }), Some(("spin", 0.3)));
    }
    p.text(0.0, 6.0, json!({ "text": "TONIGHT", "size": 0.17, "color": [0.0, 0.0, 0.0, 1.0], "outline": 0.1, "outline_color": lime }), json!({ "anim_in": "zoom", "anim_loop": "wiggle" }));
    all.push(p.0);

    let mut p = Plan::new(7, "Old film", (1440, 1080));
    for i in 0..4 {
        p.shot(i, 2.5, json!({ "filter": "noir", "grain": 0.5, "vignette": 0.8, "effect": "scanlines", "effect_amount": 0.15 }), Some(("iris", 0.7)));
    }
    p.text(0.5, 2.6, json!({ "text": "Once upon a time", "size": 0.1, "italic": true, "bold": false, "shadow": 0.8 }), json!({ "anim_in": "fade", "anim_out": "fade" }));
    all.push(p.0);

    let mut p = Plan::new(8, "Countdown", TALL);
    for i in 0..3 {
        p.shot(i, 1.0, json!({ "brightness": -0.3, "saturation": -0.6 }), None);
        p.text(i as f64, 1.0, json!({ "text": format!("{}", 3 - i), "size": 0.42, "shadow": 0.6 }), json!({ "anim_in": "pop", "anim_out": "zoom" }));
    }
    let c = p.shot(3, 4.0, json!({ "filter": "punch" }), Some(("fade_white", 0.4)));
    grow(c, 1.15, 1.0);
    p.text(3.3, 3.4, json!({ "text": "Here it is!", "size": 0.13, "color": ink, "background": lime }), json!({ "y": 0.3, "anim_in": "slide_up", "anim_loop": "bounce" }));
    all.push(p.0);

    let mut p = Plan::new(9, "Instant photos", TALL);
    for i in 0..6 {
        p.shot(i, 1.8, json!({ "blur": 0.7, "brightness": -0.2, "scale": 1.15 }), Some(("dissolve", 0.4)));
        let turn = [-6.0, 4.0, -3.0, 6.0, -5.0, 3.0][i];
        p.over(i, i as f64 * 1.8 + 0.1, 1.7, json!({ "scale": 0.78, "rotation": turn, "effect": "frame", "effect_amount": 0.4, "anim_in": "drop", "anim_in_time": FLICKS * 7 / 10 }));
    }
    p.text(0.3, 3.0, json!({ "text": "Just us", "size": 0.13, "italic": true, "shadow": 0.5, "reveal": "rise", "reveal_by": 0.4 }), json!({ "y": 0.38, "anim_out": "fade" }));
    all.push(p.0);

    let mut p = Plan::new(10, "Golden hour", WIDE);
    for i in 0..5 {
        let c = p.shot(i, 2.6, json!({ "filter": "amber", "filter_amount": 0.6, "effect": "sun_rays", "effect_amount": 0.55 }), Some(("light", 0.9)));
        if i % 2 == 0 { grow(c, 1.0, 1.1) } else { grow(c, 1.1, 1.0) }
    }
    p.text(0.7, 3.4, json!({ "text": "golden hour", "size": 0.12, "bold": false, "spacing": 0.2, "color": [1.0, 0.95, 0.85, 1.0], "reveal": "appear", "reveal_by": 0.6 }), json!({ "anim_out": "fade" }));
    all.push(p.0);

    let mut p = Plan::new(11, "Paper diary", (1440, 1080));
    for i in 0..5 {
        p.shot(i, 2.4, json!({ "effect": "paper", "effect_amount": 0.75, "saturation": -0.2 }), Some(("page", 0.8)));
    }
    p.text(0.4, 4.0, json!({ "text": "Dear diary,", "size": 0.1, "bold": false, "italic": true, "color": ink, "reveal": "typewriter", "reveal_by": 0.5 }), json!({ "y": -0.34, "x": -0.18 }));
    p.text(9.0, 2.2, json!({ "text": "To be continued", "size": 0.08, "bold": false, "italic": true, "color": ink, "reveal": "typewriter", "reveal_by": 0.6 }), json!({ "y": 0.36 }));
    all.push(p.0);

    let mut p = Plan::new(12, "Top five", TALL);
    for i in 0..5 {
        let c = p.shot(i, 1.6, json!({ "filter": "punch", "filter_amount": 0.5 }), Some(("film_roll", 0.35)));
        grow(c, 1.0, 1.1);
        p.text(i as f64 * 1.6 + 0.2, 1.3, json!({ "text": format!("{}", 5 - i), "size": 0.3, "color": lime, "outline": 0.08, "outline_color": ink }), json!({ "x": -0.3, "y": -0.36, "anim_in": "pop", "anim_loop": "heartbeat" }));
    }
    all.push(p.0);

    let mut p = Plan::new(13, "Comic", (1080, 1080));
    for i in 0..5 {
        let c = p.shot(i, 1.4, json!({ "effect": "comic", "effect_amount": 0.9 }), Some(("star", 0.4)));
        grow(c, 1.12, 1.0);
    }
    p.text(0.2, 1.8, json!({ "text": "POW!", "size": 0.24, "color": [1.0, 0.85, 0.1, 1.0], "outline": 0.12, "outline_color": ink }), json!({ "rotation": -10.0, "anim_in": "pop", "anim_loop": "wiggle" }));
    p.text(4.4, 2.0, json!({ "text": "The end?", "size": 0.13, "color": ink, "background": [1.0, 1.0, 1.0, 1.0] }), json!({ "y": 0.34, "anim_in": "drop" }));
    all.push(p.0);

    let mut p = Plan::new(14, "Celebration", TALL);
    for i in 0..6 {
        p.shot(i, 1.5, json!({ "effect": "bokeh", "effect_amount": 0.6, "filter": "rose", "filter_amount": 0.4 }), Some(([ "heart", "light" ][i % 2], 0.5)));
    }
    p.text(0.2, 4.4, json!({ "text": "Happy day!", "size": 0.15, "color": [1.0, 0.85, 0.5, 1.0], "glow": 0.7, "glow_color": [1.0, 0.45, 0.35, 1.0], "reveal": "gather", "reveal_by": 0.35 }), json!({ "anim_out": "fade" }));
    let mut c = Plan::clip(Content::Shape { shape: "confetti".into(), color: lime }, 0.0, 8.0, json!({ "scale": 1.0, "y": -0.2 }));
    c.duration = c.duration.min(p.0.tracks[0].clips.last().unwrap().end());
    p.on(TrackKind::Overlay, c);
    all.push(p.0);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(kind: AssetKind, seconds: f64) -> Asset {
        Asset { id: new_id(), path: "/x".into(), name: "x".into(), kind, duration: from_seconds(seconds), width: 640, height: 480, has_audio: true, repeats: false, credit: String::new() }
    }

    #[test]
    fn built_in_templates_fill_with_anything() {
        let all = built_in();
        assert_eq!(all.len(), 14);
        for t in &all {
            t.validate().unwrap();
            let n = slots(t).len();
            assert!(n >= 2, "{}", t.name);
            for files in [vec![file(AssetKind::Image, 0.0)], vec![file(AssetKind::Video, 0.3), file(AssetKind::Video, 60.0)], (0..n + 2).map(|_| file(AssetKind::Video, 5.0)).collect()] {
                let p = fill(t, &files, "Mine").unwrap();
                assert_ne!(p.id, t.id);
                assert_eq!(p.assets.len(), files.len().min(n));
                assert_eq!(p.tracks[0].clips.len(), t.tracks[0].clips.len());
                assert!(p.assets.values().all(|a| a.path == "/x"));
            }
            assert!(fill(t, &[file(AssetKind::Audio, 5.0)], "x").is_err());
            assert!(fill(t, &[], "x").is_err());
        }
    }
}
