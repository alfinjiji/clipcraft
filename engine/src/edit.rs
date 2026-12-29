//! Editing commands and undo. No I/O: every command maps one valid project to another.

use crate::model::*;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    /// Adds media to the track of the requested kind; `at` is an insertion hint.
    /// With `sound`, only the sound of a video.
    AddMedia { asset: String, at: Time, #[serde(default)] overlay: bool, #[serde(default)] sound: bool },
    AddText { at: Time, #[serde(default)] style: TextStyle, #[serde(default)] duration: Option<Time>, #[serde(default)] props: Option<Value> },
    AddCaptions { items: Vec<Caption>, #[serde(default)] style: TextStyle },
    AddShape { at: Time, shape: String, color: [f32; 4], #[serde(default)] props: Option<Value> },
    /// Something to give the film beneath it looks and effects.
    AddLayer { at: Time, #[serde(default)] props: Option<Value> },
    /// Joins clips so that they are selected and moved together, or parts them.
    Group { clips: Vec<String> },
    Ungroup { clips: Vec<String> },
    /// Makes one clip of several. `Unwrap` takes it apart again.
    Wrap { clips: Vec<String> },
    Unwrap { clip: String },
    /// Shortens the clips of the main track so that each ends on one of these times: the
    /// one `every` further than where it starts, or the last it reaches.
    ToBeat { beats: Vec<Time>, every: usize },
    /// Fills the canvas and keeps a moving subject in view. Points are time from the
    /// clip's start and the subject's place in the picture, 0..1.
    Follow { clip: String, points: Vec<(Time, f32, f32)> },
    /// `track` is a track id; None creates a new one of the matching kind.
    Move { clip: String, #[serde(default)] track: Option<String>, start: Time },
    Trim { clip: String, #[serde(default)] start: Option<Time>, #[serde(default)] end: Option<Time> },
    Split { clip: String, at: Time },
    /// Shows another part of the file at the same moment of the film: the one that begins at `from`.
    Slip { clip: String, from: Time },
    /// Moves the cut between a clip and the one before it, by as much as both files allow. The rest stays.
    Roll { clip: String, by: Time },
    /// Writes other words in the texts of a track, however they are capitalised.
    Reword { track: String, find: String, with: String },
    Delete { clips: Vec<String> },
    Duplicate { clip: String },
    Props { clip: String, patch: Value },
    Style { clip: String, patch: Value },
    ShapeColor { clip: String, color: [f32; 4] },
    Speed { clip: String, speed: f64 },
    /// A speed ramp over the same source; no points makes the speed constant again.
    SpeedCurve { clip: String, points: Vec<[f64; 2]> },
    Beats { clip: String, beats: Vec<Time> },
    Reverse { clip: String },
    Freeze { clip: String, at: Time },
    DetachAudio { clip: String },
    Key { clip: String, prop: String, at: Time, value: f32 },
    RemoveKey { clip: String, prop: String, at: Time },
    ClearKeys { clip: String, prop: String },
    /// Replaces all keyframes of the named properties. Empty lists remove them.
    SetKeys { clip: String, keys: std::collections::BTreeMap<String, Vec<Key>> },
    /// How everything animated in the clip moves on from the last keyframe before `at`.
    Ease { clip: String, at: Time, ease: Ease },
    Transition { clip: String, kind: Option<String>, #[serde(default)] duration: Option<Time> },
    TrackFlags { track: String, muted: Option<bool>, hidden: Option<bool>, locked: Option<bool>, #[serde(default)] solo: Option<bool> },
    DeleteTrack { track: String },
    /// Puts a track in front of the next one, or behind the one before it. The main track stays lowest.
    MoveTrack { track: String, up: bool },
    /// Shows two to four clips at the same time, for as long as the shortest: `side` by side, in a
    /// `stack`, in a `grid`, or all but the first small in the `corners`.
    Arrange { clips: Vec<String>, layout: String },
    Canvas { width: u32, height: u32 },
    Fps { fps: u32 },
    Background { color: [f32; 3] },
    Backdrop { amount: f32 },
    Rename { name: String },
    Script { text: String },
    /// Lets `clip` show any of several cameras. Its own sound stays, by itself; `remove` are
    /// the clips the others were in.
    Cameras { clip: String, angles: Vec<Angle>, #[serde(default)] remove: Vec<String> },
    /// Keeps `asset`, recorded from `at` on, as another take of the sound `clip`, and plays it.
    AddTake { clip: String, asset: String, at: Time },
    /// Plays another take of a sound.
    Take { clip: String, take: usize },
    /// Shows another camera from `at` on, for as long as it was filming.
    Angle { clip: String, at: Time, angle: usize },
    /// The moment that stands for the whole film; None leaves it to the app.
    Cover { #[serde(default)] at: Option<Time> },
    /// Takes these stretches of the timeline out of a clip and closes the gaps.
    /// `said` are the words in there, which then go from the captions, too.
    CutOut { clip: String, spans: Vec<(Time, Time)>, #[serde(default)] said: Vec<Caption> },
    SplitMany { clip: String, times: Vec<Time> },
    /// Another file in the same place, with the same look.
    Replace { clip: String, asset: String },
    /// A copy of an earlier state of a clip.
    Paste { from: Box<Clip>, at: Time, #[serde(default)] main: bool },
    /// Moves clips together. Those on the main track go to their new place as one block.
    MoveMany { clips: Vec<String>, by: Time },
    /// Sets a marker, or removes the one that is there.
    Marker { at: Time },
    ClearMarkers,
    /// Everything about how `from` looks, but not where it is or how it sounds.
    PasteLook { clip: String, from: Box<Clip> },
}

#[derive(Debug, Deserialize)]
pub struct Caption {
    pub start: Time,
    pub end: Time,
    pub text: String,
}

const DEFAULT_STILL: Time = FLICKS * 3;
const HISTORY: usize = 200;

pub struct Editor {
    /// What is being edited: the film, or the clips inside a combined clip.
    pub project: Arc<Project>,
    undo: Vec<(Arc<Project>, String)>,
    redo: Vec<Arc<Project>>,
    outside: Option<Outside>,
}

/// The film around a combined clip while the clips inside it are edited.
struct Outside {
    project: Arc<Project>,
    undo: Vec<(Arc<Project>, String)>,
    redo: Vec<Arc<Project>>,
    clip: String,
    /// What was inside at first.
    began: Arc<Project>,
}

impl Editor {
    pub fn new(project: Project) -> Self {
        Editor { project: Arc::new(project), undo: vec![], redo: vec![], outside: None }
    }

    /// Applies an edit atomically. Edits sharing a non-empty `group` (one slider drag)
    /// collapse into a single undo step. Returns the id of the clip to select, if any.
    pub fn apply(&mut self, edit: Edit, group: &str) -> Result<Option<String>, String> {
        let merge = !group.is_empty() && self.undo.last().is_some_and(|(_, g)| g == group);
        if self.is_inside() && matches!(edit, Edit::Fps { .. } | Edit::Cover { .. }) {
            return Err("go back to the whole film first".into());
        }
        // Speeds round the length to whole frames. During a drag, start from where it
        // began so that rounding does not add up.
        let base = match (&edit, self.undo.last()) {
            (Edit::Speed { .. } | Edit::SpeedCurve { .. }, Some((p, _))) if merge => p,
            _ => &self.project,
        };
        let mut next = (**base).clone();
        let select = run(&mut next, edit)?;
        next.validate()?;
        if next == *self.project {
            return Ok(select);
        }
        if let Some(o) = &self.outside {
            o.with(&next)?; // It has to fit into the film, too.
        }
        if !merge {
            self.undo.push((self.project.clone(), group.into()));
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.project = Arc::new(next);
        Ok(select)
    }

    /// Registers media. Not undoable, so undo never invalidates the media bin.
    pub fn add_asset(&mut self, asset: Asset) {
        let put = |p: &mut Arc<Project>| {
            Arc::make_mut(p).assets.insert(asset.id.clone(), asset.clone());
        };
        put(&mut self.project);
        self.undo.iter_mut().for_each(|(p, _)| put(p));
        self.redo.iter_mut().for_each(put);
        if let Some(o) = &mut self.outside {
            put(&mut o.project);
            put(&mut o.began);
            o.undo.iter_mut().for_each(|(p, _)| put(p));
            o.redo.iter_mut().for_each(put);
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some((p, _)) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.project, p));
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(p) = self.redo.pop() else { return false };
        self.undo.push((std::mem::replace(&mut self.project, p), String::new()));
        true
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn is_inside(&self) -> bool {
        self.outside.is_some()
    }

    /// The film with everything edited so far, also inside a combined clip.
    pub fn whole(&self) -> Arc<Project> {
        match &self.outside {
            // Edits that do not fit were refused, so this works.
            Some(o) if self.project != o.began => o.with(&self.project).map_or(o.project.clone(), Arc::new),
            Some(o) => o.project.clone(),
            None => self.project.clone(),
        }
    }

    /// Goes inside a combined clip: until `leave`, its clips are the project.
    pub fn enter(&mut self, clip: &str) -> Result<(), String> {
        if self.is_inside() {
            return Err("go back to the whole film first".into());
        }
        let (ti, ci) = locate(&self.project, clip)?;
        let Content::Film { tracks, .. } = &self.project.tracks[ti].clips[ci].content else {
            return Err("this clip is not made of others".into());
        };
        let mut tracks = tracks.clone();
        let mut end = 0;
        let whole = tracks[0].kind == TrackKind::Main && tracks[0].clips.iter().all(|c| c.start == std::mem::replace(&mut end, c.end()));
        if !whole {
            // A main track has no gaps. One that has them becomes an ordinary one.
            tracks.iter_mut().filter(|t| t.kind == TrackKind::Main).for_each(|t| t.kind = TrackKind::Overlay);
            tracks.insert(0, Track::new(TrackKind::Main));
        }
        let inner = Project { tracks, markers: vec![], cover: None, ..(*self.project).clone() };
        inner.validate()?;
        let inner = Arc::new(inner);
        self.outside = Some(Outside {
            project: std::mem::replace(&mut self.project, inner.clone()),
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
            clip: clip.into(),
            began: inner,
        });
        Ok(())
    }

    /// Back to the film. All that was changed inside is one step there. Answers with the
    /// combined clip, unless nothing was left of it.
    pub fn leave(&mut self) -> Option<String> {
        let whole = self.whole();
        let o = self.outside.take()?;
        (self.undo, self.redo) = (o.undo, o.redo);
        if whole != o.project {
            self.undo.push((o.project, String::new()));
            self.redo.clear();
        }
        self.project = whole;
        self.project.find(&o.clip).map(|_| o.clip)
    }
}

impl Outside {
    /// The film with `inner` in place of what was in the combined clip.
    fn with(&self, inner: &Project) -> Result<Project, String> {
        let mut p = Project {
            tracks: self.project.tracks.clone(), markers: self.project.markers.clone(), cover: self.project.cover, ..inner.clone()
        };
        let (ti, ci) = p.find(&self.clip).ok_or("that clip no longer exists")?;
        let mut new = inner.tracks.clone();
        new.retain(|t| !t.clips.is_empty());
        let length = new.iter().flat_map(|t| &t.clips).map(Clip::end).max().unwrap_or(0);
        if length == 0 {
            p.tracks[ti].clips.remove(ci);
        } else {
            let room = if ti == 0 { Time::MAX } else { p.tracks[ti].clips.get(ci + 1).map_or(Time::MAX, |c| c.start) };
            let frame = p.frame();
            let c = &mut p.tracks[ti].clips[ci];
            let Content::Film { tracks, from } = &mut c.content else { return Err("that clip no longer exists".into()) };
            let old = tracks.iter().flat_map(|t| &t.clips).map(Clip::end).max().unwrap_or(0);
            // A clip that showed everything to the end still does.
            let wanted = if *from + c.duration >= old { MAX_TIME } else { c.duration };
            if *from + frame > length {
                *from = 0;
            }
            c.duration = wanted.min(length - *from).min(room - c.start);
            *tracks = new;
        }
        tidy(&mut p);
        p.validate()?;
        Ok(p)
    }
}

fn locate(p: &Project, id: &str) -> Result<(usize, usize), String> {
    let at = p.find(id).ok_or("that clip no longer exists")?;
    if p.tracks[at.0].locked {
        return Err("the track is locked".into());
    }
    Ok(at)
}

fn kind_for(p: &Project, c: &Content) -> TrackKind {
    match c {
        Content::Media { asset, .. } => match p.assets.get(asset).map(|a| a.kind) {
            Some(AssetKind::Audio) => TrackKind::Audio,
            _ => TrackKind::Overlay,
        },
        Content::Text(_) => TrackKind::Text,
        Content::Shape { .. } | Content::Layer | Content::Film { .. } => TrackKind::Overlay,
    }
}

fn accepts(track: TrackKind, kind: TrackKind, c: &Content) -> bool {
    track == kind || (track == TrackKind::Main && matches!(c, Content::Media { .. } | Content::Film { .. }) && kind == TrackKind::Overlay)
}

/// Clips inside a copy are others than those inside the original.
fn renew(c: &mut Clip) {
    c.id = new_id();
    if let Content::Film { tracks, .. } = &mut c.content {
        for t in tracks {
            t.id = new_id();
            t.clips.iter_mut().for_each(|c| c.id = new_id());
        }
    }
}

pub fn clip(content: Content, start: Time, duration: Time) -> Clip {
    Clip {
        angles: vec![],
        id: new_id(),
        start,
        duration,
        content,
        props: Props::default(),
        keys: Default::default(),
        transition: None,
        beats: vec![],
        group: None,
        kept: None,
    }
}

fn free(t: &Track, start: Time, end: Time) -> bool {
    t.clips.iter().all(|c| c.end() <= start || c.start >= end)
}

/// Main track: insert by position, then close gaps. Others: first free track of the kind.
fn place(p: &mut Project, mut c: Clip, track: Option<usize>) -> String {
    let id = c.id.clone();
    c.start = p.snap(c.start.max(0));
    if track == Some(0) {
        let i = p.tracks[0]
            .clips
            .iter()
            .position(|o| c.start < o.start + o.duration / 2)
            .unwrap_or(p.tracks[0].clips.len());
        p.tracks[0].clips.insert(i, c);
        pack(p);
        return id;
    }
    let kind = kind_for(p, &c.content);
    let fits = |t: &Track| !t.locked && t.kind == kind && free(t, c.start, c.end());
    let ti = match track.filter(|&i| fits(&p.tracks[i])) {
        Some(i) => i,
        None => match p.tracks.iter().position(fits) {
            // A full requested track means "put it above", not "somewhere below".
            Some(i) if track.is_none_or(|t| i > t) => i,
            _ => {
                let i = if kind == TrackKind::Audio {
                    p.tracks.len()
                } else {
                    // Text stays above overlays; audio rows come last.
                    p.tracks
                        .iter()
                        .rposition(|t| t.kind == kind || (kind == TrackKind::Text && t.kind != TrackKind::Audio) || t.kind == TrackKind::Main)
                        .map_or(1, |i| i + 1)
                };
                p.tracks.insert(i, Track::new(kind));
                i
            }
        },
    };
    p.tracks[ti].clips.push(c);
    p.tracks[ti].clips.sort_by_key(|c| c.start);
    id
}

fn pack(p: &mut Project) {
    let mut t = 0;
    for c in &mut p.tracks[0].clips {
        c.start = t;
        t = c.end();
    }
}

/// Drops empty extra tracks, repacks the main track, removes orphaned transitions.
pub fn tidy(p: &mut Project) {
    pack(p);
    let mut first = true;
    p.tracks.retain(|t| std::mem::take(&mut first) || !t.clips.is_empty());
    for t in &mut p.tracks {
        let mut end = -1;
        for c in &mut t.clips {
            if c.start != end {
                c.transition = None;
            }
            end = c.end();
        }
    }
}

fn source_length(p: &Project, c: &Clip) -> Option<Time> {
    match &c.content {
        Content::Media { asset, frozen: false, .. } => {
            p.assets.get(asset).filter(|a| a.kind != AssetKind::Image).map(Asset::lasts)
        }
        Content::Film { tracks, .. } => tracks.iter().flat_map(|t| &t.clips).map(Clip::end).max(),
        _ => None,
    }
}

fn floor_frame(p: &Project, t: Time) -> Time {
    t.div_euclid(p.frame()) * p.frame()
}

fn merge(target: &mut Value, patch: Value) {
    if let (Value::Object(t), Value::Object(p)) = (target, patch) {
        for (k, v) in p {
            if t.contains_key(&k) {
                t.insert(k, v);
            }
        }
    }
}
fn patched<T: serde::Serialize + serde::de::DeserializeOwned>(v: &T, patch: Value) -> Result<T, String> {
    let mut j = serde_json::to_value(v).map_err(|e| e.to_string())?;
    merge(&mut j, patch);
    serde_json::from_value(j).map_err(|e| e.to_string())
}

fn split_at(p: &mut Project, ti: usize, ci: usize, at: Time) -> Result<String, String> {
    let at = p.snap(at);
    let c = &mut p.tracks[ti].clips[ci];
    if at <= c.start || at >= c.end() {
        return Err("move the playhead inside the clip to split it".into());
    }
    let mut right = c.clone();
    renew(&mut right);
    right.start = at;
    right.duration = c.end() - at;
    right.transition = None;
    let cut = at - c.start;
    let total = c.duration;
    let (before, all) = (c.source_offset(cut), c.source_offset(total));
    if let (
        Content::Media { source_in: l, reversed, frozen: false, curve: lc, .. },
        Content::Media { source_in: r, curve: rc, .. },
    ) = (&mut c.content, &mut right.content)
    {
        if *reversed { *l += (all - before).round() as Time } else { *r += before.round() as Time }
        let x = cut as f64 / total as f64;
        *rc = curve_window(lc, x, 1.0);
        *lc = curve_window(lc, 0.0, x);
    }
    if let Content::Film { from, .. } = &mut right.content {
        *from += cut;
    }
    for (name, keys) in c.keys.clone() {
        let v = sample_keys(&keys, cut).unwrap_or(0.0);
        let ease = keys.iter().rev().find(|k| k.t <= cut).map_or(Ease::Smooth, |k| k.ease);
        let mut left: Vec<Key> = keys.iter().copied().filter(|k| k.t < cut).collect();
        left.push(Key { ease, ..Key::new(cut, v) });
        let mut rest = vec![Key { ease, ..Key::new(0, v) }];
        rest.extend(keys.iter().filter(|k| k.t > cut).map(|k| Key { t: k.t - cut, ..*k }));
        c.keys.insert(name.clone(), left);
        right.keys.insert(name, rest);
    }
    c.duration = cut;
    c.props.fade_out = 0;
    c.props.anim_out = "none".into();
    right.props.fade_in = 0;
    right.props.anim_in = "none".into();
    let id = right.id.clone();
    p.tracks[ti].clips.insert(ci + 1, right);
    Ok(id)
}

/// Takes away the end of a clip.
fn shorten(c: &mut Clip, to: Time) {
    let (old, before) = (c.duration, c.clone());
    if to >= old {
        return;
    }
    if let Content::Media { source_in, reversed, curve, frozen: false, .. } = &mut c.content {
        if *reversed {
            *source_in += (before.source_offset(old) - before.source_offset(to)).round() as Time;
        }
        *curve = curve_window(curve, 0.0, to as f64 / old as f64);
    }
    c.duration = to;
}

/// Holds still while the subject stays near, then moves smoothly to where it went, the
/// way a person would pan.
fn pan(path: &[(Time, f32)]) -> Vec<Key> {
    const NEAR: f32 = 0.07;
    const MOVE: Time = FLICKS * 4 / 5;
    // Where the subject is over the next moments, not in a single frame.
    let around = |i: usize| {
        let near: Vec<f32> = path[i..].iter().take_while(|q| q.0 <= path[i].0 + FLICKS).map(|q| q.1).collect();
        near.iter().sum::<f32>() / near.len() as f32
    };
    let mut keys = vec![Key::new(0, around(0))];
    let mut busy = 0;
    for (i, (t, v)) in path.iter().enumerate() {
        let last = keys[keys.len() - 1].v;
        if *t >= busy && (v - last).abs() > NEAR {
            // Start a little early, so the subject does not leave first.
            let from = (t - MOVE / 2).max(keys[keys.len() - 1].t + 1);
            keys.push(Key::new(from, last));
            busy = from + MOVE;
            keys.push(Key::new(busy, around(i)));
        }
    }
    keys.dedup_by(|b, a| a.t == b.t);
    keys.truncate(2_000);
    keys
}

/// Plays the same source in `ratio` times the time, moving keyframes along.
fn retime(c: &mut Clip, ratio: f64, frame: Time, next: Time, source: Option<Time>) {
    // How fast the source went by until now, and whether the clip used it to the end.
    let new = c.source_offset(c.duration) / c.duration as f64;
    let old = ratio * new;
    let to_end = match (source, &c.content) {
        (Some(len), Content::Media { source_in, .. }) => (len - source_in) as f64 - c.duration as f64 * old <= old * frame as f64 + 1.0,
        _ => false,
    };
    let now = c.duration as f64 * old;
    // Trusted only while it is within a frame of what the clip uses, as after rounding.
    let used = match c.kept {
        Some([d, a]) if d == c.duration && (a as f64 - now).abs() <= old * frame as f64 => a as f64,
        _ => now,
    };
    let mut d = ((used / new + 0.5) as Time).div_euclid(frame) * frame;
    if to_end && let (Some(len), Content::Media { source_in, .. }) = (source, &c.content) {
        // Whole frames rarely fit a speed exactly; without this each change could lose the last one.
        d = d.max(((len - source_in) as f64 / new / frame as f64 - 0.01).ceil() as Time * frame);
    }
    c.duration = d.min(next - c.start).max(frame);
    // Rounding up never reaches more than a frame past the end of the source.
    if let (Some(len), Content::Media { source_in, .. }) = (source, &c.content) {
        let average = c.source_offset(c.duration) / c.duration as f64;
        let most = ((len - source_in) as f64 / average / frame as f64).ceil() as Time * frame;
        c.duration = c.duration.min(most).max(frame);
    }
    c.kept = Some([c.duration, used.round() as Time]);
    for keys in c.keys.values_mut() {
        keys.iter_mut().for_each(|k| k.t = (k.t as f64 * ratio).round() as Time);
        keys.dedup_by_key(|k| k.t);
    }
}

/// Keeps captions with what is said after `spans` were cut from a clip that ended at `end`.
/// With `ripple`, as on the main track, everything later moved up too.
fn follow_cuts(p: &mut Project, spans: &[(Time, Time)], end: Time, ripple: bool) {
    let Some(start) = spans.first().map(|s| s.0) else { return };
    let shortest = p.frame() * 2;
    let moved = |t: Time| {
        if t <= start || (t > end && !ripple) {
            return t;
        }
        t - spans.iter().map(|&(from, to)| (t.min(to) - from).max(0)).sum::<Time>()
    };
    for track in p.tracks.iter_mut().filter(|t| t.captions && !t.locked) {
        track.clips.retain_mut(|c| {
            let (from, to) = (moved(c.start), moved(c.end()));
            if (from, to) == (c.start, c.end()) {
                return true;
            }
            (c.start, c.duration) = (from, to - from);
            c.keys.values_mut().for_each(|k| k.retain(|k| k.t <= to - from));
            c.keys.retain(|_, k| !k.is_empty());
            to - from >= shortest
        });
        // One that reached past the cut clip stays clear of the next.
        for i in 1..track.clips.len() {
            let next = track.clips[i].start;
            let before = &mut track.clips[i - 1];
            before.duration = before.duration.min(next - before.start);
        }
        track.clips.retain(|c| c.duration > 0);
    }
}

/// Takes words that are cut out from the captions that are shown while they are said.
fn unsay(p: &mut Project, spans: &[(Time, Time)], said: &[Caption]) {
    for w in said {
        let at = w.start.midpoint(w.end);
        if !spans.iter().any(|s| (s.0..s.1).contains(&at)) {
            continue;
        }
        for track in p.tracks.iter_mut().filter(|t| t.captions && !t.locked) {
            track.clips.retain_mut(|c| {
                if !(c.start..c.end()).contains(&at) {
                    return true;
                }
                let part = (at - c.start) as f64 / c.duration as f64;
                let Content::Text(s) = &mut c.content else { return true };
                let Some(left) = without_word(&s.text, &w.text, part) else { return true };
                s.text = left;
                !s.text.is_empty()
            });
        }
    }
}

/// `text` without `word`, if it is there: the one closest to `part` of the way through.
fn without_word(text: &str, word: &str, part: f64) -> Option<String> {
    let bare = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let word = bare(word);
    let all: Vec<&str> = text.split_whitespace().collect();
    let away = |i: usize| ((i as f64 + 0.5) / all.len() as f64 - part).abs();
    let i = (0..all.len())
        .filter(|i| !word.is_empty() && bare(all[*i]) == word)
        .min_by(|a, b| away(*a).total_cmp(&away(*b)))?;
    let from = all[i].as_ptr() as usize - text.as_ptr() as usize;
    let (before, after) = (&text[..from], &text[from + all[i].len()..]);
    // One gap goes with the word, but no line break.
    let before = if after.starts_with('\n') { before.trim_end_matches(' ') } else { before };
    let mut rest = after.trim_start_matches(' ').to_string();
    // A sentence still begins with a capital letter.
    let begins = i == 0 || all[i - 1].ends_with(['.', '!', '?']);
    if begins && all[i].starts_with(char::is_uppercase) && let Some(c) = rest.chars().next() {
        rest = c.to_uppercase().chain(rest.chars().skip(1)).collect();
    }
    Some(format!("{before}{rest}").trim().to_string())
}

/// Gives the sound of a clip a clip of its own, and answers with that.
fn detach(p: &mut Project, clip: &str) -> Result<String, String> {
    let (ti, ci) = locate(p, clip)?;
    let c = &mut p.tracks[ti].clips[ci];
    let Content::Media { asset, frozen: false, .. } = &c.content else {
        return Err("this clip has no audio".into());
    };
    if !p.assets.get(asset).is_some_and(|a| a.has_audio && a.kind == AssetKind::Video) {
        return Err("this clip has no audio".into());
    }
    let mut audio = c.clone();
    c.props.volume = 0.0;
    c.keys.remove("volume");
    audio.id = new_id();
    audio.transition = None;
    audio.angles.clear();
    Ok(lay_sound(p, audio))
}

/// Puts a clip that is only heard on the first sound track with room for it.
fn lay_sound(p: &mut Project, audio: Clip) -> String {
    let id = audio.id.clone();
    let ti = match p.tracks.iter().position(|t| t.kind == TrackKind::Audio && !t.locked && free(t, audio.start, audio.end())) {
        Some(i) => i,
        None => {
            p.tracks.push(Track::new(TrackKind::Audio));
            p.tracks.len() - 1
        }
    };
    p.tracks[ti].clips.push(audio);
    p.tracks[ti].clips.sort_by_key(|c| c.start);
    id
}

/// `text` with `with` wherever it says `find`, or None if it never does.
fn reworded(text: &str, find: &str, with: &str) -> Option<String> {
    let find: Vec<char> = find.chars().flat_map(char::to_lowercase).collect();
    if find.is_empty() {
        return None;
    }
    let (mut out, mut rest, mut any) = (String::new(), text, false);
    while let Some(first) = rest.chars().next() {
        // How far the words reach from here. Some letters become two in lower case.
        let mut left = &find[..];
        let end = rest.char_indices().find_map(|(i, c)| {
            for l in c.to_lowercase() {
                match left.split_first() {
                    Some((f, more)) if *f == l => left = more,
                    _ => return Some(None),
                }
            }
            left.is_empty().then_some(Some(i + c.len_utf8()))
        });
        if let Some(Some(n)) = end {
            out.push_str(with);
            (rest, any) = (&rest[n..], true);
        } else {
            out.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    any.then_some(out)
}

/// Shows `clips` at the same time; answers with the one that starts them.
fn arrange(p: &mut Project, clips: Vec<String>, layout: &str) -> Result<String, String> {
    let mut chosen = vec![];
    for id in clips.iter().collect::<std::collections::BTreeSet<_>>() {
        let (ti, ci) = locate(p, id)?;
        let c = &p.tracks[ti].clips[ci];
        let shape = match &c.content {
            Content::Media { asset, .. } if p.tracks[ti].kind != TrackKind::Audio => {
                p.assets.get(asset).filter(|a| a.kind != AssetKind::Audio).map(|a| a.width.max(1) as f32 / a.height.max(1) as f32)
            }
            Content::Film { .. } => Some(p.width as f32 / p.height as f32),
            _ => None,
        };
        chosen.push((c.start, ti, c.duration, id.clone(), shape.ok_or("choose videos and photos only")?));
    }
    if !(2..=4).contains(&chosen.len()) {
        return Err("choose two to four videos or photos".into());
    }
    chosen.sort_by_key(|c| (c.0, c.1));
    let n = chosen.len();
    // Centre and size, in parts of the canvas.
    let cells: Vec<Option<[f32; 4]>> = (0..n).map(|i| {
        let k = (i as f32 + 0.5) / n as f32;
        let quarter = |i: usize| [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]][i];
        Ok(match layout {
            "side" => Some([k, 0.5, 1.0 / n as f32, 1.0]),
            "stack" => Some([0.5, k, 1.0, 1.0 / n as f32]),
            "grid" if n == 2 => Some([k, 0.5, 0.5, 1.0]),
            "grid" if n == 3 && i == 0 => Some([0.25, 0.5, 0.5, 1.0]),
            "grid" => { let [x, y] = quarter(if n == 3 { i * 2 - 1 } else { i }); Some([x, y, 0.5, 0.5]) }
            "corners" if i == 0 => None,
            "corners" => { let [x, y] = [[0.82, 0.82], [0.18, 0.82], [0.82, 0.18]][i - 1]; Some([x, y, 0.3, 0.3]) }
            _ => return Err("unknown split screen"),
        })
    }).collect::<Result<_, _>>()?;
    let short = chosen.iter().map(|c| c.2).min().unwrap_or(0);
    for c in &chosen {
        let end = p.clip(&c.3).map_or(0, |c| c.start) + short;
        run(p, Edit::Trim { clip: c.3.clone(), start: None, end: Some(end) })?;
    }
    let mut rest = vec![];
    for c in &chosen[1..] {
        let (ti, ci) = locate(p, &c.3)?;
        rest.push(p.tracks[ti].clips.remove(ci));
    }
    pack(p);
    let (ti, ci) = locate(p, &chosen[0].3)?;
    let start = p.tracks[ti].clips[ci].start;
    let above = Some(ti).filter(|t| *t > 0);
    for mut c in rest {
        (c.start, c.transition) = (start, None);
        place(p, c, above);
    }
    let canvas = p.width as f32 / p.height as f32;
    for ((.., id, shape), cell) in chosen.iter().zip(cells) {
        let Some([x, y, w, h]) = cell else { continue };
        let (ti, ci) = locate(p, id)?;
        let c = &mut p.tracks[ti].clips[ci];
        for k in ["x", "y", "scale", "rotation", "tilt_x", "tilt_y"] {
            c.keys.remove(k);
        }
        // How much of the canvas the picture takes as it is, and how much larger it has to be.
        let (pw, ph) = ((shape / canvas).min(1.0), (canvas / shape).min(1.0));
        let scale = (w / pw).max(h / ph).clamp(0.01, 20.0);
        let cut = |cell: f32, whole: f32| ((1.0 - cell / (whole * scale)) / 2.0).clamp(0.0, 0.48);
        let (a, b) = (cut(w, pw), cut(h, ph));
        let q = &mut c.props;
        (q.x, q.y, q.scale, q.rotation, q.tilt_x, q.tilt_y, q.fill, q.crop) = (x - 0.5, y - 0.5, scale, 0.0, 0.0, 0.0, false, [a, b, a, b]);
        q.pin.clear();
    }
    Ok(chosen[0].3.clone())
}

/// Moves the cut before `clip`. Whatever one of the two gains the other loses.
fn roll(p: &mut Project, clip: String, by: Time) -> Result<(), String> {
    let (ti, ci) = locate(p, &clip)?;
    let cs = &p.tracks[ti].clips;
    if ci == 0 || cs[ci - 1].end() != cs[ci].start {
        return Err("this needs a clip directly before it".into());
    }
    let (before, transition) = (cs[ci - 1].id.clone(), cs[ci].transition.clone());
    let end = cs[ci].end();
    let mut by = p.snap(by.clamp(-MAX_TIME, MAX_TIME));
    let long = |p: &Project, id: &str| p.clip(id).map_or(0, |c| c.duration);
    // Each may allow less than what is asked for.
    for _ in 0..4 {
        if by == 0 {
            return Err("the cut cannot go further that way".into());
        }
        let mut q = p.clone();
        let sooner = |q: &mut Project| {
            let e = q.clip(&before).map_or(0, Clip::end) + by;
            run(q, Edit::Trim { clip: before.clone(), start: None, end: Some(e) })
        };
        let later = |q: &mut Project| {
            let s = q.clip(&clip).map_or(0, |c| c.start) + by;
            run(q, Edit::Trim { clip: clip.clone(), start: Some(s), end: None })
        };
        // The one that gets shorter first, so that there is room.
        if by < 0 {
            sooner(&mut q)?;
            later(&mut q)?;
        } else {
            later(&mut q)?;
            sooner(&mut q)?;
        }
        let gained = long(&q, &before) - long(p, &before);
        let lost = long(p, &clip) - long(&q, &clip);
        if gained == lost && q.clip(&clip).is_some_and(|c| c.end() == end) {
            let frame = q.frame();
            let longest = long(&q, &clip).min(long(&q, &before));
            let (ti, ci) = q.find(&clip).ok_or("that clip no longer exists")?;
            q.tracks[ti].clips[ci].transition =
                transition.filter(|_| longest >= frame * 2).map(|t| Transition { duration: t.duration.min(longest), ..t });
            *p = q;
            return Ok(());
        }
        by = if by < 0 { gained.max(lost).min(0) } else { gained.min(lost).max(0) };
    }
    Err("the cut cannot go further that way".into())
}

/// What `PasteLook` carries over.
const LOOK: &[&str] = &[
    "opacity", "blend", "round", "outline", "outline_color", "shade", "motion_blur", "brightness", "contrast", "saturation", "temperature", "tint", "highlights", "shadows", "vignette", "grain",
    "sharpen", "smooth", "face", "body", "makeup", "makeup_colors", "mixer", "curves", "wheels", "filter", "filter_amount", "lut", "lut_amount", "effect", "effect_amount", "blur", "mask", "mask_size",
    "mask_feather", "mask_invert", "mask_x", "mask_y", "mask_rotation", "mask_points", "chroma", "chroma_color", "chroma_range", "chroma_soft", "chroma_spill", "anim_in",
    "anim_in_time", "anim_out", "anim_out_time", "anim_loop",
];

/// Plays another take at the same moment of the film. An end that was not trimmed goes to the end
/// of the new take; others stay where they are, if it is long enough.
fn switch_take(p: &mut Project, ti: usize, ci: usize, take: usize) -> Result<String, String> {
    let frame = p.frame();
    let c = &p.tracks[ti].clips[ci];
    let Content::Media { asset, .. } = &c.content else { return Err("only sounds have takes".into()) };
    let next = c.angles.get(take).ok_or("this clip has no such take")?.clone();
    let was = c.angles.iter().find(|a| a.asset == *asset).ok_or("this clip has one take")?.shift;
    if next.asset == *asset {
        return Ok(c.id.clone());
    }
    let long = |id: &str| p.assets.get(id).map(Asset::lasts).ok_or("unknown media");
    let (old, new) = (long(asset)?, long(&next.asset)?);
    // Where the old one begins and ends in its file, and what that is in the new file.
    let (from, to) = (c.source_time(c.start), c.source_time(c.end()));
    let by = next.shift - was;
    let from2 = if from < frame { 0 } else { (from + by).clamp(0, (new - frame).max(0)) };
    let to2 = if to > old - 2 * frame { new } else { (to + by).clamp(from2, new) };
    let mut c = p.tracks[ti].clips.remove(ci);
    c.start = p.snap((c.start + from2 - by - from).max(0));
    c.duration = ((to2 - from2).div_euclid(frame) * frame).max(frame);
    if let Content::Media { asset, source_in, speed, curve, reversed, .. } = &mut c.content {
        (*asset, *source_in, *speed, *reversed) = (next.asset, from2, 1.0, false);
        curve.clear();
    }
    c.beats.clear();
    c.transition = None;
    let duration = c.duration;
    c.keys.values_mut().for_each(|k| k.retain(|k| k.t <= duration));
    c.keys.retain(|_, k| !k.is_empty());
    Ok(place(p, c, Some(ti)))
}

fn run(p: &mut Project, edit: Edit) -> Result<Option<String>, String> {
    let mut select = None;
    match edit {
        Edit::AddMedia { asset, at, overlay, sound } => {
            let a = p.assets.get(&asset).ok_or("import the file first")?.clone();
            let d = match a.kind {
                AssetKind::Image => DEFAULT_STILL,
                _ if a.repeats => a.duration.max(DEFAULT_STILL),
                _ => a.duration,
            };
            let d = floor_frame(p, d).max(p.frame());
            let content = Content::Media { asset, source_in: 0, speed: 1.0, curve: vec![], reversed: false, frozen: false };
            if sound && a.kind != AssetKind::Audio {
                if !a.has_audio {
                    return Err(format!("\"{}\" has no sound", a.name));
                }
                let mut c = clip(content, at, d);
                c.start = p.snap(c.start.max(0));
                select = Some(lay_sound(p, c));
            } else {
                let main = !overlay && a.kind != AssetKind::Audio;
                if main && p.tracks[0].locked {
                    return Err("the track is locked".into());
                }
                select = Some(place(p, clip(content, at, d), main.then_some(0)));
            }
        }
        Edit::AddText { at, style, duration, props } => {
            let d = p.snap(duration.unwrap_or(DEFAULT_STILL)).max(p.frame());
            let mut c = clip(Content::Text(style), at, d);
            if let Some(patch) = props {
                c.props = patched(&c.props, patch)?;
            }
            select = Some(place(p, c, None));
        }
        Edit::AddCaptions { items, style } => {
            if items.is_empty() || items.len() > 2_000 {
                return Err("the caption file has no usable captions".into());
            }
            let mut track = Track { captions: true, ..Track::new(TrackKind::Text) };
            for i in items {
                let start = p.snap(i.start.clamp(0, MAX_TIME)).max(track.clips.last().map_or(0, Clip::end));
                let end = p.snap(i.end.clamp(0, MAX_TIME)).max(start + p.frame());
                let mut c = clip(Content::Text(TextStyle { text: i.text, ..style.clone() }), start, end - start);
                c.props.y = 0.36;
                track.clips.push(c);
            }
            let at = p.tracks.iter().position(|t| t.kind == TrackKind::Audio).unwrap_or(p.tracks.len());
            p.tracks.insert(at, track);
        }
        Edit::AddShape { at, shape, color, props } => {
            let mut c = clip(Content::Shape { shape, color }, at, DEFAULT_STILL);
            c.duration = p.snap(c.duration);
            c.props.scale = 0.4;
            if let Some(patch) = props {
                c.props = patched(&c.props, patch)?;
            }
            select = Some(place(p, c, None));
        }
        Edit::AddLayer { at, props } => {
            let mut c = clip(Content::Layer, at, p.snap(DEFAULT_STILL));
            if let Some(patch) = props {
                c.props = patched(&c.props, patch)?;
            }
            select = Some(place(p, c, None));
        }
        Edit::Group { clips } => {
            if clips.len() < 2 {
                return Err("select at least two clips to join them".into());
            }
            let id = new_id();
            for c in &clips {
                let (ti, ci) = locate(p, c)?;
                p.tracks[ti].clips[ci].group = Some(id.clone());
            }
        }
        Edit::Ungroup { clips } => {
            for c in &clips {
                let (ti, ci) = locate(p, c)?;
                p.tracks[ti].clips[ci].group = None;
            }
        }
        Edit::Wrap { clips } => {
            let chosen: std::collections::HashSet<String> = clips.into_iter().collect();
            for id in &chosen {
                locate(p, id)?;
            }
            let mine = |c: &&Clip| chosen.contains(&c.id);
            let all: Vec<&Clip> = p.tracks.iter().flat_map(|t| &t.clips).filter(mine).collect();
            if all.len() < 2 || all.iter().all(|c| kind_for(p, &c.content) == TrackKind::Audio) {
                return Err("select at least two clips, and not only sound".into());
            }
            if all.iter().any(|c| matches!(c.content, Content::Film { .. })) {
                return Err("combined clips cannot hold others; take those apart first".into());
            }
            let start = all.iter().map(|c| c.start).min().unwrap_or(0);
            let end = all.iter().map(|c| c.end()).max().unwrap_or(0);
            let first = p.tracks[0].clips.iter().position(|c| chosen.contains(&c.id));
            let mut tracks = vec![];
            for t in &mut p.tracks {
                let (mut taken, left): (Vec<Clip>, Vec<Clip>) = std::mem::take(&mut t.clips).into_iter().partition(|c| chosen.contains(&c.id));
                t.clips = left;
                let mut before = -1;
                for c in &mut taken {
                    c.start -= start;
                    c.group = None;
                    if c.start != before {
                        c.transition = None;
                    }
                    before = c.end();
                }
                if !taken.is_empty() {
                    tracks.push(Track { id: new_id(), clips: taken, locked: false, ..t.clone() });
                }
            }
            let film = clip(Content::Film { tracks, from: 0 }, start, end - start);
            select = Some(film.id.clone());
            match first {
                Some(i) => p.tracks[0].clips.insert(i, film),
                None => drop(place(p, film, None)),
            }
        }
        Edit::Unwrap { clip } => {
            let (ti, ci) = locate(p, &clip)?;
            if !matches!(p.tracks[ti].clips[ci].content, Content::Film { .. }) {
                return Err("this clip is not made of others".into());
            }
            let film = p.tracks[ti].clips.remove(ci);
            let Content::Film { tracks, from } = film.content else { unreachable!() };
            let mut at = ci;
            for t in tracks {
                let main = ti == 0 && t.kind == TrackKind::Main;
                let mut row = Track { clips: vec![], kind: if t.kind == TrackKind::Main { TrackKind::Overlay } else { t.kind }, ..t };
                for mut c in t.clips {
                    // Only what was still to be seen of it, cut like any other clip.
                    let (a, b) = (from.max(c.start), (from + film.duration).min(c.end()));
                    if a >= b {
                        continue;
                    }
                    let mut alone = Project { tracks: vec![Track { clips: vec![], ..Track::new(TrackKind::Main) }, row.clone()], ..p.clone() };
                    alone.tracks[1].clips = vec![c.clone()];
                    if b < c.end() {
                        split_at(&mut alone, 1, 0, b)?;
                    }
                    if a > c.start {
                        split_at(&mut alone, 1, 0, a)?;
                        alone.tracks[1].clips.remove(0);
                    }
                    c = alone.tracks[1].clips.swap_remove(0);
                    c.start += film.start - from;
                    if main {
                        p.tracks[0].clips.insert(at, c);
                        at += 1;
                    } else {
                        row.clips.push(c);
                    }
                }
                if row.clips.is_empty() {
                    continue;
                }
                // Back where there is room, or on a track of its own.
                let fits = |o: &Track| !o.locked && o.kind == row.kind && o.hidden == row.hidden && o.muted == row.muted && o.solo == row.solo && row.clips.iter().all(|c| free(o, c.start, c.end()));
                match p.tracks.iter().skip(ti.max(1)).position(fits) {
                    Some(i) => {
                        let o = &mut p.tracks[i + ti.max(1)];
                        o.clips.append(&mut row.clips);
                        o.clips.sort_by_key(|c| c.start);
                    }
                    None => {
                        let i = p.tracks.iter().rposition(|o| o.kind != TrackKind::Audio && (row.kind != TrackKind::Overlay || o.kind != TrackKind::Text));
                        let i = if row.kind == TrackKind::Audio { p.tracks.len() } else { i.map_or(1, |i| i + 1) };
                        p.tracks.insert(i, row);
                    }
                }
            }
        }
        Edit::ToBeat { mut beats, every } => {
            if p.tracks[0].locked {
                return Err("the track is locked".into());
            }
            beats.iter_mut().for_each(|t| *t = p.snap(*t));
            beats.sort_unstable();
            beats.dedup();
            if beats.is_empty() || beats.len() > 100_000 || !(1..=64).contains(&every) {
                return Err("mark the beats of a sound first".into());
            }
            let mut at = 0;
            for c in &mut p.tracks[0].clips {
                // The first beat after the clip begins, not counting one it begins on.
                let i = beats.partition_point(|b| *b <= at);
                let reached = beats[i..].iter().take(every).take_while(|b| **b <= at + c.duration).last();
                if let Some(b) = reached {
                    shorten(c, b - at);
                }
                at += c.duration;
            }
        }
        Edit::Move { clip, track, start } => {
            let (ti, ci) = locate(p, &clip)?;
            let target = match &track {
                Some(id) => {
                    let i = p.tracks.iter().position(|t| &t.id == id).ok_or("unknown track")?;
                    let c = &p.tracks[ti].clips[ci];
                    if p.tracks[i].locked {
                        return Err("the track is locked".into());
                    }
                    if !accepts(p.tracks[i].kind, kind_for(p, &c.content), &c.content) {
                        return Err("that clip does not belong on this track".into());
                    }
                    Some(i)
                }
                None => None,
            };
            let mut c = p.tracks[ti].clips.remove(ci);
            c.start = start;
            c.transition = None;
            select = Some(place(p, c, target));
        }
        Edit::Trim { clip, start, end } => {
            let (ti, ci) = locate(p, &clip)?;
            let frame = p.frame();
            let limit = source_length(p, &p.tracks[ti].clips[ci]);
            let (lo, hi) = if ti == 0 {
                (Time::MIN / 4, MAX_TIME)
            } else {
                let cs = &p.tracks[ti].clips;
                (if ci > 0 { cs[ci - 1].end() } else { 0 }, cs.get(ci + 1).map_or(MAX_TIME, |c| c.start))
            };
            let (s0, e0) = (p.tracks[ti].clips[ci].start, p.tracks[ti].clips[ci].end());
            let s = start.map_or(s0, |s| p.snap(s)).clamp(lo, e0 - frame);
            let e = end.map_or(e0, |e| p.snap(e)).min(hi).max(s + frame);
            let c = &mut p.tracks[ti].clips[ci];
            let (mut ds, mut de) = (s - s0, e - e0);
            let old = c.clone();
            if let (Some(len), Content::Media { source_in, reversed, curve, .. }) = (limit, &mut c.content) {
                // Handles available in the source on each side of the clip, as whole frames.
                let used = old.source_offset(old.duration);
                let whole = |src: Time, rate: f64| ((src.max(0) as f64 / rate) as Time).div_euclid(frame) * frame;
                let (mut left, mut right) = (*source_in, len - *source_in - used.round() as Time);
                if *reversed {
                    std::mem::swap(&mut left, &mut right);
                }
                ds = ds.max(-whole(left, old.rate_at(0)));
                de = de.min(whole(right, old.rate_at(old.duration))).max(ds + frame - old.duration);
                let shift = if *reversed { used - old.source_offset(old.duration + de) } else { old.source_offset(ds) };
                *source_in = (*source_in + shift.round() as Time).max(0);
                let d = old.duration as f64;
                *curve = curve_window(curve, ds as f64 / d, (old.duration + de) as f64 / d);
            }
            if let (Some(len), Content::Film { from, .. }) = (limit, &mut c.content) {
                ds = ds.max(-*from);
                de = de.min(len - *from - old.duration).max(ds + frame - old.duration);
                *from += ds;
            }
            c.start = s0 + ds;
            c.duration = e0 + de - c.start;
            if ds != 0 {
                for keys in c.keys.values_mut() {
                    keys.iter_mut().for_each(|k| k.t -= ds);
                }
            }
            select = Some(clip);
        }
        Edit::Slip { clip, from } => {
            let (ti, ci) = locate(p, &clip)?;
            let len = source_length(p, &p.tracks[ti].clips[ci]).ok_or("this clip shows the same all the time")?;
            let from = floor_frame(p, from.clamp(0, MAX_TIME));
            let c = &mut p.tracks[ti].clips[ci];
            let used = c.source_offset(c.duration).ceil() as Time;
            let length = c.duration;
            match &mut c.content {
                Content::Media { source_in, .. } => *source_in = from.min(len - used).max(0),
                Content::Film { from: inner, .. } => *inner = from.min(len - length).max(0),
                _ => {}
            }
            select = Some(clip);
        }
        Edit::Roll { clip, by } => {
            select = Some(clip.clone());
            roll(p, clip, by)?;
        }
        Edit::Reword { track, find, with } => {
            let t = p.tracks.iter_mut().find(|t| t.id == track).ok_or("that track no longer exists")?;
            if t.locked {
                return Err("the track is locked".into());
            }
            let mut any = false;
            for c in &mut t.clips {
                if let Content::Text(s) = &mut c.content
                    && let Some(new) = reworded(&s.text, &find, &with)
                {
                    (s.text, any) = (new, true);
                }
            }
            if !any {
                return Err("these words are in none of the captions".into());
            }
        }
        Edit::Split { clip, at } => {
            let (ti, ci) = locate(p, &clip)?;
            select = Some(split_at(p, ti, ci, at)?);
        }
        Edit::Delete { clips } => {
            for id in &clips {
                let (ti, ci) = locate(p, id)?;
                p.tracks[ti].clips.remove(ci);
            }
        }
        Edit::Duplicate { clip } => {
            let (ti, ci) = locate(p, &clip)?;
            let mut c = p.tracks[ti].clips[ci].clone();
            renew(&mut c);
            c.group = None;
            c.start = c.end();
            c.transition = None;
            if ti == 0 {
                select = Some(c.id.clone());
                p.tracks[0].clips.insert(ci + 1, c);
            } else {
                select = Some(place(p, c, Some(ti)));
            }
        }
        Edit::Props { clip, patch } => {
            let (ti, ci) = locate(p, &clip)?;
            let c = &mut p.tracks[ti].clips[ci];
            c.props = patched(&c.props, patch)?;
        }
        Edit::Style { clip, patch } => {
            let (ti, ci) = locate(p, &clip)?;
            let Content::Text(s) = &mut p.tracks[ti].clips[ci].content else {
                return Err("only text has a text style".into());
            };
            *s = patched(s, patch)?;
        }
        Edit::ShapeColor { clip, color: value } => {
            let (ti, ci) = locate(p, &clip)?;
            let Content::Shape { color, .. } = &mut p.tracks[ti].clips[ci].content else {
                return Err("only stickers have a sticker colour".into());
            };
            *color = value;
        }
        Edit::Speed { clip, speed } => {
            if !(0.1..=10.0).contains(&speed) {
                return Err("speed must be between 0.1x and 10x".into());
            }
            let (ti, ci) = locate(p, &clip)?;
            let frame = p.frame();
            let next = if ti == 0 { MAX_TIME } else { p.tracks[ti].clips.get(ci + 1).map_or(MAX_TIME, |c| c.start) };
            let limit = source_length(p, &p.tracks[ti].clips[ci]);
            let c = &mut p.tracks[ti].clips[ci];
            let before = c.source_offset(c.duration) / c.duration as f64;
            let Content::Media { speed: old, curve, frozen: false, .. } = &mut c.content else {
                return Err("only video and audio have a speed".into());
            };
            *old = speed;
            curve.clear();
            retime(c, before / speed, frame, next, limit);
        }
        Edit::SpeedCurve { clip, points } => {
            let (ti, ci) = locate(p, &clip)?;
            let frame = p.frame();
            let next = if ti == 0 { MAX_TIME } else { p.tracks[ti].clips.get(ci + 1).map_or(MAX_TIME, |c| c.start) };
            let mut c = p.tracks[ti].clips[ci].clone();
            let limit = source_length(p, &c);
            let before = c.source_offset(c.duration) / c.duration as f64;
            let Content::Media { speed, curve, frozen: false, .. } = &mut c.content else {
                return Err("only video and audio have a speed".into());
            };
            *speed = 1.0;
            *curve = points;
            p.validate_clip(&c)?;
            let Content::Media { curve, .. } = &c.content else { unreachable!() };
            let ratio = before / curve_area(curve, 1.0);
            retime(&mut c, ratio, frame, next, limit);
            p.tracks[ti].clips[ci] = c;
        }
        Edit::Follow { clip, points } => {
            let (ti, ci) = locate(p, &clip)?;
            let (w, h) = (p.width as f32, p.height as f32);
            let c = &mut p.tracks[ti].clips[ci];
            let a = match &c.content {
                Content::Media { asset, .. } => p.assets.get(asset).filter(|a| a.kind != AssetKind::Audio),
                _ => None,
            };
            let a = a.ok_or("only videos and photos can be reframed")?;
            if points.is_empty() || points.len() > 500_000 || points.iter().any(|q| !(0.0..=1.0).contains(&q.1) || !(0.0..=1.0).contains(&q.2)) {
                return Err("no person was found in this clip".into());
            }
            let (aw, ah) = (a.width.max(1) as f32, a.height.max(1) as f32);
            let fit = (w / aw).max(h / ah);
            // The picture's size in canvases, and the offset that centres the subject.
            let size = [aw * fit / w, ah * fit / h];
            let flip = [c.props.flip_h, c.props.flip_v];
            let want = |i: usize, at: f32| {
                let off = (0.5 - at) * size[i] * if flip[i] { -1.0 } else { 1.0 };
                off.clamp(-(size[i] - 1.0) / 2.0, (size[i] - 1.0) / 2.0)
            };
            c.props.fill = true;
            c.props.scale = 1.0;
            c.props.crop = [0.0; 4];
            for k in ["scale", "x", "y"] {
                c.keys.remove(k);
            }
            for (i, name) in ["x", "y"].into_iter().enumerate() {
                let path: Vec<(Time, f32)> = points.iter().map(|q| (q.0.clamp(0, c.duration), want(i, [q.1, q.2][i]))).collect();
                let keys = pan(&path);
                c.props.set(name, keys[0].v);
                if keys.len() > 1 {
                    c.keys.insert(name.into(), keys);
                }
            }
        }
        Edit::Beats { clip, mut beats } => {
            let (ti, ci) = locate(p, &clip)?;
            beats.sort_unstable();
            beats.dedup();
            p.tracks[ti].clips[ci].beats = beats;
        }
        Edit::Reverse { clip } => {
            let (ti, ci) = locate(p, &clip)?;
            let Content::Media { reversed, .. } = &mut p.tracks[ti].clips[ci].content else {
                return Err("only video and audio can be reversed".into());
            };
            *reversed = !*reversed;
        }
        Edit::Freeze { clip, at } => {
            let (ti, ci) = locate(p, &clip)?;
            if ti != 0 {
                return Err("freeze frame works on the main track".into());
            }
            let c = &p.tracks[0].clips[ci];
            let at = p.snap(at).clamp(c.start, c.end() - p.frame());
            let source = c.source_time(at);
            let mut still = c.clone();
            let Content::Media { source_in, frozen, curve, .. } = &mut still.content else {
                return Err("only video can be frozen".into());
            };
            *source_in = source;
            *frozen = true;
            curve.clear();
            still.beats.clear();
            still.id = new_id();
            still.duration = p.snap(DEFAULT_STILL);
            still.transition = None;
            still.keys.clear();
            still.props.anim_in = "none".into();
            still.props.anim_out = "none".into();
            select = Some(still.id.clone());
            let i = if at > c.start {
                split_at(p, 0, ci, at)?;
                ci + 1
            } else {
                ci
            };
            p.tracks[0].clips.insert(i, still);
        }
        Edit::DetachAudio { clip } => {
            select = Some(detach(p, &clip)?);
        }
        Edit::Key { clip, prop, at, value } => {
            let (ti, ci) = locate(p, &clip)?;
            let at = p.snap(at);
            let c = &mut p.tracks[ti].clips[ci];
            if at < c.start || at > c.end() {
                return Err("move the playhead inside the clip to add a keyframe".into());
            }
            let t = at - c.start;
            let keys = c.keys.entry(prop).or_default();
            let ease = keys.iter().find(|k| k.t == t).map_or(Ease::Smooth, |k| k.ease);
            keys.retain(|k| k.t != t);
            keys.push(Key { ease, ..Key::new(t, value) });
            keys.sort_by_key(|k| k.t);
        }
        Edit::RemoveKey { clip, prop, at } => {
            let (ti, ci) = locate(p, &clip)?;
            let t = p.snap(at) - p.tracks[ti].clips[ci].start;
            let c = &mut p.tracks[ti].clips[ci];
            if let Some(keys) = c.keys.get_mut(&prop) {
                let last = keys.first().map(|k| k.v);
                keys.retain(|k| k.t != t);
                if keys.is_empty() {
                    c.keys.remove(&prop);
                    c.props.set(&prop, last.unwrap_or_default());
                }
            }
        }
        Edit::ClearKeys { clip, prop } => {
            let (ti, ci) = locate(p, &clip)?;
            p.tracks[ti].clips[ci].keys.remove(&prop);
        }
        Edit::SetKeys { clip, keys } => {
            let (ti, ci) = locate(p, &clip)?;
            let c = &mut p.tracks[ti].clips[ci];
            for (name, list) in keys {
                if list.is_empty() { c.keys.remove(&name) } else { c.keys.insert(name, list) };
            }
        }
        Edit::Ease { clip, at, ease } => {
            let (ti, ci) = locate(p, &clip)?;
            let c = &mut p.tracks[ti].clips[ci];
            let t = at.saturating_sub(c.start);
            for keys in c.keys.values_mut() {
                if let Some(k) = keys.iter_mut().rev().find(|k| k.t <= t) {
                    k.ease = ease;
                }
            }
        }
        Edit::Transition { clip, kind, duration } => {
            let (ti, ci) = locate(p, &clip)?;
            let cs = &p.tracks[ti].clips;
            if ci == 0 || cs[ci - 1].end() != cs[ci].start || p.tracks[ti].kind == TrackKind::Audio {
                return Err("a transition needs another clip directly before this one".into());
            }
            let longest = cs[ci].duration.min(cs[ci - 1].duration);
            let old = cs[ci].transition.as_ref().map(|t| t.duration);
            let d = p.snap(duration.or(old).unwrap_or(FLICKS / 2)).clamp(p.frame() * 2, longest.max(p.frame() * 2));
            p.tracks[ti].clips[ci].transition = kind.map(|kind| Transition { kind, duration: d });
        }
        Edit::TrackFlags { track, muted, hidden, locked, solo } => {
            let t = p.tracks.iter_mut().find(|t| t.id == track).ok_or("unknown track")?;
            t.muted = muted.unwrap_or(t.muted);
            t.solo = solo.unwrap_or(t.solo);
            t.hidden = hidden.unwrap_or(t.hidden);
            t.locked = locked.unwrap_or(t.locked);
        }
        Edit::DeleteTrack { track } => {
            let i = p.tracks.iter().position(|t| t.id == track).ok_or("unknown track")?;
            if p.tracks[i].locked {
                return Err("the track is locked".into());
            }
            if i == 0 { p.tracks[0].clips.clear() } else { drop(p.tracks.remove(i)) }
        }
        Edit::MoveTrack { track, up } => {
            let i = p.tracks.iter().position(|t| t.id == track).ok_or("unknown track")?;
            let j = if up { i + 1 } else { i.saturating_sub(1) };
            let seen = |i: usize| i > 0 && p.tracks.get(i).is_some_and(|t| t.kind != TrackKind::Audio);
            if !seen(i) || !seen(j) {
                return Err(if up { "this track is already in front" } else { "this track is already at the back" }.into());
            }
            p.tracks.swap(i, j);
        }
        Edit::Arrange { clips, layout } => {
            select = Some(arrange(p, clips, &layout)?);
        }
        Edit::Canvas { width, height } => (p.width, p.height) = (width, height),
        Edit::Fps { fps } => {
            if p.tracks.iter().any(|t| !t.clips.is_empty()) {
                return Err("set the frame rate before adding clips".into());
            }
            (p.fps_num, p.fps_den) = (fps, 1);
        }
        Edit::Background { color } => p.background = color,
        Edit::Backdrop { amount } => p.backdrop = amount,
        Edit::Cover { at } => p.cover = at.map(|t| p.snap(t).clamp(0, (p.duration() - p.frame()).max(0))),
        Edit::Script { text } => p.script = text,
        Edit::Cameras { clip, angles, remove } => {
            let own = matches!(p.clip(&clip).map(|c| &c.content), Some(Content::Media { asset, .. }) if angles.iter().any(|a| a.asset == *asset));
            if !own || angles.len() < 2 || remove.contains(&clip) {
                return Err("choose at least two videos of the same moment".into());
            }
            for id in &remove {
                let (ti, ci) = locate(p, id)?;
                p.tracks[ti].clips.remove(ci);
            }
            // The clip may move when others before it go; its sound must start with it.
            tidy(p);
            if p.clip(&clip).is_some_and(|c| c.angles.is_empty()) {
                detach(p, &clip)?;
            }
            let (ti, ci) = locate(p, &clip)?;
            p.tracks[ti].clips[ci].angles = angles;
            select = Some(clip);
        }
        Edit::AddTake { clip, asset, at } => {
            let (ti, ci) = locate(p, &clip)?;
            if p.assets.get(&asset).is_none_or(|a| a.kind != AssetKind::Audio) {
                return Err("only sounds have takes".into());
            }
            let c = &mut p.tracks[ti].clips[ci];
            let Content::Media { asset: own, .. } = &c.content else { return Err("only sounds have takes".into()) };
            let own = own.clone();
            if c.angles.is_empty() {
                c.angles.push(Angle { asset: own.clone(), shift: 0 });
            }
            if c.angles.len() >= ANGLES {
                return Err(format!("a clip keeps up to {ANGLES} takes"));
            }
            // The film moment `t` is at `t - at` in the new one.
            let now = c.angles.iter().find(|a| a.asset == own).map_or(0, |a| a.shift);
            let shift = now + c.start - at - c.source_time(c.start);
            c.angles.push(Angle { asset, shift });
            let take = c.angles.len() - 1;
            select = Some(switch_take(p, ti, ci, take)?);
        }
        Edit::Take { clip, take } => {
            let (ti, ci) = locate(p, &clip)?;
            select = Some(switch_take(p, ti, ci, take)?);
        }
        Edit::Angle { clip, at, angle } => {
            let (ti, mut ci) = locate(p, &clip)?;
            let (at, frame) = (p.snap(at), p.frame());
            let c = &p.tracks[ti].clips[ci];
            let Content::Media { asset, frozen, .. } = &c.content else { return Err("this clip has one camera".into()) };
            let next = c.angles.get(angle).ok_or("this clip has no such camera")?.clone();
            let was = c.angles.iter().find(|a| a.asset == *asset).ok_or("this clip has one camera")?.clone();
            if next == was {
                return Ok(Some(clip));
            }
            let length = p.assets.get(&next.asset).ok_or("unknown media")?.lasts();
            let by = next.shift - was.shift;
            let films = |t: Time| (0..length).contains(&(c.source_time(t) + by));
            if !films(at.clamp(c.start, c.end() - frame)) {
                return Err("that camera was not filming at this moment".into());
            }
            // The last frame it still has.
            let mut end = c.end();
            if !*frozen && !films(end - frame) {
                let mut lo = at.max(c.start);
                while end - lo > frame {
                    let mid = p.snap((lo + end) / 2);
                    if films(mid) { lo = mid } else { end = mid }
                }
            }
            if at > c.start && at < c.end() {
                split_at(p, ti, ci, at)?;
                ci += 1;
            }
            if end < p.tracks[ti].clips[ci].end() {
                split_at(p, ti, ci, end)?;
            }
            let c = &mut p.tracks[ti].clips[ci];
            if let Content::Media { asset, source_in, .. } = &mut c.content {
                (*asset, *source_in) = (next.asset, (*source_in + by).max(0));
            }
            c.beats.clear();
            select = Some(c.id.clone());
        }
        Edit::Rename { name } => {
            let name = name.trim();
            if name.is_empty() {
                return Err("enter a name".into());
            }
            p.name = name.into();
        }
        Edit::CutOut { clip, mut spans, said } => {
            let (ti, ci) = locate(p, &clip)?;
            let (start, end) = (p.tracks[ti].clips[ci].start, p.tracks[ti].clips[ci].end());
            spans.iter_mut().for_each(|s| *s = (p.snap(s.0.clamp(start, end)), p.snap(s.1.clamp(start, end))));
            spans.retain(|s| s.0 < s.1);
            spans.sort_unstable();
            if spans.len() > 2_000 || said.len() > 20_000 || spans.windows(2).any(|w| w[1].0 < w[0].1) {
                return Err("those cuts overlap".into());
            }
            if spans.iter().map(|s| s.1 - s.0).sum::<Time>() >= end - start {
                return Err("that would leave nothing of the clip".into());
            }
            for &(from, to) in spans.iter().rev() {
                let mut i = ci;
                // Stretches may touch: then the clip already ends here.
                if to < p.tracks[ti].clips[ci].end() {
                    split_at(p, ti, ci, to)?;
                }
                if from > start {
                    split_at(p, ti, ci, from)?;
                    i += 1;
                }
                p.tracks[ti].clips.remove(i);
                // What came after in this clip moves up; its neighbours stay where they are.
                for c in p.tracks[ti].clips[i..].iter_mut().filter(|c| c.end() <= end) {
                    c.start -= to - from;
                }
            }
            unsay(p, &spans, &said);
            follow_cuts(p, &spans, end, ti == 0);
            select = p.tracks[ti].clips.get(ci).map(|c| c.id.clone());
        }
        Edit::SplitMany { clip, mut times } => {
            let (ti, ci) = locate(p, &clip)?;
            let (start, end) = (p.tracks[ti].clips[ci].start, p.tracks[ti].clips[ci].end());
            times.iter_mut().for_each(|t| *t = p.snap(*t));
            times.retain(|t| *t > start && *t < end);
            times.sort_unstable();
            times.dedup();
            if times.is_empty() || times.len() > 2_000 {
                return Err("there is nothing to split there".into());
            }
            for t in times.into_iter().rev() {
                split_at(p, ti, ci, t)?;
            }
            select = Some(clip);
        }
        Edit::Replace { clip, asset } => {
            let (ti, ci) = locate(p, &clip)?;
            let a = p.assets.get(&asset).ok_or("import the file first")?.clone();
            let sound = p.tracks[ti].kind == TrackKind::Audio;
            if sound && !a.has_audio || !sound && a.kind == AssetKind::Audio {
                return Err(if sound { "choose a file with sound" } else { "choose a video or a photo" }.into());
            }
            let frame = p.frame();
            let c = &mut p.tracks[ti].clips[ci];
            let needs = c.source_offset(c.duration);
            let Content::Media { asset, source_in, speed, curve, reversed, frozen } = &mut c.content else {
                return Err("only videos, photos and sounds can be replaced".into());
            };
            (*asset, *source_in) = (a.id.clone(), 0);
            c.beats.clear();
            c.angles.clear();
            if a.kind == AssetKind::Image {
                (*speed, *reversed, *frozen) = (1.0, false, false);
                curve.clear();
            } else if !*frozen && needs > a.lasts() as f64 {
                *speed = 1.0;
                curve.clear();
                c.duration = c.duration.min(a.duration.div_euclid(frame) * frame).max(frame);
                c.keys.values_mut().for_each(|k| k.retain(|k| k.t <= c.duration));
                c.keys.retain(|_, k| !k.is_empty());
            }
            select = Some(clip);
        }
        Edit::Paste { from, at, main } => {
            let mut c = *from;
            if let Content::Media { asset, .. } = &c.content
                && !p.assets.contains_key(asset)
            {
                return Err("the copied clip's file is not in this project".into());
            }
            if c.angles.iter().any(|a| !p.assets.contains_key(&a.asset)) {
                c.angles.clear();
            }
            renew(&mut c);
            if let Content::Film { tracks, .. } = &c.content {
                let known = |c: &Clip| !matches!(&c.content, Content::Media { asset, .. } if !p.assets.contains_key(asset));
                let mut inner = tracks.iter().flat_map(|t| &t.clips);
                if !inner.all(known) {
                    return Err("the copied clip's files are not in this project".into());
                }
            }
            c.start = at.clamp(0, MAX_TIME);
            c.group = None;
            c.transition = None;
            // Checked before its length is used to find a place.
            p.validate_clip(&c)?;
            let main = main && kind_for(p, &c.content) == TrackKind::Overlay && matches!(c.content, Content::Media { .. } | Content::Film { .. });
            if main && p.tracks[0].locked {
                return Err("the track is locked".into());
            }
            select = Some(place(p, c, main.then_some(0)));
        }
        Edit::MoveMany { clips, by } => {
            let by = p.snap(by.clamp(-MAX_TIME, MAX_TIME));
            let chosen: std::collections::HashSet<String> = clips.into_iter().collect();
            for id in &chosen {
                locate(p, id)?;
            }
            // Nothing goes before the beginning, and all keep their distances.
            let first = p.tracks[1..].iter().flat_map(|t| &t.clips).filter(|c| chosen.contains(&c.id)).map(|c| c.start).min();
            let by = by.max(-first.unwrap_or(MAX_TIME));
            for t in &mut p.tracks[1..] {
                let mut moved = false;
                for c in t.clips.iter_mut().filter(|c| chosen.contains(&c.id)) {
                    c.start += by;
                    moved = true;
                }
                if moved {
                    t.clips.sort_by_key(|c| c.start);
                    if t.clips.windows(2).any(|w| w[0].end() > w[1].start) {
                        return Err("another clip is in the way".into());
                    }
                }
            }
            let (block, rest): (Vec<Clip>, Vec<Clip>) = p.tracks[0].clips.drain(..).partition(|c| chosen.contains(&c.id));
            let want = block.first().map_or(0, |c| c.start + by);
            p.tracks[0].clips = rest;
            pack(p);
            let i = p.tracks[0].clips.iter().position(|o| want < o.start + o.duration / 2).unwrap_or(p.tracks[0].clips.len());
            p.tracks[0].clips.splice(i..i, block);
        }
        Edit::Marker { at } => {
            let at = p.snap(at.clamp(0, MAX_TIME));
            match p.markers.binary_search(&at) {
                Ok(i) => drop(p.markers.remove(i)),
                Err(i) => p.markers.insert(i, at),
            }
        }
        Edit::ClearMarkers => p.markers.clear(),
        Edit::PasteLook { clip, from } => {
            let (ti, ci) = locate(p, &clip)?;
            let c = &mut p.tracks[ti].clips[ci];
            let mut look = serde_json::to_value(&from.props).map_err(|e| e.to_string())?;
            if let Value::Object(m) = &mut look {
                m.retain(|k, _| LOOK.contains(&k.as_str()));
            }
            c.props = patched(&c.props, look)?;
            match (&mut c.content, from.content) {
                (Content::Text(to), Content::Text(s)) => *to = TextStyle { text: std::mem::take(&mut to.text), ..s },
                (Content::Shape { color, .. }, Content::Shape { color: s, .. }) => *color = s,
                _ => {}
            }
        }
    }
    tidy(p);
    Ok(select)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn editor() -> (Editor, String) {
        let mut e = Editor::new(Project::new("t", 1280, 720, 30));
        for (id, kind) in [("v", AssetKind::Video), ("a", AssetKind::Audio), ("i", AssetKind::Image)] {
            e.add_asset(Asset {
                id: id.into(), path: id.into(), name: id.into(), kind,
                duration: 10 * FLICKS, width: 640, height: 360, has_audio: kind != AssetKind::Image, repeats: false, credit: String::new(),
            });
        }
        let c = go(&mut e, json!({"op":"add_media","asset":"v","at":0})).unwrap();
        (e, c)
    }
    fn go(e: &mut Editor, v: Value) -> Result<String, String> {
        e.apply(serde_json::from_value(v).unwrap(), "").map(Option::unwrap_or_default)
    }
    fn src(c: &Clip) -> (Time, Time) {
        (c.source_time(c.start), c.source_time(c.end()))
    }

    #[test]
    fn only_the_sound_of_a_video_is_added() {
        let (mut e, _) = editor();
        let c = go(&mut e, json!({"op":"add_media","asset":"v","at":FLICKS,"sound":true})).unwrap();
        let t = e.project.tracks.iter().find(|t| t.clips.iter().any(|x| x.id == c)).unwrap();
        assert_eq!((t.kind, t.clips[0].start), (TrackKind::Audio, FLICKS));
        assert_eq!(e.project.tracks[0].clips.len(), 1);
        assert!(go(&mut e, json!({"op":"add_media","asset":"i","at":0,"sound":true})).unwrap_err().contains("no sound"));
        let a = go(&mut e, json!({"op":"add_media","asset":"a","at":0,"sound":true})).unwrap();
        assert!(e.project.tracks.iter().any(|t| t.kind == TrackKind::Audio && t.clips.iter().any(|x| x.id == a)));
        e.project.validate().unwrap();
    }

    #[test]
    fn split_keeps_source_continuous_forward_and_reversed() {
        for reverse in [false, true] {
            let (mut e, c) = editor();
            go(&mut e, json!({"op":"speed","clip":c,"speed":2.0})).unwrap();
            if reverse {
                go(&mut e, json!({"op":"reverse","clip":c})).unwrap();
            }
            go(&mut e, json!({"op":"split","clip":c,"at":2*FLICKS})).unwrap();
            let cs = &e.project.tracks[0].clips;
            assert_eq!(cs.len(), 2);
            assert_eq!(src(&cs[0]).1, src(&cs[1]).0);
            let want = if reverse { (10 * FLICKS, 0) } else { (0, 10 * FLICKS) };
            assert_eq!((src(&cs[0]).0, src(&cs[1]).1), want);
        }
    }

    #[test]
    fn clips_share_the_screen_and_tracks_change_places() {
        let (mut e, a) = editor();
        let s = FLICKS;
        let b = go(&mut e, json!({"op":"split","clip":a,"at":2 * s})).unwrap();
        let c = go(&mut e, json!({"op":"split","clip":b,"at":3 * s})).unwrap();
        let (long, short) = (e.project.clip(&c).unwrap().duration, s);
        assert!(long >= short);
        for (layout, wide, high) in [("side", 1.0 / 3.0, 1.0), ("stack", 1.0, 1.0 / 3.0), ("grid", 0.5, 0.5), ("corners", 0.3, 0.3)] {
            go(&mut e, json!({"op":"arrange","clips":[c, a, b],"layout":layout})).unwrap();
            let p = &e.project;
            let asset = p.assets.values().find(|a| a.kind == AssetKind::Video).unwrap();
            let shape = (asset.width as f32 / asset.height as f32) / (p.width as f32 / p.height as f32);
            for id in [&a, &b, &c] {
                let x = p.clip(id).unwrap();
                assert_eq!((x.start, x.duration), (0, short), "{layout}");
                // What is left of the picture is as large as its place.
                let q = &x.props;
                let size = (shape.min(1.0) * q.scale * (1.0 - q.crop[0] - q.crop[2]), (1.0 / shape).min(1.0) * q.scale * (1.0 - q.crop[1] - q.crop[3]));
                if id == &c {
                    assert!((size.0 - wide).abs() < 0.01 && (size.1 - high).abs() < 0.01, "{layout} {size:?}");
                }
                assert!(q.x.abs() + size.0 / 2.0 < 0.51 && q.y.abs() + size.1 / 2.0 < 0.51);
            }
            assert_eq!(p.tracks.len(), 3);
        }
        assert!(go(&mut e, json!({"op":"arrange","clips":[a],"layout":"side"})).is_err());
        let order = |e: &Editor| e.project.tracks.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        let was = order(&e);
        go(&mut e, json!({"op":"move_track","track":was[1],"up":true})).unwrap();
        assert_eq!(order(&e), [was[0].clone(), was[2].clone(), was[1].clone()]);
        for (t, up) in [(&was[1], true), (&was[2], false), (&was[0], true)] {
            assert!(go(&mut e, json!({"op":"move_track","track":t,"up":up})).is_err());
        }
    }

    #[test]
    fn what_repeats_can_be_any_length() {
        let (mut e, _) = editor();
        let gif = Asset { id: "g".into(), duration: FLICKS, repeats: true, has_audio: false, ..e.project.assets["v"].clone() };
        e.add_asset(gif.clone());
        let c = go(&mut e, json!({"op":"add_media","asset":"g","at":0,"overlay":true})).unwrap();
        go(&mut e, json!({"op":"trim","clip":c,"end":9 * FLICKS})).unwrap();
        let x = e.project.clip(&c).unwrap();
        assert_eq!(x.duration, 9 * FLICKS);
        for (t, at) in [(0, 0), (FLICKS / 4, FLICKS / 4), (FLICKS, 0), (17 * FLICKS / 2, FLICKS / 2)] {
            assert_eq!(x.shown_time(x.start + t, e.project.frame(), &gif), at);
        }
        go(&mut e, json!({"op":"reverse","clip":c})).unwrap();
        let x = e.project.clip(&c).unwrap();
        assert!((0..=9 * 30).all(|i| (0..FLICKS).contains(&x.shown_time(x.start + i * FLICKS / 30, e.project.frame(), &gif))));
        go(&mut e, json!({"op":"speed","clip":c,"speed":4.0})).unwrap();
        e.project.validate().unwrap();
        // A file that does not repeat takes its place only for as long as it lasts.
        go(&mut e, json!({"op":"speed","clip":c,"speed":1.0})).unwrap();
        go(&mut e, json!({"op":"trim","clip":c,"end":30 * FLICKS})).unwrap();
        go(&mut e, json!({"op":"replace","clip":c,"asset":"v"})).unwrap();
        assert!(e.project.clip(&c).unwrap().duration <= 10 * FLICKS);
    }

    #[test]
    fn a_cut_moves_and_the_film_stays_as_long() {
        let (mut e, a) = editor();
        let s = FLICKS;
        let whole = e.project.duration();
        let b = go(&mut e, json!({"op":"split","clip":a,"at":4 * s})).unwrap();
        go(&mut e, json!({"op":"transition","clip":b,"kind":"dissolve","duration":s})).unwrap();
        let part = |e: &Editor, id: &str| { let c = e.project.clip(id).unwrap(); (c.start, c.source_time(c.start), c.duration) };
        for by in [s, -2 * s] {
            let was = part(&e, &b);
            go(&mut e, json!({"op":"roll","clip":b,"by":by})).unwrap();
            assert_eq!(part(&e, &b), (was.0 + by, was.1 + by, was.2 - by));
            assert_eq!((part(&e, &a).2, e.project.duration()), (was.0 + by, whole));
            assert_eq!(e.project.clip(&b).unwrap().transition.as_ref().unwrap().duration, s);
        }
        // No further than the files go, and never to nothing.
        go(&mut e, json!({"op":"roll","clip":b,"by":-99 * s})).unwrap();
        assert_eq!((part(&e, &a).2, e.project.duration()), (e.project.frame(), whole));
        assert!(go(&mut e, json!({"op":"roll","clip":b,"by":-s})).is_err());
        assert!(go(&mut e, json!({"op":"roll","clip":a,"by":s})).is_err());
    }

    #[test]
    fn words_are_replaced_in_all_captions() {
        let (mut e, _) = editor();
        let s = FLICKS;
        let items: Vec<Value> = ["Clip craft, clip CRAFT!", "നല്ല ക്ലിപ്പ്", "İstanbul"].iter().enumerate()
            .map(|(i, t)| json!({"start":i as Time * s,"end":(i as Time + 1) * s,"text":t})).collect();
        go(&mut e, json!({"op":"add_captions","items":items})).unwrap();
        let t = e.project.tracks.iter().find(|t| t.captions).unwrap().id.clone();
        let mut change = |find: &str, with: &str| {
            go(&mut e, json!({"op":"reword","track":t,"find":find,"with":with})).map(|_| {
                let t = e.project.tracks.iter().find(|x| x.id == t).unwrap();
                t.clips.iter().map(|c| match &c.content { Content::Text(s) => s.text.clone(), _ => String::new() }).collect::<Vec<_>>()
            })
        };
        assert_eq!(change("clip craft", "ClipCraft").unwrap()[0], "ClipCraft, ClipCraft!");
        assert_eq!(change("ക്ലിപ്പ്", "വീഡിയോ").unwrap()[1], "നല്ല വീഡിയോ");
        assert_eq!(change("İSTANBUL", "Rome").unwrap()[2], "Rome");
        assert!(change("", "x").is_err());
        assert!(change("not there", "x").is_err());
    }

    #[test]
    fn captions_move_with_what_is_cut_out() {
        let (mut e, a) = editor();
        let s = FLICKS;
        let items: Vec<Value> = [(0, 2), (4, 5), (6, 8)].iter().map(|(a, b)| json!({"start":a*s,"end":b*s,"text":"x"})).collect();
        go(&mut e, json!({"op":"add_captions","items":items})).unwrap();
        go(&mut e, json!({"op":"cut_out","clip":a,"spans":[[2*s,4*s],[4*s,5*s]]})).unwrap();
        let track = e.project.tracks.iter().find(|t| t.captions).unwrap();
        assert_eq!(track.clips.iter().map(|c| (c.start / s, c.end() / s)).collect::<Vec<_>>(), [(0, 2), (3, 5)]);
        assert!(e.undo());
        assert_eq!(e.project.tracks.iter().find(|t| t.captions).unwrap().clips.len(), 3);
    }

    #[test]
    fn words_that_are_cut_out_leave_the_captions() {
        let (mut e, a) = editor();
        let s = FLICKS;
        let items = json!([{"start":0,"end":4*s,"text":"Um, we go, um, home"}, {"start":4*s,"end":5*s,"text":"um"}, {"start":5*s,"end":8*s,"text":"hum um\nthere"}]);
        go(&mut e, json!({"op":"add_captions","items":items})).unwrap();
        // The last two are not in what is cut, or not in the captions.
        let said = json!([{"start":0,"end":s/2,"text":" Um"}, {"start":4*s,"end":5*s,"text":"um"}, {"start":2*s,"end":3*s,"text":"um"}, {"start":0,"end":s/4,"text":"er"}]);
        go(&mut e, json!({"op":"cut_out","clip":a,"spans":[[0,s/2],[4*s,4*s+s*3/4]],"said":said})).unwrap();
        let texts = |e: &Editor| -> Vec<String> {
            let track = e.project.tracks.iter().find(|t| t.captions).unwrap();
            track.clips.iter().map(|c| if let Content::Text(t) = &c.content { t.text.clone() } else { String::new() }).collect()
        };
        assert_eq!(texts(&e), ["We go, um, home", "hum um\nthere"]);
        assert!(e.undo());
        assert_eq!(texts(&e).len(), 3);
        for (text, part, left) in [
            ("um a um", 0.9, Some("um a")),
            ("so um\nthere", 0.4, Some("so\nthere")),
            ("so\num there", 0.4, Some("so\nthere")),
            ("Yes. Um, écoute", 0.5, Some("Yes. Écoute")),
            ("umbrella", 0.5, None),
            ("", 0.5, None),
        ] {
            assert_eq!(without_word(text, "Um", part).as_deref(), left, "{text}");
        }
        assert_eq!(without_word("a , b", "…", 0.5), None);
    }

    #[test]
    fn another_transition_keeps_the_length() {
        let (mut e, a) = editor();
        let b = go(&mut e, json!({"op":"duplicate","clip":a})).unwrap();
        go(&mut e, json!({"op":"transition","clip":b,"kind":"dissolve","duration":2*FLICKS})).unwrap();
        go(&mut e, json!({"op":"transition","clip":b,"kind":"dissolve"})).unwrap();
        assert_eq!(e.project.clip(&b).unwrap().transition.as_ref().unwrap().duration, 2 * FLICKS);
    }

    #[test]
    fn a_curve_and_back_keeps_the_whole_source() {
        let (mut e, c) = editor();
        let before = e.project.clip(&c).unwrap().duration;
        for points in [json!([[0, 2.5], [0.4, 0.4], [0.6, 0.4], [1, 2.5]]), json!([[0, 0.5], [1, 3.0]])] {
            go(&mut e, json!({"op":"speed_curve","clip":c,"points":points})).unwrap();
            go(&mut e, json!({"op":"speed","clip":c,"speed":1.0})).unwrap();
            assert_eq!(e.project.clip(&c).unwrap().duration, before);
        }
        // The first part of a split stops short of the end of the source, and keeps its frames too.
        go(&mut e, json!({"op":"split","clip":c,"at":before / 3})).unwrap();
        let part = e.project.clip(&c).unwrap().duration;
        for points in [json!([[0, 2.5], [0.4, 0.4], [0.6, 0.4], [1, 2.5]]), json!([[0, 4.0], [0.5, 0.7], [1, 0.5]])] {
            go(&mut e, json!({"op":"speed_curve","clip":c,"points":points})).unwrap();
            go(&mut e, json!({"op":"speed","clip":c,"speed":1.0})).unwrap();
            assert_eq!(e.project.clip(&c).unwrap().duration, part);
        }
    }

    #[test]
    fn stretches_can_be_cut_out() {
        for reverse in [false, true] {
            let (mut e, a) = editor();
            let b = go(&mut e, json!({"op":"duplicate","clip":a})).unwrap();
            if reverse {
                go(&mut e, json!({"op":"reverse","clip":a})).unwrap();
            }
            let s = FLICKS;
            go(&mut e, json!({"op":"cut_out","clip":a,"spans":[[4*s,5*s],[0,s],[9*s,10*s]]})).unwrap();
            let cs = e.project.tracks[0].clips.clone();
            assert_eq!(cs.iter().map(|c| c.duration / s).collect::<Vec<_>>(), [3, 4, 10]);
            let want = if reverse { [(9 * s, 6 * s), (5 * s, s)] } else { [(s, 4 * s), (5 * s, 9 * s)] };
            assert_eq!([src(&cs[0]), src(&cs[1])], want);
            assert_eq!((cs[2].id.clone(), cs[2].start), (b, 7 * s));
            assert!(e.undo());
            assert_eq!(e.project.tracks[0].clips.len(), 2);
            for bad in [json!([[0, 10 * s]]), json!([[0, 3 * s], [2 * s, 4 * s]])] {
                assert!(go(&mut e, json!({"op":"cut_out","clip":a,"spans":bad})).is_err());
            }
        }
        // On a sound track the rest closes up, but a later sound stays in place.
        let (mut e, _) = editor();
        let a = go(&mut e, json!({"op":"add_media","asset":"a","at":FLICKS})).unwrap();
        let copied = e.project.clip(&a).unwrap().clone();
        let b = go(&mut e, json!({"op":"paste","from":copied,"at":11*FLICKS})).unwrap();
        go(&mut e, json!({"op":"cut_out","clip":a,"spans":[[3*FLICKS,5*FLICKS]]})).unwrap();
        let t = e.project.tracks.last().unwrap();
        assert_eq!(t.clips.iter().map(|c| (c.start / FLICKS, c.end() / FLICKS)).collect::<Vec<_>>(), [(1, 3), (3, 9), (11, 21)]);
        assert_eq!(t.clips[2].id, b);
        let first = t.clips[0].id.clone();
        go(&mut e, json!({"op":"split_many","clip":first,"times":[2*FLICKS, 2*FLICKS, 99*FLICKS, 0]})).unwrap();
        assert_eq!(e.project.tracks.last().unwrap().clips.len(), 4);
        assert!(go(&mut e, json!({"op":"split_many","clip":first,"times":[]})).is_err());
    }

    #[test]
    fn several_clips_move_together() {
        let (mut e, a) = editor();
        let b = go(&mut e, json!({"op":"duplicate","clip":a})).unwrap();
        let c = go(&mut e, json!({"op":"duplicate","clip":b})).unwrap();
        let s = FLICKS;
        let text = |e: &mut Editor, at: Time| go(e, json!({"op":"add_text","at":at,"style":{"text":"x"}})).unwrap();
        let (x, y) = (text(&mut e, 2 * s), text(&mut e, 6 * s));
        go(&mut e, json!({"op":"move_many","clips":[a, b, x],"by":11 * s})).unwrap();
        let main: Vec<_> = e.project.tracks[0].clips.iter().map(|c| c.id.clone()).collect();
        assert_eq!(main, [c.clone(), a.clone(), b]);
        assert_eq!(e.project.clip(&x).unwrap().start, 13 * s);
        go(&mut e, json!({"op":"move_many","clips":[x, y],"by":-99 * s})).unwrap();
        assert_eq!((e.project.clip(&y).unwrap().start, e.project.clip(&x).unwrap().start), (0, 7 * s));
        // Into another clip, a clip that is gone, or absurdly far: nothing changes.
        let before = e.project.clone();
        for v in [json!({"op":"move_many","clips":[y],"by":6 * s}), json!({"op":"move_many","clips":[y, "nope"],"by":s}), json!({"op":"move_many","clips":[y],"by":6 * s + 1})] {
            assert!(go(&mut e, v).is_err());
            assert_eq!(e.project, before);
        }
        go(&mut e, json!({"op":"move_many","clips":[],"by":i64::MIN})).unwrap();
        let _ = go(&mut e, json!({"op":"move_many","clips":[x],"by":i64::MAX}));
        assert!(e.project.clip(&x).unwrap().start <= MAX_TIME);
    }

    #[test]
    fn markers_stay_in_order_and_toggle() {
        let (mut e, _) = editor();
        for t in [5, 1, 3, 1] {
            go(&mut e, json!({"op":"marker","at":t * FLICKS + 7})).unwrap();
        }
        assert_eq!(e.project.markers, [3 * FLICKS, 5 * FLICKS]);
        go(&mut e, json!({"op":"marker","at":-9})).unwrap();
        assert_eq!(e.project.markers[0], 0);
        go(&mut e, json!({"op":"clear_markers"})).unwrap();
        assert!(e.project.markers.is_empty());
    }

    #[test]
    fn copies_looks_and_replacements() {
        let (mut e, a) = editor();
        go(&mut e, json!({"op":"props","clip":a,"patch":{"filter":"noir","x":0.3,"volume":0.5,"curves":[[0.1,0.25,0.5,0.75,1.0],[0,0.25,0.5,0.75,1],[0,0.25,0.5,0.75,1],[0,0.25,0.5,0.75,1]]}})).unwrap();
        let copied = e.project.clip(&a).unwrap().clone();
        let b = go(&mut e, json!({"op":"paste","from":copied,"at":FLICKS,"main":true})).unwrap();
        assert_eq!(e.project.tracks[0].clips.len(), 2);
        assert_eq!(e.project.clip(&b).unwrap().props, copied.props);
        let over = go(&mut e, json!({"op":"add_media","asset":"i","at":0,"overlay":true})).unwrap();
        go(&mut e, json!({"op":"paste_look","clip":over,"from":copied})).unwrap();
        let p = &e.project.clip(&over).unwrap().props;
        assert_eq!((p.filter.as_str(), p.curves[0][0], p.x, p.volume), ("noir", 0.1, 0.0, 1.0));
        // Hostile copies are refused.
        for (k, v) in [("duration", json!(-5)), ("duration", json!(i64::MAX)), ("start", json!(i64::MIN)), ("content", json!({"type":"media","asset":"nope"}))] {
            let mut c = serde_json::to_value(&copied).unwrap();
            c[k] = v.clone();
            let r = go(&mut e, json!({"op":"paste","from":c,"at":0}));
            assert!(k == "start" || r.is_err(), "{k} {v}");
        }
        // Too short a file ends the clip earlier; a photo keeps the length.
        e.add_asset(Asset { id: "s".into(), duration: 3 * FLICKS, ..e.project.assets["v"].clone() });
        go(&mut e, json!({"op":"speed","clip":a,"speed":0.5})).unwrap();
        go(&mut e, json!({"op":"replace","clip":a,"asset":"i"})).unwrap();
        assert_eq!(e.project.clip(&a).unwrap().duration, 20 * FLICKS);
        go(&mut e, json!({"op":"replace","clip":a,"asset":"s"})).unwrap();
        let c = e.project.clip(&a).unwrap();
        assert_eq!((c.duration, c.props.filter.as_str()), (3 * FLICKS, "noir"));
        assert!(go(&mut e, json!({"op":"replace","clip":a,"asset":"a"})).is_err());
    }

    #[test]
    fn trim_is_limited_by_source_and_main_track_stays_gapless() {
        let (mut e, a) = editor();
        let b = go(&mut e, json!({"op":"duplicate","clip":a})).unwrap();
        go(&mut e, json!({"op":"trim","clip":a,"start":3*FLICKS,"end":8*FLICKS})).unwrap();
        let p = e.project.clone();
        assert_eq!(p.clip(&a).unwrap().start, 0);
        assert_eq!(src(p.clip(&a).unwrap()), (3 * FLICKS, 8 * FLICKS));
        assert_eq!(p.clip(&b).unwrap().start, 5 * FLICKS);
        go(&mut e, json!({"op":"trim","clip":a,"start":-99*FLICKS,"end":99*FLICKS})).unwrap();
        assert_eq!(src(e.project.clip(&a).unwrap()), (0, 10 * FLICKS));
    }

    #[test]
    fn slipping_changes_what_is_shown_and_nothing_else() {
        let (mut e, c) = editor();
        go(&mut e, json!({"op":"trim","clip":c,"start":FLICKS,"end":3 * FLICKS})).unwrap();
        for (speed, from, seen) in [(1.0, 4, 4), (1.0, 20, 8), (1.0, -3, 0), (2.0, 20, 8)] {
            go(&mut e, json!({"op":"speed","clip":c,"speed":speed})).unwrap();
            let was = e.project.clip(&c).unwrap().clone();
            go(&mut e, json!({"op":"slip","clip":c,"from":from * FLICKS})).unwrap();
            let now = e.project.clip(&c).unwrap();
            assert_eq!((now.start, now.duration), (was.start, was.duration));
            assert_eq!(src(now), (seen * FLICKS, seen * FLICKS + 2 * FLICKS), "{speed} {from}");
        }
        let photo = go(&mut e, json!({"op":"add_media","asset":"i","at":0})).unwrap();
        assert!(go(&mut e, json!({"op":"slip","clip":photo,"from":0})).is_err());
        let whole = go(&mut e, json!({"op":"wrap","clips":[c, photo]})).unwrap();
        let end = e.project.duration() - FLICKS;
        go(&mut e, json!({"op":"trim","clip":whole,"end":end})).unwrap();
        go(&mut e, json!({"op":"slip","clip":whole,"from":MAX_TIME})).unwrap();
        let Content::Film { from, .. } = &e.project.clip(&whole).unwrap().content else { panic!() };
        assert_eq!(*from, FLICKS);
    }

    #[test]
    fn reversed_trim_moves_the_correct_source_edge() {
        let (mut e, a) = editor();
        go(&mut e, json!({"op":"reverse","clip":a})).unwrap();
        go(&mut e, json!({"op":"trim","clip":a,"end":6*FLICKS})).unwrap();
        assert_eq!(src(e.project.clip(&a).unwrap()), (10 * FLICKS, 4 * FLICKS));
        go(&mut e, json!({"op":"trim","clip":a,"start":FLICKS})).unwrap();
        assert_eq!(src(e.project.clip(&a).unwrap()), (9 * FLICKS, 4 * FLICKS));
    }

    #[test]
    fn overlapping_items_get_their_own_track_in_sensible_order() {
        let (mut e, _) = editor();
        go(&mut e, json!({"op":"add_media","asset":"a","at":0})).unwrap();
        go(&mut e, json!({"op":"add_text","at":0})).unwrap();
        go(&mut e, json!({"op":"add_media","asset":"i","at":0,"overlay":true})).unwrap();
        go(&mut e, json!({"op":"add_media","asset":"i","at":FLICKS,"overlay":true})).unwrap();
        use TrackKind::*;
        let kinds: Vec<_> = e.project.tracks.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [Main, Overlay, Overlay, Text, Audio]);
    }

    #[test]
    fn undo_redo_round_trip_and_grouping() {
        let (mut e, c) = editor();
        let before = e.project.clone();
        for x in 1..5 {
            let edit = serde_json::from_value(json!({"op":"props","clip":c,"patch":{"x":x as f32/10.0}})).unwrap();
            e.apply(edit, "drag1").unwrap();
        }
        let after = e.project.clone();
        assert!(e.undo());
        assert_eq!(e.project, before);
        assert!(e.redo());
        assert_eq!(e.project, after);
    }

    #[test]
    fn invalid_edits_leave_the_project_untouched() {
        let (mut e, c) = editor();
        let before = e.project.clone();
        for bad in [
            json!({"op":"props","clip":c,"patch":{"scale":0.0}}),
            json!({"op":"props","clip":c,"patch":{"filter":"nope"}}),
            json!({"op":"speed","clip":c,"speed":50.0}),
            json!({"op":"canvas","width":101,"height":720}),
            json!({"op":"transition","clip":c,"kind":"dissolve"}),
            json!({"op":"key","clip":c,"prop":"bogus","at":0,"value":1.0}),
        ] {
            assert!(go(&mut e, bad).is_err());
        }
        assert_eq!(e.project, before);
    }

    #[test]
    fn takes_play_at_the_same_moment_of_the_film() {
        let (mut e, _) = editor();
        for (id, length) in [("one", 6), ("two", 9), ("three", 3)] {
            e.add_asset(Asset { id: id.into(), path: "".into(), name: id.into(), kind: AssetKind::Audio, duration: length * FLICKS, width: 0, height: 0, has_audio: true, repeats: false, credit: String::new() });
        }
        let c = go(&mut e, json!({"op":"add_media","asset":"one","at":10*FLICKS})).unwrap();
        assert!(go(&mut e, json!({"op":"take","clip":c,"take":0})).is_err());
        assert!(go(&mut e, json!({"op":"add_take","clip":c,"asset":"v","at":0})).is_err());
        // The second began half a second later.
        go(&mut e, json!({"op":"add_take","clip":c,"asset":"two","at":21*FLICKS/2})).unwrap();
        let at = |e: &Editor| {
            let c = e.project.clip(&c).unwrap();
            let Content::Media { asset, .. } = &c.content else { panic!() };
            (asset.clone(), c.start * 2 / FLICKS, c.duration * 2 / FLICKS, c.source_time(12 * FLICKS) * 2 / FLICKS)
        };
        assert_eq!(at(&e), ("two".into(), 21, 18, 3));
        // Trimmed, a take keeps its place.
        go(&mut e, json!({"op":"trim","clip":c,"start":11*FLICKS,"end":14*FLICKS})).unwrap();
        go(&mut e, json!({"op":"take","clip":c,"take":0})).unwrap();
        assert_eq!(at(&e), ("one".into(), 22, 6, 4));
        go(&mut e, json!({"op":"add_take","clip":c,"asset":"three","at":11*FLICKS})).unwrap();
        assert_eq!(at(&e), ("three".into(), 22, 6, 2));
        // Moved, all takes move.
        go(&mut e, json!({"op":"move","clip":c,"start":FLICKS})).unwrap();
        go(&mut e, json!({"op":"take","clip":c,"take":1})).unwrap();
        let c1 = e.project.clip(&c).unwrap();
        assert_eq!((c1.angles.len(), c1.source_time(2 * FLICKS)), (3, 3 * FLICKS / 2));
        e.project.validate().unwrap();
    }

    #[test]
    fn several_cameras_become_one_clip_and_can_be_switched() {
        let (mut e, a) = editor();
        let mut second = e.project.assets["v"].clone();
        second.id = "w".into();
        second.duration = 6 * FLICKS;
        e.add_asset(second);
        let b = go(&mut e, json!({"op":"add_media","asset":"w","at":0,"overlay":true})).unwrap();
        // The second camera was started two seconds later and stopped at eight.
        let angles = json!([{"asset":"v","shift":0},{"asset":"w","shift":-2*FLICKS}]);
        assert!(go(&mut e, json!({"op":"cameras","clip":a,"angles":[{"asset":"v","shift":0}]})).is_err());
        assert!(go(&mut e, json!({"op":"cameras","clip":a,"angles":[{"asset":"v","shift":0},{"asset":"a","shift":0}]})).is_err());
        assert!(go(&mut e, json!({"op":"cameras","clip":a,"angles":[{"asset":"v","shift":0},{"asset":"v","shift":1}]})).is_err());
        go(&mut e, json!({"op":"cameras","clip":a,"angles":angles,"remove":[b]})).unwrap();
        let kinds: Vec<TrackKind> = e.project.tracks.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [TrackKind::Main, TrackKind::Audio]);
        assert_eq!(e.project.tracks[0].clips[0].props.volume, 0.0);
        assert!(go(&mut e, json!({"op":"angle","clip":a,"at":FLICKS,"angle":1})).unwrap_err().contains("not filming"));
        assert!(go(&mut e, json!({"op":"angle","clip":a,"at":FLICKS,"angle":2})).is_err());
        let shown = |e: &Editor| -> Vec<(String, Time, Time)> {
            e.project.tracks[0].clips.iter().map(|c| {
                let Content::Media { asset, source_in, .. } = &c.content else { panic!() };
                (asset.clone(), c.duration / FLICKS, source_in / FLICKS)
            }).collect()
        };
        let now = go(&mut e, json!({"op":"angle","clip":a,"at":3*FLICKS,"angle":1})).unwrap();
        // Where it stopped filming, the first one goes on.
        assert_eq!(shown(&e), [("v".into(), 3, 0), ("w".into(), 5, 1), ("v".into(), 2, 8)]);
        assert_eq!(e.project.tracks[1].clips[0].duration, 10 * FLICKS);
        // The same one again changes nothing; at the start of a clip nothing is cut.
        go(&mut e, json!({"op":"angle","clip":now,"at":4*FLICKS,"angle":1})).unwrap();
        go(&mut e, json!({"op":"angle","clip":now,"at":3*FLICKS,"angle":0})).unwrap();
        assert_eq!(shown(&e), [("v".into(), 3, 0), ("v".into(), 5, 3), ("v".into(), 2, 8)]);
        assert!(e.undo() && e.undo() && e.undo());
        assert_eq!(e.project.tracks.len(), 2);
        assert_eq!(e.project.tracks[1].kind, TrackKind::Overlay);
    }

    #[test]
    fn clips_become_one_and_come_apart_as_they_were() {
        let (mut e, a) = editor();
        let b = go(&mut e, json!({"op":"add_media","asset":"i","at":10*FLICKS})).unwrap();
        let text = go(&mut e, json!({"op":"add_text","at":2*FLICKS,"style":{"text":"hi"},"duration":3*FLICKS})).unwrap();
        let sound = go(&mut e, json!({"op":"add_media","asset":"a","at":FLICKS})).unwrap();
        go(&mut e, json!({"op":"transition","clip":b,"kind":"dissolve","duration":FLICKS})).unwrap();
        let before = e.project.clone();
        assert!(go(&mut e, json!({"op":"wrap","clips":[a]})).is_err());
        let film = go(&mut e, json!({"op":"wrap","clips":[a,b,text,sound]})).unwrap();
        assert_eq!(e.project.tracks.len(), 1);
        assert_eq!(e.project.duration(), 13 * FLICKS);
        assert_eq!(e.project.every_clip().count(), 5);
        assert!(go(&mut e, json!({"op":"wrap","clips":[film]})).is_err());
        // Whole again, but for the names of tracks.
        go(&mut e, json!({"op":"unwrap","clip":film})).unwrap();
        let clips = |p: &Project| -> Vec<Vec<Clip>> { p.tracks.iter().map(|t| t.clips.clone()).collect() };
        assert_eq!(clips(&e.project), clips(&before));
        assert!(e.undo());
        // Cut, trimmed and copied like a video.
        let right = go(&mut e, json!({"op":"split","clip":film,"at":4*FLICKS})).unwrap();
        go(&mut e, json!({"op":"trim","clip":right,"end":60*FLICKS})).unwrap();
        assert_eq!(e.project.duration(), 13 * FLICKS);
        go(&mut e, json!({"op":"trim","clip":right,"end":11*FLICKS})).unwrap();
        go(&mut e, json!({"op":"trim","clip":film,"end":3*FLICKS})).unwrap();
        let copy = go(&mut e, json!({"op":"duplicate","clip":right})).unwrap();
        assert!(go(&mut e, json!({"op":"wrap","clips":[film, copy]})).unwrap_err().contains("apart"));
        go(&mut e, json!({"op":"delete","clips":[copy]})).unwrap();
        assert_eq!(e.project.duration(), 10 * FLICKS);
        // Only what was left of it comes back.
        go(&mut e, json!({"op":"unwrap","clip":right})).unwrap();
        let p = e.project.clone();
        let main: Vec<_> = p.tracks[0].clips.iter().map(|c| (c.start / FLICKS, c.duration / FLICKS)).collect();
        assert_eq!(main, [(0, 3), (3, 6), (9, 1)]);
        assert_eq!(p.tracks[0].clips[1].source_time(3 * FLICKS), 4 * FLICKS);
        let text = p.tracks.iter().find(|t| t.kind == TrackKind::Text).unwrap();
        assert_eq!((text.clips[0].start, text.clips[0].duration), (3 * FLICKS, FLICKS));
        for bad in [json!({"tracks":[],"from":0}), json!({"tracks":[{"id":"x","kind":"overlay","clips":[]}],"from":0})] {
            let mut p = (*p).clone();
            let mut c = bad;
            c["type"] = json!("film");
            p.tracks[0].clips[0].content = serde_json::from_value(c).unwrap();
            assert!(p.validate().is_err());
        }
    }

    #[test]
    fn freeze_inserts_a_still_and_transitions_need_neighbours() {
        let (mut e, c) = editor();
        let still = go(&mut e, json!({"op":"freeze","clip":c,"at":4*FLICKS})).unwrap();
        let p = e.project.clone();
        assert_eq!(p.tracks[0].clips.len(), 3);
        let s = p.clip(&still).unwrap();
        assert_eq!((s.source_time(s.start), s.source_time(s.end())), (4 * FLICKS, 4 * FLICKS));
        go(&mut e, json!({"op":"transition","clip":still,"kind":"wipe"})).unwrap();
        go(&mut e, json!({"op":"delete","clips":[c]})).unwrap();
        assert!(e.project.clip(&still).unwrap().transition.is_none());
    }

    #[test]
    fn keyframes_interpolate_and_survive_split() {
        let (mut e, c) = editor();
        go(&mut e, json!({"op":"key","clip":c,"prop":"x","at":0,"value":0.0})).unwrap();
        go(&mut e, json!({"op":"key","clip":c,"prop":"x","at":4*FLICKS,"value":1.0})).unwrap();
        assert_eq!(e.project.clip(&c).unwrap().props_at(2 * FLICKS).x, 0.5);
        let r = go(&mut e, json!({"op":"split","clip":c,"at":2*FLICKS})).unwrap();
        assert_eq!(e.project.clip(&r).unwrap().props_at(2 * FLICKS).x, 0.5);
        assert_eq!(e.project.clip(&r).unwrap().props_at(4 * FLICKS).x, 1.0);
    }

    #[test]
    fn speed_curves_keep_the_source_through_split_trim_and_reverse() {
        let ramp = json!([[0.0, 0.5], [0.4, 0.5], [0.6, 4.0], [1.0, 1.0]]);
        for reverse in [false, true] {
            let (mut e, c) = editor();
            if reverse {
                go(&mut e, json!({"op":"reverse","clip":c})).unwrap();
            }
            go(&mut e, json!({"op":"speed_curve","clip":c,"points":ramp})).unwrap();
            let near = |a: Time, b: Time| (a - b).abs() < FLICKS / 5;
            let whole = e.project.clip(&c).unwrap().clone();
            let want = if reverse { (10 * FLICKS, 0) } else { (0, 10 * FLICKS) };
            assert!(near(src(&whole).0, want.0) && near(src(&whole).1, want.1), "{:?}", src(&whole));
            // Splitting changes nothing about what plays when.
            let at = e.project.snap(whole.duration / 2);
            let r = go(&mut e, json!({"op":"split","clip":c,"at":at})).unwrap();
            for t in (0..whole.duration).step_by(FLICKS as usize / 7) {
                let part = e.project.clip(if t < at { &c } else { &r }).unwrap();
                assert!((part.source_time(t) - whole.source_time(t)).abs() < 10, "{t}");
            }
            // Nor does trimming, and pulling the edge back restores the clip.
            e.undo();
            go(&mut e, json!({"op":"trim","clip":c,"end":at})).unwrap();
            assert!((e.project.clip(&c).unwrap().source_time(at / 2) - whole.source_time(at / 2)).abs() < 10);
            for i in 1..200 {
                let end = at + i * e.project.frame();
                go(&mut e, json!({"op":"trim","clip":c,"end":end})).unwrap();
            }
            let Content::Media { curve, .. } = &e.project.clip(&c).unwrap().content else { unreachable!() };
            assert!(curve.len() < 8, "{curve:?}");
        }
        let (mut e, c) = editor();
        for bad in [json!([[0.0, 1.0]]), json!([[0.0, 1.0], [1.0, 0.0]]), json!([[0.0, 1.0], [1.0, 11.0]]), json!([[0.0, 1.0], [0.5, 1.0], [0.5, 2.0], [1.0, 1.0]])] {
            assert!(go(&mut e, json!({"op":"speed_curve","clip":c,"points":bad})).is_err());
        }
    }

    #[test]
    fn dragging_speed_back_and_forth_loses_nothing() {
        let (mut e, c) = editor();
        for i in 0..300 {
            let edit = json!({"op":"speed","clip":c,"speed": 1.0 + (i % 37) as f64 / 10.0});
            e.apply(serde_json::from_value(edit).unwrap(), "drag").unwrap();
        }
        e.apply(Edit::Speed { clip: c.clone(), speed: 1.0 }, "drag").unwrap();
        assert_eq!(e.project.clip(&c).unwrap().duration, 10 * FLICKS);
    }

    /// Deterministic random editing: every reachable project validates and undoes fully.
    #[test]
    fn random_edit_sequences_stay_valid() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for _ in 0..60 {
            let (mut e, _) = editor();
            for _ in 0..60 {
                let ids: Vec<String> = e.project.tracks.iter().flat_map(|t| &t.clips).map(|c| c.id.clone()).collect();
                let at = rnd(20 * FLICKS as u64) as i64;
                let to = rnd(20 * FLICKS as u64) as i64;
                let asset = ["v", "a", "i"][rnd(3) as usize];
                let tr = e.project.tracks[rnd(e.project.tracks.len() as u64) as usize].id.clone();
                let c = if ids.is_empty() { String::new() } else { ids[rnd(ids.len() as u64) as usize].clone() };
                let _ = go(&mut e, match rnd(13) {
                    0 | 1 => json!({"op":"add_media","asset":asset,"at":at,"overlay":rnd(2)==0}),
                    2 => json!({"op":"add_text","at":at}),
                    3 => json!({"op":"move","clip":c,"start":at,"track":tr}),
                    4 => json!({"op":"move","clip":c,"start":at}),
                    5 => json!({"op":"trim","clip":c,"start":at}),
                    6 => json!({"op":"trim","clip":c,"end":to}),
                    7 => json!({"op":"split","clip":c,"at":at}),
                    8 => json!({"op":"speed","clip":c,"speed":0.25 + rnd(16) as f64 / 4.0}),
                    9 => json!({"op":"reverse","clip":c}),
                    11 => json!({"op":"speed_curve","clip":c,"points":[[0.0, 0.2 + rnd(30) as f64 / 10.0], [0.3, 0.2 + rnd(30) as f64 / 10.0], [1.0, 1.0]]}),
                    10 => json!({"op":"transition","clip":c,"kind":"push"}),
                    _ => json!({"op":"delete","clips":[c]}),
                });
                e.project.validate().unwrap();
                for c in e.project.tracks.iter().flat_map(|t| &t.clips) {
                    if source_length(&e.project, c).is_some() {
                        let (a, b) = src(c);
                        // A clip is at least one frame long, which spans `speed` source frames.
                        let fastest = c.rate_at(0).max(c.rate_at(c.duration)).max(c.rate_at(c.duration * 3 / 10));
                        let slack = ((1.0 + fastest) * e.project.frame() as f64) as i64;
                        assert!(a.min(b) >= -slack && a.max(b) <= 10 * FLICKS + slack, "{a} {b}");
                    }
                }
            }
            while e.undo() {}
            assert!(e.project.tracks[0].clips.is_empty());
        }
    }

    #[test]
    fn groups_layers_and_cuts_on_the_beat() {
        let (mut e, first) = editor();
        let s = FLICKS;
        let second = go(&mut e, json!({"op":"add_media","asset":"v","at":99 * s})).unwrap();
        let layer = go(&mut e, json!({"op":"add_layer","at":s,"props":{"effect":"glitch"}})).unwrap();
        let t = e.project.find(&layer).unwrap().0;
        assert_eq!(e.project.tracks[t].kind, TrackKind::Overlay);
        // A layer only makes sense above the film.
        let main = e.project.tracks[0].id.clone();
        assert!(go(&mut e, json!({"op":"move","clip":layer,"track":main,"start":0})).is_err());

        assert!(go(&mut e, json!({"op":"group","clips":[first]})).is_err());
        go(&mut e, json!({"op":"group","clips":[first, layer]})).unwrap();
        let group = |e: &Editor, id: &str| e.project.clip(id).unwrap().group.clone();
        assert!(group(&e, &first).is_some() && group(&e, &first) == group(&e, &layer) && group(&e, &second).is_none());
        let copy = go(&mut e, json!({"op":"duplicate","clip":layer})).unwrap();
        assert!(group(&e, &copy).is_none());
        go(&mut e, json!({"op":"ungroup","clips":[first, layer]})).unwrap();
        assert!(group(&e, &layer).is_none());

        go(&mut e, json!({"op":"reverse","clip":second})).unwrap();
        let whole = e.project.clip(&second).unwrap().clone();
        let beats: Vec<Time> = (0..100).map(|i| i * s / 2 + s / 10).collect();
        go(&mut e, json!({"op":"to_beat","beats":beats,"every":4})).unwrap();
        let (x, y) = (e.project.clip(&first).unwrap(), e.project.clip(&second).unwrap());
        assert_eq!((x.end(), y.start, y.end()), (e.project.snap(s * 16 / 10), x.end(), e.project.snap(s * 36 / 10)));
        // Backwards, the end taken away is the start of the source.
        assert_eq!(y.source_time(y.start), whole.source_time(whole.start));
        let before = e.project.clone();
        for v in [json!({"op":"to_beat","beats":[],"every":1}), json!({"op":"to_beat","beats":[1],"every":0}), json!({"op":"group","clips":[first, "nope"]})] {
            assert!(go(&mut e, v).is_err());
            assert_eq!(e.project, before);
        }
        // Beats beyond the clips change nothing.
        go(&mut e, json!({"op":"to_beat","beats":[MAX_TIME],"every":1})).unwrap();
        assert_eq!(e.project, before);
    }

    #[test]
    fn drawn_masks_and_more_keyframes_are_checked() {
        let (mut e, id) = editor();
        let mut set = |v: Value| go(&mut e, json!({"op":"props","clip":id,"patch":v}));
        assert!(set(json!({"mask":"drawn"})).is_err());
        assert!(set(json!({"mask":"drawn","mask_points":[[0, 0], [1, 0]]})).is_err());
        assert!(set(json!({"mask":"drawn","mask_points":vec![[0, 0]; CORNERS + 1]})).is_err());
        assert!(set(json!({"mask":"drawn","mask_points":[[0, 0], [1, 0], [0, 9]]})).is_err());
        set(json!({"mask":"drawn","mask_points":[[0, 0], [1, 0], [0, 1]]})).unwrap();
        for k in KEYFRAMED {
            go(&mut e, json!({"op":"key","clip":id,"prop":k,"at":0,"value":0.5})).unwrap();
            assert_eq!(e.project.clip(&id).unwrap().props_at(0).get(k), 0.5, "{k}");
        }
        assert!(go(&mut e, json!({"op":"key","clip":id,"prop":"contrast","at":0,"value":5})).is_err());
    }

    /// Long runs of edits nobody thought of, some with absurd values. `CC_EDITS=5000` tries more.
    #[test]
    fn random_edits_never_break_a_project() {
        let runs = std::env::var("CC_EDITS").ok().and_then(|n| n.parse().ok()).unwrap_or(60);
        let mut done = 0;
        for seed in 1..=runs as u64 {
            let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut r = move |below: usize| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state % below.max(1) as u64) as usize
            };
            let (mut e, _) = editor();
            let mut log: Vec<String> = vec![];
            for _ in 0..80 {
                let ids: Vec<String> = e.project.tracks.iter().flat_map(|t| &t.clips).map(|c| c.id.clone()).collect();
                let wild = r(12) == 0;
                let time = |r: &mut dyn FnMut(usize) -> usize| match r(if wild { 6 } else { 2 }) {
                    2 => i64::MIN,
                    3 => i64::MAX,
                    4 => -(r(40) as Time) * FLICKS,
                    5 => MAX_TIME,
                    0 => r(400) as Time * FLICKS / 13,
                    _ => r(900) as Time * FLICKS / 30,
                };
                let (a, b, c) = (time(&mut r), time(&mut r), time(&mut r));
                let one = ids.get(r(ids.len())).cloned().unwrap_or_default();
                let some: Vec<_> = ids.iter().filter(|_| r(3) == 0).cloned().collect();
                let track = e.project.tracks[r(e.project.tracks.len())].id.clone();
                let part = r(101) as f64 / 100.0;
                let copy = e.project.clip(&one).cloned();
                let prop = ["x", "scale", "opacity", "volume", "rotation", "mask_size"][r(6)];
                let edit = match r(51) {
                    0 | 1 => json!({"op":"add_media","asset":(["v","a","i"][r(3)]),"at":a,"overlay":r(2)==0}),
                    2 => json!({"op":"add_text","at":a,"style":{"text":"x"}}),
                    3 => json!({"op":"add_captions","items":[{"start":a.min(b),"end":a.max(b),"text":"x"},{"start":c,"end":c.saturating_add(FLICKS),"text":"y"}]}),
                    4 => json!({"op":"add_shape","at":a,"shape":"circle","color":[1,1,1,1]}),
                    5 => json!({"op":"add_layer","at":a}),
                    6 => json!({"op":"group","clips":some}),
                    7 => json!({"op":"ungroup","clips":some}),
                    8 | 9 => json!({"op":"wrap","clips":some}),
                    10 | 11 => json!({"op":"unwrap","clip":one}),
                    12 => json!({"op":"to_beat","beats":(0..r(20)).map(|i| i as Time * FLICKS * 7 / 10).collect::<Vec<_>>(),"every":r(4)}),
                    13 => json!({"op":"follow","clip":one,"points":[[0,part,0.5],[a,0.2,part]]}),
                    14 | 15 => json!({"op":"move","clip":one,"track":if r(2) == 0 { Some(track) } else { None },"start":a}),
                    16 | 17 => json!({"op":"trim","clip":one,"start":if r(2) == 0 { Some(a) } else { None },"end":if r(2) == 0 { Some(b) } else { None }}),
                    18 | 19 => json!({"op":"split","clip":one,"at":a}),
                    20 => json!({"op":"delete","clips":if r(3) == 0 { some } else { vec![one] }}),
                    21 => json!({"op":"duplicate","clip":one}),
                    22 => json!({"op":"props","clip":one,"patch":{"scale":part * 3.0,"fade_in":a,"fade_out":b,"anim_in":"fade"}}),
                    23 | 24 => json!({"op":"speed","clip":one,"speed":([0.1, 0.33, 1.0, 1.7, 8.0, 100.0, 1e300, -1.0][r(if wild { 8 } else { 6 })])}),
                    25 | 26 => json!({"op":"speed_curve","clip":one,"points":if r(3) == 0 { json!([]) } else { json!([[0, 0.2 + part * 3.0], [part.clamp(0.01, 0.99), 2.7], [1, 0.4]]) }}),
                    27 => json!({"op":"beats","clip":one,"beats":[a.min(b), a.max(b)]}),
                    28 => json!({"op":"reverse","clip":one}),
                    29 => json!({"op":"freeze","clip":one,"at":a}),
                    30 => json!({"op":"detach_audio","clip":one}),
                    31 | 32 => json!({"op":"key","clip":one,"prop":prop,"at":a,"value":part}),
                    33 => json!({"op":"remove_key","clip":one,"prop":prop,"at":a}),
                    34 => json!({"op":"ease","clip":one,"at":a,"ease":"hold"}),
                    35 | 36 => json!({"op":"transition","clip":one,"kind":"fade","duration":a}),
                    37 => json!({"op":"track_flags","track":track,"locked":r(5) == 0,"muted":r(2) == 0,"solo":r(3) == 0}),
                    48 => json!({"op":"move_track","track":track,"up":r(2) == 0}),
                    49 => json!({"op":"arrange","clips":[one, ids.get(r(ids.len())).cloned().unwrap_or_default()],"layout":(["side", "stack", "grid", "corners", "x"][r(5)])}),
                    46 => json!({"op":"roll","clip":one,"by":if r(2) == 0 { a } else { a.saturating_neg() }}),
                    47 => json!({"op":"reword","track":track,"find":"X","with":(["", "xx", "İy"][r(3)])}),
                    45 => json!({"op":"slip","clip":one,"from":a}),
                    38 => json!({"op":"fps","fps":([24, 25, 30, 60, 1, 120][r(6)])}),
                    39 => json!({"op":"cut_out","clip":one,"spans":[[a.min(b),a.max(b)]]}),
                    40 => json!({"op":"split_many","clip":one,"times":[a,b,c]}),
                    41 => json!({"op":"replace","clip":one,"asset":(["v","a","i"][r(3)])}),
                    42 => json!({"op":"paste","from":copy,"at":a,"main":r(2)==0}),
                    43 => json!({"op":"move_many","clips":some,"by":if r(2) == 0 { a } else { a.saturating_neg() }}),
                    44 => json!({"op":"marker","at":a}),
                    _ => json!({"op":"delete_track","track":track}),
                };
                log.push(edit.to_string());
                let Ok(edit) = serde_json::from_value::<Edit>(edit) else { continue };
                match r(25) {
                    0 | 1 if !e.is_inside() => drop(e.enter(&ids[r(ids.len().max(1)).min(ids.len().saturating_sub(1))..].first().cloned().unwrap_or_default())),
                    2 if e.is_inside() => drop(e.leave()),
                    _ => {}
                }
                e.whole().validate().unwrap();
                let before = e.project.clone();
                match e.apply(edit, "") {
                    Err(why) => {
                        assert_eq!(e.project, before);
                        let own = ["overlap", "duplicate", "layout", "invalid combined"];
                        assert!(wild || !own.iter().any(|w| why.contains(w)), "{}\nseed {seed}: {why}", log.join("\n"));
                    }
                    Ok(_) if e.project != before => {
                        done += 1;
                        let after = e.project.clone();
                        after.validate().unwrap();
                        let mut end = 0;
                        for c in &after.tracks[0].clips {
                            assert_eq!(c.start, end, "{}\nseed {seed}: a gap", log.join("\n"));
                            end = c.end();
                        }
                        let kept: Project = serde_json::from_str(&serde_json::to_string(&*after).unwrap()).unwrap();
                        assert!(kept == *after, "{}\nseed {seed}: saving changes it", log.join("\n"));
                        assert!(e.undo() && e.project == before && e.redo() && e.project == after, "seed {seed}: undo");
                        if r(9) == 0 {
                            e.undo();
                        }
                    }
                    Ok(_) => {}
                }
            }
        }
        assert!(done > runs * 20, "only {done} edits did something");
    }

    #[test]
    fn combined_clips_are_edited_from_inside() {
        let (mut e, a) = editor();
        let s = FLICKS;
        let b = go(&mut e, json!({"op":"duplicate","clip":a})).unwrap();
        let text = go(&mut e, json!({"op":"add_text","at":2*s,"style":{"text":"x"}})).unwrap();
        let film = go(&mut e, json!({"op":"wrap","clips":[a, text]})).unwrap();
        let before = e.project.clone();
        assert!(e.enter(&b).is_err() && e.enter("no").is_err() && e.leave().is_none());
        // Looking is no change.
        e.enter(&film).unwrap();
        assert!(e.is_inside() && !e.can_undo() && e.project.clip(&a).is_some() && e.project.clip(&b).is_none());
        assert!(e.whole() == before && e.enter(&film).is_err());
        assert_eq!(e.leave(), Some(film.clone()));
        assert!(e.project == before && !e.is_inside());
        // Inside it becomes shorter, and so does the film; the next clip follows.
        e.enter(&film).unwrap();
        go(&mut e, json!({"op":"trim","clip":a,"end":6*s})).unwrap();
        e.add_asset(Asset { id: "new".into(), path: "n".into(), name: "n".into(), kind: AssetKind::Image, duration: 0, width: 10, height: 10, has_audio: false, repeats: false, credit: String::new() });
        assert_eq!(e.whole().clip(&b).unwrap().start, 6 * s);
        assert!(go(&mut e, json!({"op":"fps","fps":25})).is_err() && go(&mut e, json!({"op":"cover","at":0})).is_err());
        assert!(go(&mut e, json!({"op":"wrap","clips":[a, text]})).is_err(), "films inside films");
        assert!(e.undo() && e.whole().clip(&b).unwrap().start == 10 * s && e.redo());
        e.leave();
        assert_eq!((e.project.clip(&film).unwrap().duration, e.project.clip(&b).unwrap().start), (6 * s, 6 * s));
        assert!(e.undo() && e.project.assets.contains_key("new") && e.project.tracks == before.tracks);
        // A part keeps its length as long as there is enough.
        go(&mut e, json!({"op":"trim","clip":film,"start":s,"end":4*s})).unwrap();
        e.enter(&film).unwrap();
        go(&mut e, json!({"op":"trim","clip":a,"end":8*s})).unwrap();
        assert_eq!(e.whole().clip(&film).unwrap().duration, 3 * s);
        go(&mut e, json!({"op":"delete","clips":[text]})).unwrap();
        go(&mut e, json!({"op":"trim","clip":a,"end":2*s})).unwrap();
        assert_eq!(e.whole().clip(&film).unwrap().duration, s);
        go(&mut e, json!({"op":"delete","clips":[a]})).unwrap();
        assert_eq!(e.leave(), None);
        assert!(e.project.clip(&film).is_none() && e.undo() && e.project.clip(&film).is_some());
    }

    #[test]
    fn gaps_inside_a_combined_clip_stay() {
        let (mut e, a) = editor();
        let b = go(&mut e, json!({"op":"duplicate","clip":a})).unwrap();
        let c = go(&mut e, json!({"op":"duplicate","clip":b})).unwrap();
        let film = go(&mut e, json!({"op":"wrap","clips":[a, c]})).unwrap();
        e.enter(&film).unwrap();
        assert!(e.project.tracks[0].clips.is_empty() && e.project.clip(&c).unwrap().start == 20 * FLICKS);
        go(&mut e, json!({"op":"props","clip":a,"patch":{"scale":0.5}})).unwrap();
        assert_eq!(e.project.clip(&c).unwrap().start, 20 * FLICKS);
        e.leave();
        assert_eq!(e.project.clip(&film).unwrap().duration, 30 * FLICKS);
    }
}
