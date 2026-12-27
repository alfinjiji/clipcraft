//! The serialized project: pure data, defaults and validation.
//!
//! Times are integer *flicks* (1/705_600_000 s). Every common video frame and audio
//! sample duration is a whole number of flicks, so edits never accumulate rounding.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FLICKS: i64 = 705_600_000;
pub const VERSION: u32 = 1;
pub const MAX_TRACKS: usize = 64;
pub const MAX_CLIPS: usize = 5_000;
pub const MAX_TIME: i64 = FLICKS * 3600 * 12;

pub type Time = i64;

pub fn seconds(t: Time) -> f64 {
    t as f64 / FLICKS as f64
}
pub fn from_seconds(s: f64) -> Time {
    (s * FLICKS as f64).round() as Time
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    #[serde(default = "black")]
    pub background: [f32; 3],
    /// Shows the main picture again behind itself, filling the canvas and this blurred. 0 = off.
    #[serde(default)]
    pub backdrop: f32,
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
    /// Bottom-most first. `tracks[0]` is always the main track.
    pub tracks: Vec<Track>,
    /// What is read out while recording.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub script: String,
    /// Moments the user wants to find again, in order.
    #[serde(default)]
    pub markers: Vec<Time>,
    /// The moment that stands for the whole film. None: wherever it was last looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<Time>,
}

fn black() -> [f32; 3] {
    [0.0; 3]
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Video,
    Image,
    Audio,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Asset {
    pub id: String,
    pub path: String,
    pub name: String,
    pub kind: AssetKind,
    pub duration: Time,
    pub width: u32,
    pub height: u32,
    pub has_audio: bool,
    /// Begins again whenever it ends, as GIFs do.
    #[serde(default)]
    pub repeats: bool,
    /// Whom to name for it, in the words its library asks for.
    #[serde(default)]
    pub credit: String,
}

impl Asset {
    /// How long it can be shown.
    pub fn lasts(&self) -> Time {
        if self.repeats { MAX_TIME } else { self.duration }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    /// Gapless primary storyline.
    Main,
    Overlay,
    Text,
    Audio,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Track {
    pub id: String,
    pub kind: TrackKind,
    #[serde(default)]
    pub muted: bool,
    /// While any track has this, only those that have it are heard.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub locked: bool,
    /// Holds captions of what is said, which move along when pauses or words are cut out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub captions: bool,
    #[serde(default)]
    pub clips: Vec<Clip>,
}

impl Track {
    pub fn new(kind: TrackKind) -> Self {
        Track { id: new_id(), kind, muted: false, solo: false, hidden: false, locked: false, captions: false, clips: vec![] }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Content {
    Media {
        asset: String,
        #[serde(default)]
        source_in: Time,
        #[serde(default = "one")]
        speed: f64,
        /// Speed ramp: `[position in the clip 0..1, speed]`, joined by straight lines.
        /// Empty means constant; otherwise `speed` is 1.
        #[serde(default)]
        curve: Vec<[f64; 2]>,
        #[serde(default)]
        reversed: bool,
        /// Shows the single frame at `source_in` for the whole clip.
        #[serde(default)]
        frozen: bool,
    },
    Text(TextStyle),
    Shape {
        shape: String,
        color: [f32; 4],
    },
    /// Changes everything beneath it: its looks, effects and blur apply to the film so far.
    /// Its place, size and turn move the mask, not the picture.
    Layer,
    /// Clips joined into one, on tracks of their own that begin at 0. `from` is where in them
    /// this clip begins. They hold no such clips themselves.
    Film {
        tracks: Vec<Track>,
        #[serde(default)]
        from: Time,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TextStyle {
    pub text: String,
    pub font: String,
    /// Fraction of the canvas' short edge.
    pub size: f32,
    pub color: [f32; 4],
    pub bold: bool,
    pub italic: bool,
    pub align: String,
    pub outline: f32,
    pub outline_color: [f32; 4],
    pub shadow: f32,
    pub background: [f32; 4],
    /// Extra room between letters, in letter heights.
    pub spacing: f32,
    /// Distance between lines, in letter heights.
    pub leading: f32,
    /// How the words appear over time.
    pub reveal: String,
    /// The part of the clip in which they do.
    pub reveal_by: f32,
    /// The colour at the foot of the text; transparent leaves it plain.
    pub color2: [f32; 4],
    pub glow: f32,
    pub glow_color: [f32; 4],
    /// Bends the line into an arc: 1 is a half circle upwards, -1 downwards.
    pub bend: f32,
    /// The word being said, for "highlight".
    pub reveal_color: [f32; 4],
    /// The colour of what stands between two stars, `*like this*`; transparent leaves stars alone.
    pub accent: [f32; 4],
}

impl TextStyle {
    /// The text without the stars, and which bytes of it stood between them.
    pub fn marked(&self) -> (String, Vec<std::ops::Range<usize>>) {
        if self.accent[3] <= 0.0 {
            return (self.text.clone(), vec![]);
        }
        let parts: Vec<&str> = self.text.split('*').collect();
        let (mut text, mut marked) = (String::new(), vec![]);
        for (i, t) in parts.iter().enumerate() {
            let from = text.len();
            // A star without another is a star.
            let open = i % 2 == 1;
            if open && i + 1 == parts.len() {
                text.push('*');
            }
            text.push_str(t);
            if open && i + 1 < parts.len() && !t.is_empty() {
                marked.push(from..text.len());
            }
        }
        (text, marked)
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            text: "Your text".into(),
            font: "Roboto".into(),
            size: 0.1,
            color: [1.0; 4],
            bold: true,
            italic: false,
            align: "center".into(),
            outline: 0.0,
            outline_color: [0.0, 0.0, 0.0, 1.0],
            shadow: 0.0,
            background: [0.0; 4],
            spacing: 0.0,
            leading: 1.2,
            reveal: "none".into(),
            reveal_by: 1.0,
            reveal_color: [0.84, 0.93, 0.31, 1.0],
            color2: [0.0; 4],
            glow: 0.0,
            glow_color: [0.35, 0.6, 1.0, 1.0],
            bend: 0.0,
            accent: [0.0; 4],
        }
    }
}

/// Everything the inspector can change. Kept flat so a partial JSON object can patch it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Props {
    /// Offset of the clip centre from the canvas centre, in canvas widths/heights.
    pub x: f32,
    pub y: f32,
    /// Added to x and y, so that something following an object can sit beside it.
    pub shift_x: f32,
    pub shift_y: f32,
    pub scale: f32,
    /// Degrees, clockwise.
    pub rotation: f32,
    /// Degrees by which the picture leans in space: sideways, and backwards.
    pub tilt_x: f32,
    pub tilt_y: f32,
    /// Where the picture's corners are pinned, from its centre, 1 being its edge: top left,
    /// top right, bottom right, bottom left. Empty leaves them.
    pub pin: Vec<[f32; 2]>,
    pub opacity: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    /// Fill the canvas instead of fitting inside it.
    pub fill: bool,
    /// Left, top, right, bottom fractions removed.
    pub crop: [f32; 4],
    pub blend: String,
    /// How round the corners are; 1 makes the short side a half circle.
    pub round: f32,
    /// A line around whatever can be seen of the picture, and its colour.
    pub outline: f32,
    pub outline_color: [f32; 3],
    /// A soft shadow beneath it.
    pub shade: f32,
    /// Blurs movement like a camera whose shutter is open for this part of a frame.
    pub motion_blur: f32,

    pub volume: f32,
    /// Only on the left at -1, only on the right at 1.
    pub pan: f32,
    /// Removes steady background noise from speech.
    pub denoise: bool,
    /// What is left of the sound, one of `KEEPS`.
    pub keep: String,
    /// Reshapes faces: slimmer, bigger eyes, smaller nose, shorter chin, smile; 0 leaves them.
    pub face: [f32; 5],
    /// Reshapes a body: slimmer waist, legs and arms, wider shoulders, smaller head, longer legs.
    pub body: [f32; 6],
    /// Lipstick, blush, eye shadow and whiter teeth, 0..1 each.
    pub makeup: [f32; 4],
    /// Colours of the first three.
    pub makeup_colors: [[f32; 3]; 3],
    /// Bass, middle and treble: 1 is much louder, -1 much quieter.
    pub eq: [f32; 3],
    /// Changes how the sound is heard; one of `VOICES`.
    pub voice: String,
    /// Keeps voices natural when the speed changes.
    pub keep_pitch: bool,
    pub fade_in: Time,
    pub fade_out: Time,

    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    pub tint: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub vignette: f32,
    pub grain: f32,
    pub sharpen: f32,
    /// Evens out skin.
    pub smooth: f32,
    /// Hue, saturation and lightness of the reds, yellows, greens, cyans, blues and magentas.
    pub mixer: [[f32; 3]; 6],
    /// Brightness that 0, 1/4, 1/2, 3/4 and 1 become, for all light, red, green and blue.
    pub curves: [[f32; 5]; 4],
    /// Shadows, middle and highlights: towards which colour, right being red and down between
    /// yellow and green, and how much lighter.
    pub wheels: [[f32; 3]; 3],
    pub filter: String,
    pub filter_amount: f32,
    /// A look from a file, by id; empty is none.
    pub lut: String,
    pub lut_amount: f32,

    pub effect: String,
    pub effect_amount: f32,
    pub blur: f32,

    pub mask: String,
    pub mask_size: f32,
    pub mask_feather: f32,
    pub mask_invert: bool,
    /// From the picture's centre, 1 being its edge.
    pub mask_x: f32,
    pub mask_y: f32,
    /// Degrees, clockwise.
    pub mask_rotation: f32,
    /// Corners of the mask "drawn", from the picture's centre, 1 being its edge.
    pub mask_points: Vec<[f32; 2]>,
    /// Works out pictures between those of a video, so that slow motion is smooth.
    pub flowing: bool,

    /// Leaves only the people in the picture.
    pub cutout: bool,
    /// Blurs all but the people, like a camera with a wide lens.
    pub portrait: f32,
    /// What was painted over to be taken out of the picture.
    pub erase: Vec<Stroke>,
    /// The moment of the file at which that was painted, and whether the thing moves.
    pub erase_at: Time,
    pub erase_moves: bool,
    /// How strongly to smooth the camera, 0 = off.
    pub stabilise: f32,

    pub chroma: bool,
    pub chroma_color: [f32; 3],
    pub chroma_range: f32,
    /// How gently what stays ends.
    pub chroma_soft: f32,
    /// How much green or blue light is taken off what stays.
    pub chroma_spill: f32,

    pub anim_in: String,
    pub anim_in_time: Time,
    pub anim_out: String,
    pub anim_out_time: Time,
    /// Movement that repeats for as long as the clip lasts.
    pub anim_loop: String,
}

impl Default for Props {
    fn default() -> Self {
        Props {
            x: 0.0,
            y: 0.0,
            shift_x: 0.0,
            shift_y: 0.0,
            scale: 1.0,
            rotation: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            pin: vec![],
            opacity: 1.0,
            flip_h: false,
            flip_v: false,
            fill: false,
            crop: [0.0; 4],
            blend: "normal".into(),
            round: 0.0,
            outline: 0.0,
            outline_color: [1.0; 3],
            shade: 0.0,
            motion_blur: 0.0,
            volume: 1.0,
            pan: 0.0,
            denoise: false,
            keep: "all".into(),
            face: [0.0; 5],
            body: [0.0; 6],
            makeup: [0.0; 4],
            makeup_colors: [[0.72, 0.1, 0.2], [0.95, 0.45, 0.45], [0.45, 0.3, 0.5]],
            eq: [0.0; 3],
            voice: "none".into(),
            keep_pitch: true,
            fade_in: 0,
            fade_out: 0,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            temperature: 0.0,
            tint: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            vignette: 0.0,
            grain: 0.0,
            sharpen: 0.0,
            smooth: 0.0,
            mixer: [[0.0; 3]; 6],
            curves: [STRAIGHT; 4],
            wheels: [[0.0; 3]; 3],
            filter: "none".into(),
            filter_amount: 1.0,
            lut: String::new(),
            lut_amount: 1.0,
            effect: "none".into(),
            effect_amount: 0.5,
            blur: 0.0,
            mask: "none".into(),
            mask_size: 0.5,
            mask_feather: 0.05,
            mask_invert: false,
            mask_x: 0.0,
            mask_y: 0.0,
            mask_rotation: 0.0,
            mask_points: vec![],
            flowing: false,
            cutout: false,
            portrait: 0.0,
            erase: vec![],
            erase_at: 0,
            erase_moves: false,
            stabilise: 0.0,
            chroma: false,
            chroma_color: [0.0, 1.0, 0.0],
            chroma_range: 0.3,
            chroma_soft: 0.0,
            chroma_spill: 1.0,
            anim_in: "none".into(),
            anim_in_time: FLICKS / 2,
            anim_out: "none".into(),
            anim_out_time: FLICKS / 2,
            anim_loop: "none".into(),
        }
    }
}

/// A line painted over something in a picture.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stroke {
    /// Its width in picture heights.
    pub size: f32,
    /// In the picture as it is in the file, from its centre, 1 being its edge.
    pub points: Vec<[f32; 2]>,
}
/// Lines that can be painted, and places in each.
pub const STROKES: usize = 40;
pub const STROKE_POINTS: usize = 400;

/// Colour curves that change nothing.
pub const STRAIGHT: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

pub const BLENDS: &[&str] =
    &["normal", "multiply", "screen", "overlay", "add", "darken", "lighten", "difference",
    "soft_light", "hard_light", "dodge", "burn", "exclusion", "subtract",
    // Not mixtures: what is beneath stays only inside, or only outside.
    "inside", "outside"];
pub const FILTERS: &[&str] = &[
    "none", "ember", "glacier", "noir", "meadow", "dusk", "faded", "punch", "sepia",
    "mint", "rose", "amber", "cobalt", "matte", "chrome", "velvet", "bleach",
];
pub const EFFECTS: &[&str] = &[
    "none", "pixelate", "rgb_split", "wave", "mirror", "scanlines", "posterize", "invert", "edges",
    "shake", "pulse", "strobe", "glow", "zoom_blur", "fisheye", "kaleidoscope", "glitch", "old_film",
    "duotone", "dots", "magnify", "hexagons", "light_leak", "video_tape", "snow", "swirl", "ripples",
    "split_four", "neon_lines", "soft_focus", "paper", "bokeh", "sun_rays", "rain", "fireflies", "frame", "heat", "comic",
];
pub const TRANSITIONS: &[&str] = &[
    "dissolve", "fade_black", "fade_white", "slide_left", "slide_up", "push", "wipe", "iris",
    "zoom", "spin", "slide_right", "slide_down", "wipe_down", "blinds", "clock", "pixelate", "ripple",
    "squares", "heart", "diagonal", "doors", "flash", "stripes", "melt", "whip", "glitch",
    "burn", "page", "film_roll", "star", "light", "squeeze", "shutter", "mosaic_flip",
];
pub const MASKS: &[&str] = &["none", "circle", "rectangle", "split", "heart", "star", "drawn"];
/// Corners a drawn mask can have.
pub const CORNERS: usize = 32;
pub const ANIMS: &[&str] =
    &["none", "fade", "slide_left", "slide_right", "slide_up", "slide_down", "zoom", "pop", "spin", "drop", "flip", "turn", "flicker"];
pub const LOOPS: &[&str] = &["none", "breathe", "bounce", "float", "wiggle", "swing", "spin", "heartbeat", "lean", "flicker"];
pub const SHAPES: &[&str] = &[
    "circle", "square", "triangle", "star", "heart", "arrow", "bubble", "burst", "ring", "line",
    "check", "cross",
];
/// Stickers that move by themselves, over and over.
pub const MOVING: &[&str] = &[
    "beating_heart", "sparkles", "confetti", "flame", "rays", "pointer", "talking", "orbit", "loading", "sound_waves",
    "rain", "blinking_arrow", "hearts_rising", "drawn_circle", "drawn_check", "bell",
];
/// Everything, or only voices, or all but voices.
pub const KEEPS: &[&str] = &["all", "voice", "music"];
pub const VOICES: &[&str] = &[
    "none", "clear", "deep", "high", "giant", "tiny", "robot", "alien", "telephone", "megaphone", "underwater", "choir", "hall", "echo",
];
pub const REVEALS: &[&str] = &["none", "typewriter", "words", "highlight", "rise", "drop", "appear", "gather"];
pub const KEYFRAMED: &[&str] = &[
    "x", "y", "scale", "rotation", "tilt_x", "tilt_y", "opacity", "volume", "blur", "mask_x", "mask_y", "mask_size", "mask_rotation",
    "brightness", "contrast", "saturation", "temperature", "filter_amount", "effect_amount", "round", "outline", "shade", "pan",
];

/// Nearly on edge.
pub const MOST_TILT: f32 = 80.0;

impl Props {
    pub fn validate(&self) -> Result<(), String> {
        let ranges = [
            ("x", self.x, -10.0, 10.0),
            ("y", self.y, -10.0, 10.0),
            ("shift", self.shift_x, -2.0, 2.0),
            ("shift", self.shift_y, -2.0, 2.0),
            ("scale", self.scale, 0.01, 20.0),
            ("rotation", self.rotation, -36000.0, 36000.0),
            ("tilt", self.tilt_x, -MOST_TILT, MOST_TILT),
            ("tilt", self.tilt_y, -MOST_TILT, MOST_TILT),
            ("portrait", self.portrait, 0.0, 1.0),
            ("opacity", self.opacity, 0.0, 1.0),
            ("volume", self.volume, 0.0, 4.0),
            ("balance", self.pan, -1.0, 1.0),
            ("corners", self.round, 0.0, 1.0),
            ("outline", self.outline, 0.0, 1.0),
            ("shadow", self.shade, 0.0, 1.0),
            ("motion blur", self.motion_blur, 0.0, 1.0),
            ("brightness", self.brightness, -1.0, 1.0),
            ("contrast", self.contrast, -1.0, 1.0),
            ("saturation", self.saturation, -1.0, 1.0),
            ("temperature", self.temperature, -1.0, 1.0),
            ("tint", self.tint, -1.0, 1.0),
            ("highlights", self.highlights, -1.0, 1.0),
            ("shadows", self.shadows, -1.0, 1.0),
            ("vignette", self.vignette, 0.0, 1.0),
            ("grain", self.grain, 0.0, 1.0),
            ("sharpen", self.sharpen, 0.0, 1.0),
            ("smooth", self.smooth, 0.0, 1.0),
            ("filter_amount", self.filter_amount, 0.0, 1.0),
            ("look strength", self.lut_amount, 0.0, 1.0),
            ("effect_amount", self.effect_amount, 0.0, 1.0),
            ("blur", self.blur, 0.0, 1.0),
            ("mask_size", self.mask_size, 0.0, 2.0),
            ("mask_feather", self.mask_feather, 0.0, 1.0),
            ("mask position", self.mask_x, -1.0, 1.0),
            ("mask position", self.mask_y, -1.0, 1.0),
            ("mask_rotation", self.mask_rotation, -360.0, 360.0),
            ("stabilise", self.stabilise, 0.0, 1.0),
            ("chroma_range", self.chroma_range, 0.0, 1.0),
            ("soft edge", self.chroma_soft, 0.0, 1.0),
            ("colour spill", self.chroma_spill, 0.0, 1.0),
        ];
        for (name, v, lo, hi) in ranges {
            check(name, v, lo, hi)?;
        }
        for c in self.crop.iter().chain(&self.chroma_color).chain(&self.outline_color) {
            check("crop/colour", *c, 0.0, 1.0)?;
        }
        for v in self.wheels.iter().flatten() {
            check("colour wheel", *v, -1.0, 1.0)?;
        }
        for v in self.mixer.iter().flatten() {
            check("colour mixer", *v, -1.0, 1.0)?;
        }
        for v in self.face {
            check("face", v, -1.0, 1.0)?;
        }
        for v in self.body {
            check("body", v, -1.0, 1.0)?;
        }
        for v in self.makeup.iter().chain(self.makeup_colors.iter().flatten()) {
            check("make-up", *v, 0.0, 1.0)?;
        }
        for v in self.eq {
            check("equaliser", v, -1.0, 1.0)?;
        }
        if !self.lut.is_empty() && !valid_id(&self.lut) {
            return Err("unknown look".into());
        }
        for v in self.curves.iter().flatten() {
            check("colour curve", *v, 0.0, 1.0)?;
        }
        if self.mask_points.len() > CORNERS || (self.mask == "drawn" && self.mask_points.len() < 3) {
            return Err(format!("a drawn mask needs 3 to {CORNERS} corners"));
        }
        for v in self.mask_points.iter().flatten() {
            check("mask corner", *v, -2.0, 2.0)?;
        }
        for v in self.pin.iter().flatten() {
            check("corner", *v, -20.0, 20.0)?;
        }
        if !self.pin.is_empty() && !crate::plane::can_pin(&self.pin) {
            return Err("those four corners do not make a picture".into());
        }
        if self.erase.len() > STROKES || self.erase.iter().any(|s| !(1..=STROKE_POINTS).contains(&s.points.len())) {
            return Err("too much is painted over".into());
        }
        for s in &self.erase {
            check("brush", s.size, 0.002, 1.0)?;
            s.points.iter().flatten().try_for_each(|v| check("painted place", *v, -1.5, 1.5))?;
        }
        if !(0..=MAX_TIME).contains(&self.erase_at) {
            return Err("time out of range".into());
        }
        if self.crop[0] + self.crop[2] > 0.98 || self.crop[1] + self.crop[3] > 0.98 {
            return Err("crop leaves nothing visible".into());
        }
        for t in [self.fade_in, self.fade_out, self.anim_in_time, self.anim_out_time] {
            if !(0..=MAX_TIME).contains(&t) {
                return Err("time out of range".into());
            }
        }
        for (name, v, set) in [
            ("blend", &self.blend, BLENDS),
            ("filter", &self.filter, FILTERS),
            ("effect", &self.effect, EFFECTS),
            ("mask", &self.mask, MASKS),
            ("voice", &self.voice, VOICES),
            ("part of the sound", &self.keep, KEEPS),
            ("animation", &self.anim_in, ANIMS),
            ("animation", &self.anim_out, ANIMS),
            ("animation", &self.anim_loop, LOOPS),
        ] {
            if !set.contains(&v.as_str()) {
                return Err(format!("unknown {name} \"{v}\""));
            }
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> f32 {
        match name {
            "x" => self.x,
            "y" => self.y,
            "scale" => self.scale,
            "rotation" => self.rotation,
            "tilt_x" => self.tilt_x,
            "tilt_y" => self.tilt_y,
            "opacity" => self.opacity,
            "volume" => self.volume,
            "pan" => self.pan,
            "round" => self.round,
            "outline" => self.outline,
            "shade" => self.shade,
            "blur" => self.blur,
            "mask_x" => self.mask_x,
            "mask_y" => self.mask_y,
            "mask_size" => self.mask_size,
            "mask_rotation" => self.mask_rotation,
            "brightness" => self.brightness,
            "contrast" => self.contrast,
            "saturation" => self.saturation,
            "temperature" => self.temperature,
            "filter_amount" => self.filter_amount,
            "effect_amount" => self.effect_amount,
            _ => 0.0,
        }
    }
    pub fn set(&mut self, name: &str, v: f32) {
        match name {
            "x" => self.x = v,
            "y" => self.y = v,
            "scale" => self.scale = v,
            "rotation" => self.rotation = v,
            "tilt_x" => self.tilt_x = v,
            "tilt_y" => self.tilt_y = v,
            "opacity" => self.opacity = v,
            "volume" => self.volume = v,
            "pan" => self.pan = v,
            "round" => self.round = v,
            "outline" => self.outline = v,
            "shade" => self.shade = v,
            "blur" => self.blur = v,
            "mask_x" => self.mask_x = v,
            "mask_y" => self.mask_y = v,
            "mask_size" => self.mask_size = v,
            "mask_rotation" => self.mask_rotation = v,
            "brightness" => self.brightness = v,
            "contrast" => self.contrast = v,
            "saturation" => self.saturation = v,
            "temperature" => self.temperature = v,
            "filter_amount" => self.filter_amount = v,
            "effect_amount" => self.effect_amount = v,
            _ => {}
        }
    }
}

fn check(name: &str, v: f32, lo: f32, hi: f32) -> Result<(), String> {
    // Written so NaN fails.
    if v >= lo && v <= hi { Ok(()) } else { Err(format!("{name} must be between {lo} and {hi}")) }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Key {
    /// Relative to the clip start.
    pub t: Time,
    pub v: f32,
    /// How the value moves on to the next keyframe.
    #[serde(default, skip_serializing_if = "Ease::is_smooth")]
    pub ease: Ease,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    #[default]
    Smooth,
    Steady,
    /// Starts slowly.
    Speeding,
    /// Ends slowly.
    Slowing,
    /// Stays, then jumps.
    Hold,
    /// Drawn by hand: a Bézier curve from (0, 0) to (1, 1) with these two handles, x and y
    /// each. It may shoot past the ends.
    Own([f32; 4]),
}

impl Ease {
    fn is_smooth(&self) -> bool {
        *self == Ease::Smooth
    }
    fn at(self, f: f32) -> f32 {
        match self {
            Ease::Smooth => f * f * (3.0 - 2.0 * f),
            Ease::Steady => f,
            Ease::Speeding => f * f,
            Ease::Slowing => f * (2.0 - f),
            Ease::Hold => 0.0,
            Ease::Own([x1, y1, x2, y2]) => {
                let on = |a: f32, b: f32, t: f32| {
                    let u = 1.0 - t;
                    3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
                };
                // Time only moves forwards along the curve, so halving finds the place.
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..18 {
                    let mid = (lo + hi) / 2.0;
                    if on(x1, x2, mid) < f { lo = mid } else { hi = mid }
                }
                on(y1, y2, (lo + hi) / 2.0)
            }
        }
    }
    fn validate(self) -> Result<(), String> {
        if let Ease::Own([x1, y1, x2, y2]) = self {
            for x in [x1, x2] {
                check("curve", x, 0.0, 1.0)?;
            }
            for y in [y1, y2] {
                check("curve", y, -1.0, 2.0)?;
            }
        }
        Ok(())
    }
}

/// Keeps a value that shot past its keyframe where it still means something.
fn within(name: &str, v: f32) -> f32 {
    let (lo, hi) = match name {
        "x" | "y" => (-10.0, 10.0),
        "scale" => (0.01, 20.0),
        "rotation" => (-36000.0, 36000.0),
        "mask_rotation" => (-360.0, 360.0),
        "tilt_x" | "tilt_y" => (-MOST_TILT, MOST_TILT),
        "volume" => (0.0, 4.0),
        "mask_size" => (0.0, 2.0),
        "pan" | "mask_x" | "mask_y" | "brightness" | "contrast" | "saturation" | "temperature" => (-1.0, 1.0),
        _ => (0.0, 1.0),
    };
    v.clamp(lo, hi)
}

impl Key {
    pub fn new(t: Time, v: f32) -> Key {
        Key { t, v, ease: Ease::Smooth }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Transition {
    pub kind: String,
    pub duration: Time,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Clip {
    pub id: String,
    pub start: Time,
    pub duration: Time,
    pub content: Content,
    #[serde(default)]
    pub props: Props,
    #[serde(default)]
    pub keys: BTreeMap<String, Vec<Key>>,
    /// Transition from the clip that ends exactly where this one starts.
    #[serde(default)]
    pub transition: Option<Transition>,
    /// Beat markers in source time, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<Time>,
    /// The cameras this moment was filmed with, or the takes of a sound, if there are several. The
    /// clip shows one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub angles: Vec<Angle>,
    /// Clips with the same one are selected and moved together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The length and the source used when the speed was last changed, so that rounding to whole
    /// frames does not add up over changes. Says nothing once the clip is another length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<[Time; 2]>,
}

/// One of several cameras. The same moment has the same source time less `shift` in all.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Angle {
    pub asset: String,
    pub shift: Time,
}
/// Cameras one moment can have.
pub const ANGLES: usize = 9;

/// Multiplier at `x`; the ends extend outwards unchanged.
pub fn curve_at(curve: &[[f64; 2]], x: f64) -> f64 {
    let (Some(first), Some(last)) = (curve.first(), curve.last()) else { return 1.0 };
    if x <= first[0] {
        return first[1];
    }
    for w in curve.windows(2) {
        if x < w[1][0] {
            return w[0][1] + (w[1][1] - w[0][1]) * (x - w[0][0]) / (w[1][0] - w[0][0]);
        }
    }
    last[1]
}

/// Integral of the multiplier from 0 to `x`, which may lie outside 0..1.
pub fn curve_area(curve: &[[f64; 2]], x: f64) -> f64 {
    let (Some(first), Some(last)) = (curve.first(), curve.last()) else { return x };
    if x <= 0.0 {
        return x * first[1];
    }
    let mut sum = 0.0;
    for w in curve.windows(2) {
        if x <= w[0][0] {
            break;
        }
        let end = x.min(w[1][0]);
        sum += (end - w[0][0]) * (w[0][1] + curve_at(w, end)) / 2.0;
    }
    sum + (x - 1.0).max(0.0) * last[1]
}

/// The part of a ramp between `a` and `b`, which may reach outside 0..1.
pub fn curve_window(curve: &[[f64; 2]], a: f64, b: f64) -> Vec<[f64; 2]> {
    if curve.is_empty() {
        return vec![];
    }
    let mut out = vec![[0.0, curve_at(curve, a)]];
    for p in curve {
        let x = (p[0] - a) / (b - a);
        if x > 1e-6 && x < 1.0 - 1e-6 {
            out.push([x, p[1]]);
        }
    }
    out.push([1.0, curve_at(curve, b)]);
    // Points on a straight line add nothing; dropping them stops growth over many trims.
    let mut i = 1;
    while i + 1 < out.len() {
        if (curve_at(&[out[i - 1], out[i + 1]], out[i][0]) - out[i][1]).abs() < 1e-6 {
            out.remove(i);
        } else {
            i += 1;
        }
    }
    out
}

fn one() -> f64 {
    1.0
}

impl Clip {
    pub fn end(&self) -> Time {
        self.start + self.duration
    }

    /// Source time for timeline time `t`. May lie outside the clip during transitions.
    pub fn source_time(&self, t: Time) -> Time {
        match &self.content {
            Content::Film { from, .. } => from + t - self.start,
            Content::Media { source_in, frozen: true, .. } => *source_in,
            Content::Media { source_in, reversed, .. } => {
                let offset = self.source_offset(t - self.start);
                let offset = if *reversed { self.source_offset(self.duration) - offset } else { offset };
                source_in + offset.round() as Time
            }
            _ => 0,
        }
    }

    /// The moment of the file that is on screen at `t`.
    pub fn shown_time(&self, t: Time, frame: Time, a: &Asset) -> Time {
        // The end of the range is exclusive when playing backwards.
        let back = matches!(self.content, Content::Media { reversed: true, frozen: false, .. }) as Time * frame / 2;
        let at = self.source_time(t) - back;
        if a.repeats { at.rem_euclid(a.duration.max(1)) } else { at.clamp(0, (a.duration - 1).max(0)) }
    }

    /// How much source plays in the first `rel` of the clip. Continues outside it.
    pub fn source_offset(&self, rel: Time) -> f64 {
        match &self.content {
            Content::Media { speed, curve, .. } if curve.is_empty() => rel as f64 * speed,
            Content::Media { speed, curve, .. } => {
                let d = self.duration as f64;
                d * speed * curve_area(curve, rel as f64 / d)
            }
            _ => 0.0,
        }
    }

    /// Source seconds per second at `rel`.
    pub fn rate_at(&self, rel: Time) -> f64 {
        match &self.content {
            Content::Media { speed, curve, .. } => speed * curve_at(curve, rel as f64 / self.duration as f64),
            _ => 1.0,
        }
    }

    /// Props with keyframes applied at timeline time `t`.
    pub fn props_at(&self, t: Time) -> Props {
        let mut p = self.props.clone();
        for (name, keys) in &self.keys {
            if let Some(v) = sample_keys(keys, t - self.start) {
                p.set(name, within(name, v));
            }
        }
        p
    }

    /// How loud the left and the right are at `t`.
    pub fn balance_at(&self, t: Time) -> [f32; 2] {
        let pan = self.keys.get("pan").and_then(|k| sample_keys(k, t - self.start)).map_or(self.props.pan, |v| within("pan", v));
        [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)]
    }

    /// Gain including keyframes and fades.
    pub fn gain_at(&self, t: Time) -> f32 {
        let rel = t - self.start;
        if rel < 0 || rel >= self.duration {
            return 0.0;
        }
        let mut g = self
            .keys
            .get("volume")
            .and_then(|k| sample_keys(k, rel))
            .map(|v| within("volume", v))
            .unwrap_or(self.props.volume);
        if rel < self.props.fade_in {
            g *= rel as f32 / self.props.fade_in as f32;
        }
        let left = self.duration - rel;
        if left < self.props.fade_out {
            g *= left as f32 / self.props.fade_out as f32;
        }
        g
    }
}

pub fn sample_keys(keys: &[Key], t: Time) -> Option<f32> {
    let first = keys.first()?;
    if t <= first.t {
        return Some(first.v);
    }
    for w in keys.windows(2) {
        if t < w[1].t {
            let f = (t - w[0].t) as f32 / (w[1].t - w[0].t) as f32;
            return Some(w[0].v + (w[1].v - w[0].v) * w[0].ease.at(f));
        }
    }
    keys.last().map(|k| k.v)
}

/// Whether the sound of a track among `tracks` plays.
pub fn is_heard(tracks: &[Track], track: &Track) -> bool {
    !track.muted && (track.solo || !tracks.iter().any(|t| t.solo))
}

impl Project {
    pub fn new(name: &str, width: u32, height: u32, fps: u32) -> Self {
        Project {
            script: String::new(),
            version: VERSION,
            id: new_id(),
            name: name.into(),
            width,
            height,
            fps_num: fps,
            fps_den: 1,
            background: black(),
            backdrop: 0.0,
            assets: BTreeMap::new(),
            tracks: vec![Track::new(TrackKind::Main)],
            markers: vec![],
            cover: None,
        }
    }

    pub fn frame(&self) -> Time {
        FLICKS * self.fps_den as i64 / self.fps_num as i64
    }
    /// Nearest frame boundary. Times nobody can mean stay outside any film, but add up safely.
    pub fn snap(&self, t: Time) -> Time {
        let (t, f) = (t.clamp(-MAX_TIME * 4, MAX_TIME * 4), self.frame());
        (t + f / 2).div_euclid(f) * f
    }
    /// All clips, also those joined into one, each with whether it can be seen and heard.
    pub fn every_clip(&self) -> impl Iterator<Item = (&Clip, bool, bool)> {
        self.tracks.iter().flat_map(|t| {
            let (seen, heard) = (!t.hidden && t.kind != TrackKind::Audio, is_heard(&self.tracks, t));
            t.clips.iter().flat_map(move |c| {
                let inner: &[Track] = if let Content::Film { tracks, .. } = &c.content { tracks } else { &[] };
                let inner = inner.iter().flat_map(move |t| t.clips.iter().map(move |c| (c, seen && !t.hidden && t.kind != TrackKind::Audio, heard && is_heard(inner, t))));
                std::iter::once((c, seen, heard)).chain(inner)
            })
        })
    }
    pub fn duration(&self) -> Time {
        self.tracks.iter().flat_map(|t| &t.clips).map(Clip::end).max().unwrap_or(0)
    }
    pub fn find(&self, id: &str) -> Option<(usize, usize)> {
        self.tracks
            .iter()
            .enumerate()
            .find_map(|(ti, t)| t.clips.iter().position(|c| c.id == id).map(|ci| (ti, ci)))
    }
    pub fn clip(&self, id: &str) -> Option<&Clip> {
        self.find(id).map(|(t, c)| &self.tracks[t].clips[c])
    }

    /// Checks everything a project file could get wrong before the engine trusts it.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!("project version {} is not supported", self.version));
        }
        if self.name.len() > 200 {
            return Err("project name is too long".into());
        }
        if !valid_id(&self.id) {
            return Err("invalid project id".into());
        }
        for d in [self.width, self.height] {
            if !(16..=4096).contains(&d) || d % 2 != 0 {
                return Err("canvas sides must be even and between 16 and 4096".into());
            }
        }
        if self.fps_den == 0
            || !(1..=1001).contains(&self.fps_den)
            || self.fps_num == 0
            || self.fps_num as f64 / self.fps_den as f64 > 120.0
            || (self.fps_num as f64 / self.fps_den as f64) < 1.0
        {
            return Err("unsupported frame rate".into());
        }
        for c in self.background {
            check("background", c, 0.0, 1.0)?;
        }
        check("backdrop", self.backdrop, 0.0, 1.0)?;
        let m = &self.markers;
        if m.len() > 1_000 || m.windows(2).any(|w| w[1] <= w[0]) || m.iter().any(|t| !(0..=MAX_TIME).contains(t)) {
            return Err("invalid markers".into());
        }
        if self.script.len() > 100_000 {
            return Err("the script is too long".into());
        }
        if self.cover.is_some_and(|t| !(0..=MAX_TIME).contains(&t)) {
            return Err("invalid cover".into());
        }
        if self.tracks.first().map(|t| t.kind) != Some(TrackKind::Main)
            || self.tracks.iter().skip(1).any(|t| t.kind == TrackKind::Main)
            || self.tracks.len() > MAX_TRACKS
        {
            return Err("invalid track layout".into());
        }
        if self.every_clip().count() > MAX_CLIPS {
            return Err("too many clips".into());
        }
        let mut ids = std::collections::HashSet::new();
        self.validate_tracks(&self.tracks, &mut ids)?;
        for c in self.tracks.iter().flat_map(|t| &t.clips) {
            let Content::Film { tracks, from } = &c.content else { continue };
            let end = tracks.iter().flat_map(|t| &t.clips).map(Clip::end).max().unwrap_or(0);
            if tracks.is_empty() || tracks.len() > MAX_TRACKS || !(0..=MAX_TIME).contains(from) || from + c.duration > end {
                return Err("invalid combined clips".into());
            }
            if tracks.iter().flat_map(|t| &t.clips).any(|c| matches!(c.content, Content::Film { .. })) {
                return Err("combined clips cannot hold others; take those apart first".into());
            }
            self.validate_tracks(tracks, &mut ids)?;
        }
        Ok(())
    }

    fn validate_tracks<'a>(&self, tracks: &'a [Track], ids: &mut std::collections::HashSet<&'a String>) -> Result<(), String> {
        for t in tracks {
            let mut end = 0;
            for c in &t.clips {
                if !ids.insert(&c.id) {
                    return Err("duplicate clip id".into());
                }
                if c.start > MAX_TIME || c.duration > MAX_TIME {
                    return Err("a film cannot be longer than 12 hours".into());
                }
                if c.start < end || c.duration < self.frame() {
                    return Err("clips overlap or have an invalid time".into());
                }
                end = c.end();
                self.validate_clip(c)?;
            }
        }
        Ok(())
    }

    pub fn validate_clip(&self, c: &Clip) -> Result<(), String> {
        c.props.validate()?;
        match &c.content {
            Content::Media { asset, source_in, speed, curve, .. } => {
                if !self.assets.contains_key(asset) {
                    return Err("clip refers to unknown media".into());
                }
                if !(0.1..=10.0).contains(speed) || !(0..=MAX_TIME).contains(source_in) {
                    return Err("speed must be between 0.1x and 10x".into());
                }
                let ends = curve.first().zip(curve.last()).is_none_or(|(a, b)| a[0] == 0.0 && b[0] == 1.0 && curve.len() > 1);
                // Written so NaN fails.
                if !ends
                    || (!curve.is_empty() && *speed != 1.0)
                    || curve.len() > 100
                    || !curve.windows(2).all(|w| w[1][0] > w[0][0])
                    || !curve.iter().all(|p| (0.1..=10.0).contains(&p[1]))
                {
                    return Err("invalid speed curve".into());
                }
            }
            Content::Text(s) => {
                if s.text.len() > 5_000 || s.font.len() > 200 {
                    return Err("text is too long".into());
                }
                check("text size", s.size, 0.01, 1.0)?;
                check("outline", s.outline, 0.0, 1.0)?;
                check("shadow", s.shadow, 0.0, 1.0)?;
                check("letter spacing", s.spacing, -0.2, 2.0)?;
                check("line spacing", s.leading, 0.5, 4.0)?;
                check("reveal time", s.reveal_by, 0.05, 1.0)?;
                check("glow", s.glow, 0.0, 1.0)?;
                check("bend", s.bend, -1.0, 1.0)?;
                for v in s.color2.iter().chain(&s.glow_color).chain(&s.accent) {
                    check("colour", *v, 0.0, 1.0)?;
                }
                if !REVEALS.contains(&s.reveal.as_str()) {
                    return Err("unknown way to show text".into());
                }
                for v in s.color.iter().chain(&s.outline_color).chain(&s.background).chain(&s.reveal_color) {
                    check("colour", *v, 0.0, 1.0)?;
                }
            }
            Content::Layer | Content::Film { .. } => {}
            Content::Shape { shape, color } => {
                if !SHAPES.contains(&shape.as_str()) && !MOVING.contains(&shape.as_str()) {
                    return Err("unknown shape".into());
                }
                for v in color {
                    check("colour", *v, 0.0, 1.0)?;
                }
            }
        }
        if c.group.as_ref().is_some_and(|g| !valid_id(g)) {
            return Err("invalid group".into());
        }
        // Videos have cameras, sounds have takes.
        let own = if let Content::Media { asset, .. } = &c.content { self.assets.get(asset).map(|a| a.kind) } else { None };
        let known = |a: &Angle| self.assets.get(&a.asset).is_some_and(|a| a.kind != AssetKind::Image && Some(a.kind) == own) && (-MAX_TIME..=MAX_TIME).contains(&a.shift);
        let twice = |i: usize| c.angles[..i].iter().any(|a| a.asset == c.angles[i].asset);
        if c.angles.len() > ANGLES || !c.angles.iter().all(known) || (0..c.angles.len()).any(twice) {
            return Err("invalid cameras".into());
        }
        if c.beats.len() > 20_000 || c.beats.windows(2).any(|w| w[1] <= w[0]) {
            return Err("invalid beat markers".into());
        }
        for (name, keys) in &c.keys {
            if !KEYFRAMED.contains(&name.as_str()) || keys.len() > 2_000 {
                return Err("invalid keyframes".into());
            }
            if keys.windows(2).any(|w| w[1].t <= w[0].t) {
                return Err("keyframes are out of order".into());
            }
            for k in keys {
                k.ease.validate()?;
                let mut p = Props::default();
                p.set(name, k.v);
                p.validate()?;
            }
        }
        if let Some(t) = &c.transition
            && (!TRANSITIONS.contains(&t.kind.as_str()) || !(0..=FLICKS * 5).contains(&t.duration))
        {
            return Err("invalid transition".into());
        }
        Ok(())
    }
}

/// Ids become file names, so only allow what `new_id` produces.
pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
