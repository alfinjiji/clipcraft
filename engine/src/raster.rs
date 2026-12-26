//! CPU rasterization of titles and stickers into images the compositor can draw.

use crate::media::Image;
use crate::model::TextStyle;
use cosmic_text::{Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight, Wrap};
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia as sk;

pub struct Raster {
    fonts: FontSystem,
    /// The colour emoji font; phone makers name theirs differently.
    emoji: String,
    glyphs: SwashCache,
    cache: HashMap<String, (u64, Arc<Image>)>,
    tick: u64,
}

const MAX_SIDE: usize = 4096;

/// Splits text where emoji begin and end. Plain fonts also draw some emoji, without colour.
fn emoji_runs(text: &str) -> Vec<(&str, bool)> {
    let shown_as_emoji = |c: char| {
        matches!(c as u32,
            0x1F000..=0x1FAFF | 0x231A..=0x231B | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 | 0x25FD..=0x25FE | 0x2614..=0x2615
            | 0x2648..=0x2653 | 0x267F | 0x2693 | 0x26A1 | 0x26AA..=0x26AB | 0x26BD..=0x26BE | 0x26C4..=0x26C5 | 0x26CE
            | 0x26D4 | 0x26EA | 0x26F2..=0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A..=0x270B | 0x2728 | 0x274C
            | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27B0 | 0x27BF | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55)
    };
    const JOIN: char = '\u{200D}';
    const COLOUR: char = '\u{FE0F}';
    let mut out = vec![];
    let (mut from, mut inside, mut before) = (0, false, ' ');
    let mut rest = text.char_indices().peekable();
    while let Some((i, c)) = rest.next() {
        let next = rest.peek().map_or(' ', |n| n.1);
        let part = matches!(c, JOIN | COLOUR | '\u{20E3}') && inside;
        let emoji = part || shown_as_emoji(c) || next == COLOUR || (before == JOIN && inside);
        if emoji != inside {
            if i > from {
                out.push((&text[from..i], inside));
            }
            (from, inside) = (i, emoji);
        }
        before = c;
    }
    out.push((&text[from..], inside));
    out
}

/// The part of a text to draw: how many bytes of it, and which of them are being said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    pub shown: usize,
    pub lit: (usize, usize),
    /// How far letters that move in one after another have come, in steps of `FINE`.
    pub come: Option<u32>,
}
/// Steps from the first letter to the last.
const FINE: f32 = 400.0;
/// Reveals in which letters move or fade in.
const LETTERS: [&str; 4] = ["rise", "drop", "appear", "gather"];
/// Letters on their way at once.
const AT_ONCE: f32 = 6.0;

/// Where words begin and end. Scripts written without spaces go sign by sign.
fn words(text: &str) -> Vec<(usize, usize)> {
    let alone = |c: char| matches!(c as u32, 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF);
    let mut out: Vec<(usize, usize)> = vec![];
    let mut open = false;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if c.is_whitespace() {
            open = false;
        } else if open && !alone(c) {
            out.last_mut().unwrap().1 = end;
        } else {
            out.push((i, end));
            open = !alone(c);
        }
    }
    out
}

/// What of `s` can be seen `at` this part of its clip, 0..1.
pub fn reveal(s: &TextStyle, at: f32) -> Reveal {
    let all = Reveal { shown: s.text.len(), lit: (0, 0), come: None };
    let at = at / s.reveal_by.max(0.01);
    if at >= 1.0 || s.reveal == "none" {
        return all;
    }
    if s.reveal == "typewriter" {
        let n = s.text.chars().count();
        let k = (at.max(0.0) * n as f32) as usize + 1;
        return Reveal { shown: s.text.char_indices().nth(k).map_or(s.text.len(), |c| c.0), ..all };
    }
    if LETTERS.contains(&s.reveal.as_str()) {
        return Reveal { come: Some((at.max(0.0) * FINE) as u32), ..all };
    }
    // Long words take longer to say.
    let words = words(&s.text);
    let weight = |w: &(usize, usize)| s.text[w.0..w.1].chars().count() as f32 + 2.0;
    let total: f32 = words.iter().map(weight).sum();
    let mut sum = 0.0;
    let now = words.iter().take_while(|w| {
        let begun = sum <= at * total;
        sum += weight(w);
        begun
    });
    match now.last() {
        Some(w) if s.reveal == "highlight" => Reveal { lit: *w, ..all },
        Some(w) => Reveal { shown: w.1, ..all },
        None => all,
    }
}

fn font_db() -> cosmic_text::fontdb::Database {
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_system_fonts();
    #[cfg(target_os = "android")]
    db.load_fonts_dir("/system/fonts");
    for f in [
        &include_bytes!("../assets/Roboto-Regular.ttf")[..],
        include_bytes!("../assets/Roboto-Bold.ttf"),
        include_bytes!("../assets/Roboto-Italic.ttf"),
        include_bytes!("../assets/Roboto-BoldItalic.ttf"),
    ] {
        db.load_font_data(f.to_vec());
    }
    db.set_sans_serif_family("Roboto");
    #[cfg(all(emoji, target_os = "android"))]
    bundled_emoji(&mut db);
    db
}

/// Puts the emoji that come with the app, drawn as pictures, in place of the device's.
#[cfg(all(emoji, any(target_os = "android", test)))]
fn bundled_emoji(db: &mut cosmic_text::fontdb::Database) {
    const EMOJI: &[u8] = include_bytes!("../models/emoji.ttf");
    let own: Vec<_> = db.faces().filter(|f| f.families.iter().any(|n| n.0.contains("Color Emoji"))).map(|f| f.id).collect();
    own.into_iter().for_each(|id| db.remove_face(id));
    db.load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(EMOJI)));
}

/// Families that can be offered in the font menu.
pub fn font_families() -> Vec<String> {
    let set: std::collections::BTreeSet<String> = font_db()
        .faces()
        .filter_map(|f| f.families.first().map(|n| n.0.clone()))
        .filter(|n| !n.starts_with('.'))
        .collect();
    set.into_iter().collect()
}

impl Default for Raster {
    fn default() -> Self {
        let db = font_db();
        let named = |f: &cosmic_text::fontdb::FaceInfo| f.families.iter().find(|n| n.0.contains("Color Emoji") || n.0 == "Segoe UI Emoji").map(|n| n.0.clone());
        let emoji = db.faces().find_map(named).unwrap_or_else(|| "Noto Color Emoji".into());
        Raster {
            emoji,
            fonts: FontSystem::new_with_locale_and_db("en-US".into(), db),
            glyphs: SwashCache::new(),
            cache: HashMap::new(),
            tick: 0,
        }
    }
}

impl Raster {
    fn cached(&mut self, key: String, make: impl FnOnce(&mut Self) -> Image) -> Arc<Image> {
        self.tick += 1;
        if let Some((used, img)) = self.cache.get_mut(&key) {
            *used = self.tick;
            return img.clone();
        }
        let img = Arc::new(make(self));
        if self.cache.len() >= 48 {
            let old = self.cache.iter().min_by_key(|(_, v)| v.0).map(|(k, _)| k.clone()).unwrap();
            self.cache.remove(&old);
        }
        self.cache.insert(key, (self.tick, img.clone()));
        img
    }

    /// `at` is how much of the clip has played, 0..1.
    pub fn text(&mut self, s: &TextStyle, short: f32, wrap: f32, at: f32) -> Arc<Image> {
        let (text, marked) = s.marked();
        let s = &TextStyle { text, ..s.clone() };
        let part = reveal(s, at);
        let key = format!("{}|{short}|{wrap}|{part:?}|{marked:?}", serde_json::to_string(s).unwrap_or_default());
        self.cached(key, |r| r.draw_text(s, short, wrap, part, &marked))
    }

    pub fn shape(&mut self, shape: &str, color: [f32; 4], side: u32) -> Arc<Image> {
        self.cached(format!("{shape}|{color:?}|{side}"), |_| draw_shape(shape, color, side.clamp(8, 2048)))
    }

    /// A sticker that moves, `at` seconds after it appeared.
    pub fn moving(&mut self, name: &str, color: [f32; 4], side: u32, at: f32) -> Arc<Image> {
        use crate::stickers::{ROUND, STEPS, draw};
        let step = ((at / ROUND).rem_euclid(1.0) * STEPS as f32).round() as u32 % STEPS;
        self.cached(format!("{name}|{color:?}|{side}|{step}"), |_| draw(name, color, side.clamp(8, 1024), step as f32 / STEPS as f32))
    }

    fn draw_text(&mut self, s: &TextStyle, short: f32, wrap: f32, part: Reveal, marked: &[std::ops::Range<usize>]) -> Image {
        let flat = self.draw_flat(s, short, wrap, part, marked);
        if s.bend.abs() < 0.01 { flat } else { bend(&flat, s.bend) }
    }

    fn draw_flat(&mut self, s: &TextStyle, short: f32, wrap: f32, part: Reveal, marked: &[std::ops::Range<usize>]) -> Image {
        let px = (s.size * short).max(2.0);
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(px, px * s.leading));
        buf.set_wrap(Wrap::WordOrGlyph);
        buf.set_size(Some(wrap), None);
        let mut attrs = Attrs::new()
            .family(Family::Name(&s.font))
            .weight(if s.bold { Weight::BOLD } else { Weight::NORMAL })
            .style(if s.italic { Style::Italic } else { Style::Normal });
        if s.spacing != 0.0 {
            attrs = attrs.letter_spacing(s.spacing);
        }
        let align = match s.align.as_str() {
            "left" => Align::Left,
            "right" => Align::Right,
            _ => Align::Center,
        };
        let colour = Attrs::new().family(Family::Name(&self.emoji));
        let runs = emoji_runs(&s.text);
        // Where the emoji are, which keep their own colours.
        let mut pictures = vec![];
        let mut n = 0;
        for (t, emoji) in &runs {
            if *emoji {
                pictures.push(n..n + t.len());
            }
            n += t.len();
        }
        let parts = runs.into_iter().map(|(t, e)| (t, if e { colour.clone() } else { attrs.clone() }));
        buf.set_rich_text(parts, &attrs, Shaping::Advanced, Some(align));
        buf.shape_until_scroll(&mut self.fonts, false);
        let (mut x0, mut x1, mut y1) = (f32::MAX, 0f32, px * s.leading);
        for run in buf.layout_runs() {
            for g in run.glyphs {
                x0 = x0.min(g.x);
                x1 = x1.max(g.x + g.w);
            }
            y1 = y1.max(run.line_top + run.line_height);
        }
        if x0 > x1 {
            (x0, x1) = (0.0, 2.0);
        }
        let outline = s.outline * px * 0.15;
        let shadow = s.shadow * px * 0.2;
        let boxed = s.background[3] > 0.0;
        let glow = s.glow * px * 0.35;
        // Tight lines let letters reach beyond their own.
        let far = if LETTERS.contains(&s.reveal.as_str()) { px * 0.6 } else { 0.0 };
        let pad = (far + px * if boxed { 0.35 } else { 0.15 + (1.2 - s.leading).max(0.0) / 2.0 } + outline + (shadow * 2.0).max(glow * 2.0)).ceil();
        let w = ((x1 - x0 + pad * 2.0).ceil() as usize).clamp(2, MAX_SIDE);
        let h = ((y1 + pad * 2.0).ceil() as usize).clamp(2, MAX_SIDE);

        let mut ink = vec![0u8; w * h * 4];
        let mut cover = vec![0u8; w * h];
        let (ox, oy) = ((pad - x0).round() as i32, pad as i32);
        let ([red, green, blue, a], [lr, lg, lb, _], [mr, mg, mb, _]) = (s.color.map(to8), s.reveal_color.map(to8), s.accent.map(to8));
        // Glyphs count bytes from the start of their line.
        let lines: Vec<usize> = std::iter::once(0).chain(s.text.match_indices('\n').map(|m| m.0 + 1)).collect();
        let count = s.text.chars().count() as f32;
        for run in buf.layout_runs() {
            let line = lines.get(run.line_i).copied().unwrap_or(0);
            for g in run.glyphs {
                let from = line + g.start;
                if from >= part.shown {
                    continue;
                }
                let (lit, special) = ((part.lit.0..part.lit.1).contains(&from), marked.iter().any(|r| r.contains(&from)));
                let color = if lit { Color::rgb(lr, lg, lb) } else if special { Color::rgb(mr, mg, mb) } else { Color::rgb(red, green, blue) };
                let fade = s.color2[3] > 0.0 && !lit && !special && !pictures.iter().any(|r| r.contains(&from));
                // How far away this letter still is, 1 to 0.
                let away = part.come.map_or(0.0, |c| {
                    let i = s.text[..from.min(s.text.len())].chars().count() as f32;
                    (1.0 - (c as f32 / FINE * (count + AT_ONCE) - i) / AT_ONCE).clamp(0.0, 1.0).powi(2)
                });
                let shift = match s.reveal.as_str() {
                    "rise" => (0.0, away * far),
                    "drop" => (0.0, -away * far),
                    "gather" => (away * far * if g.x + g.w / 2.0 < (x0 + x1) / 2.0 { -1.0 } else { 1.0 }, 0.0),
                    _ => (0.0, 0.0),
                };
                let clear = ((1.0 - away) * 256.0) as u32;
                let at = g.physical((shift.0, run.line_y + shift.1), 1.0);
                self.glyphs.with_pixels(&mut self.fonts, at.cache_key, color, |x, y, c| {
                    let (xx, yy) = (x + at.x + ox, y + at.y + oy);
                    if xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 || c.a() == 0 {
                        return;
                    }
                    let i = yy as usize * w + xx as usize;
                    let ca = c.a() as u32 * clear / 256;
                    let c = if fade {
                        let f = ((yy as f32 - pad) / y1).clamp(0.0, 1.0);
                        let [r, g, b] = [0, 1, 2].map(|k| to8(s.color[k] + (s.color2[k] - s.color[k]) * f));
                        Color::rgb(r, g, b)
                    } else {
                        c
                    };
                    for (k, v) in [c.r(), c.g(), c.b(), 255].into_iter().enumerate() {
                        let d = &mut ink[i * 4 + k];
                        *d = ((v as u32 * ca + *d as u32 * (255 - ca)) / 255) as u8;
                    }
                    cover[i] = ink[i * 4 + 3];
                });
            }
        }

        let mut out = sk::Pixmap::new(w as u32, h as u32).expect("bounded size");
        if boxed {
            let m = far + outline + (shadow * 2.0).max(glow * 2.0);
            let rect = sk::Rect::from_xywh(m, m, w as f32 - m * 2.0, h as f32 - m * 2.0);
            if let Some(path) = rect.and_then(|r| rounded(r, px * 0.2)) {
                fill(&mut out, &path, s.background);
            }
        }
        let thick = if outline > 0.0 { dilate(&cover, w, h, outline) } else { cover };
        let out = out.data_mut();
        if glow > 0.0 {
            let c = s.glow_color.map(to8);
            // A wide haze with a brighter rim.
            for r in [glow, glow * 0.35] {
                let soft = blur(&thick, w, h, r.ceil() as usize);
                for (o, m) in out.chunks_exact_mut(4).zip(&soft) {
                    let al = (*m as u32 * 3 / 2).min(255) * c[3] as u32 / 255;
                    let [r, g, b] = [c[0], c[1], c[2]].map(|v| (v as u32 * al / 255) as u8);
                    over(o, [r, g, b, al as u8]);
                }
            }
        }
        if shadow > 0.0 {
            let soft = blur(&thick, w, h, (shadow * 0.7).ceil() as usize);
            let d = shadow.round() as usize;
            for y in d..h {
                for x in d..w {
                    let i = y * w + x;
                    over(&mut out[i * 4..i * 4 + 4], [0, 0, 0, (soft[(y - d) * w + x - d] as u32 * 200 / 255) as u8]);
                }
            }
        }
        if outline > 0.0 {
            let c = s.outline_color.map(to8);
            for (i, m) in thick.iter().enumerate() {
                let al = *m as u32 * c[3] as u32 / 255;
                over(&mut out[i * 4..i * 4 + 4], [c[0], c[1], c[2]].map(|v| (v as u32 * al / 255) as u8).into_iter().chain([al as u8]).collect::<Vec<_>>().try_into().unwrap());
            }
        }
        for (o, i) in out.chunks_exact_mut(4).zip(ink.chunks_exact(4)) {
            if i[3] > 0 {
                over(o, [i[0], i[1], i[2], i[3]].map(|v| (v as u32 * a as u32 / 255) as u8));
            }
        }
        Image::new(w as u32, h as u32, 0, out.to_vec())
    }
}

/// Lays a picture along an arc. `amount` 1 is a half circle upwards, -1 one downwards.
fn bend(img: &Image, amount: f32) -> Image {
    let (w, h) = (img.width as f32, img.height as f32);
    // The inner edge must not reach the centre.
    let angle = (amount.abs() * std::f32::consts::PI).min(w / (h * 0.65));
    let r = w / angle;
    let (far, near) = (r + h / 2.0, r - h / 2.0);
    let ow = ((2.0 * far * (angle / 2.0).min(std::f32::consts::FRAC_PI_2).sin()).ceil() as usize).clamp(2, MAX_SIDE);
    let oh = ((far - near * (angle / 2.0).cos()).ceil() as usize).clamp(2, MAX_SIDE);
    let (iw, ih) = (img.width as i32, img.height as i32);
    let get = |x: i32, y: i32, k: usize| if x < 0 || y < 0 || x >= iw || y >= ih { 0.0 } else { img.data[(y * iw + x) as usize * 4 + k] as f32 };
    let mut out = vec![0u8; ow * oh * 4];
    for (y, row) in out.chunks_exact_mut(ow * 4).enumerate() {
        let up = far - if amount > 0.0 { y as f32 + 0.5 } else { oh as f32 - y as f32 - 0.5 };
        for (x, o) in row.chunks_exact_mut(4).enumerate() {
            let across = x as f32 + 0.5 - ow as f32 / 2.0;
            let d = across.hypot(up);
            let sx = w / 2.0 + across.atan2(up) * r - 0.5;
            let sy = if amount > 0.0 { far - d } else { d - near } - 0.5;
            if sx < -1.0 || sy < -1.0 || sx > w || sy > h {
                continue;
            }
            let (ix, iy) = (sx.floor(), sy.floor());
            let (fx, fy, ix, iy) = (sx - ix, sy - iy, ix as i32, iy as i32);
            for (k, o) in o.iter_mut().enumerate() {
                let top = get(ix, iy, k) * (1.0 - fx) + get(ix + 1, iy, k) * fx;
                let low = get(ix, iy + 1, k) * (1.0 - fx) + get(ix + 1, iy + 1, k) * fx;
                *o = (top * (1.0 - fy) + low * fy + 0.5) as u8;
            }
        }
    }
    Image::new(ow as u32, oh as u32, 0, out)
}

fn to8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}
fn over(d: &mut [u8], s: [u8; 4]) {
    let k = 255 - s[3] as u32;
    for i in 0..4 {
        d[i] = (s[i] as u32 + (d[i] as u32 * k + 127) / 255).min(255) as u8;
    }
}

/// Grows coverage by `r` pixels using a disc, one horizontal span per row offset.
fn dilate(m: &[u8], w: usize, h: usize, r: f32) -> Vec<u8> {
    let n = r.ceil() as i32;
    let mut out = m.to_vec();
    let mut row = vec![0u8; w];
    for dy in -n..=n {
        let span = (r * r - (dy * dy) as f32).max(0.0).sqrt().round() as usize;
        for y in 0..h as i32 {
            let sy = y + dy;
            if sy < 0 || sy >= h as i32 {
                continue;
            }
            sliding_max(&m[sy as usize * w..(sy as usize + 1) * w], span, &mut row);
            for (o, v) in out[y as usize * w..(y as usize + 1) * w].iter_mut().zip(&row) {
                *o = (*o).max(*v);
            }
        }
    }
    out
}

fn sliding_max(src: &[u8], r: usize, out: &mut [u8]) {
    let mut q = std::collections::VecDeque::new();
    let mut next = 0;
    for x in 0..src.len() {
        while next < src.len() && next <= x + r {
            while q.back().is_some_and(|&i: &usize| src[i] <= src[next]) {
                q.pop_back();
            }
            q.push_back(next);
            next += 1;
        }
        while q.front().is_some_and(|&i| i + r < x) {
            q.pop_front();
        }
        out[x] = q.front().map_or(0, |&i| src[i]);
    }
}

fn blur(m: &[u8], w: usize, h: usize, r: usize) -> Vec<u8> {
    let pass = |src: &[u8], len: usize, lines: usize, at: &dyn Fn(usize, usize) -> usize| {
        let mut out = vec![0u8; src.len()];
        for l in 0..lines {
            let mut sum: u32 = (0..r.min(len)).map(|i| src[at(l, i)] as u32).sum();
            for i in 0..len {
                if i + r < len {
                    sum += src[at(l, i + r)] as u32;
                }
                out[at(l, i)] = (sum / (2 * r as u32 + 1)) as u8;
                if i >= r {
                    sum -= src[at(l, i - r)] as u32;
                }
            }
        }
        out
    };
    let mut v = m.to_vec();
    for _ in 0..2 {
        v = pass(&v, w, h, &|l, i| l * w + i);
        v = pass(&v, h, w, &|l, i| i * w + l);
    }
    v
}

fn fill(p: &mut sk::Pixmap, path: &sk::Path, c: [f32; 4]) {
    let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
    paint.set_color(sk::Color::from_rgba(c[0], c[1], c[2], c[3]).unwrap_or(sk::Color::WHITE));
    p.fill_path(path, &paint, sk::FillRule::EvenOdd, sk::Transform::identity(), None);
}

fn rounded(r: sk::Rect, rad: f32) -> Option<sk::Path> {
    let k = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    let (l, t, rr, b) = (r.left(), r.top(), r.right(), r.bottom());
    let mut p = sk::PathBuilder::new();
    p.move_to(l + k, t);
    p.line_to(rr - k, t);
    p.quad_to(rr, t, rr, t + k);
    p.line_to(rr, b - k);
    p.quad_to(rr, b, rr - k, b);
    p.line_to(l + k, b);
    p.quad_to(l, b, l, b - k);
    p.line_to(l, t + k);
    p.quad_to(l, t, l + k, t);
    p.close();
    p.finish()
}

fn draw_shape(name: &str, color: [f32; 4], side: u32) -> Image {
    let s = side as f32;
    let mut b = sk::PathBuilder::new();
    let poly = |b: &mut sk::PathBuilder, pts: &[(f32, f32)]| {
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 { b.move_to(x * s, y * s) } else { b.line_to(x * s, y * s) }
        }
        b.close();
    };
    let spikes = |n: usize, inner: f32| -> Vec<(f32, f32)> {
        (0..n * 2)
            .map(|i| {
                let a = std::f32::consts::PI * i as f32 / n as f32;
                let r = if i % 2 == 0 { 0.48 } else { 0.48 * inner };
                (0.5 + r * a.sin(), 0.5 - r * a.cos())
            })
            .collect()
    };
    match name {
        "circle" => b.push_circle(s * 0.5, s * 0.5, s * 0.48),
        "ring" => {
            b.push_circle(s * 0.5, s * 0.5, s * 0.48);
            b.push_circle(s * 0.5, s * 0.5, s * 0.38);
        }
        "triangle" => poly(&mut b, &[(0.5, 0.06), (0.96, 0.9), (0.04, 0.9)]),
        "star" => poly(&mut b, &spikes(5, 0.42)),
        "burst" => poly(&mut b, &spikes(14, 0.78)),
        "arrow" => poly(&mut b, &[(0.02, 0.38), (0.55, 0.38), (0.55, 0.16), (0.98, 0.5), (0.55, 0.84), (0.55, 0.62), (0.02, 0.62)]),
        "line" => poly(&mut b, &[(0.02, 0.48), (0.98, 0.48), (0.98, 0.52), (0.02, 0.52)]),
        "check" => poly(&mut b, &[(0.06, 0.54), (0.18, 0.42), (0.39, 0.62), (0.82, 0.18), (0.94, 0.3), (0.39, 0.86)]),
        "cross" => poly(&mut b, &[
            (0.2, 0.08), (0.5, 0.38), (0.8, 0.08), (0.92, 0.2), (0.62, 0.5), (0.92, 0.8),
            (0.8, 0.92), (0.5, 0.62), (0.2, 0.92), (0.08, 0.8), (0.38, 0.5), (0.08, 0.2),
        ]),
        "heart" => {
            b.move_to(s * 0.5, s * 0.92);
            b.cubic_to(s * -0.12, s * 0.5, s * 0.05, s * 0.06, s * 0.3, s * 0.08);
            b.cubic_to(s * 0.42, s * 0.09, s * 0.48, s * 0.18, s * 0.5, s * 0.25);
            b.cubic_to(s * 0.52, s * 0.18, s * 0.58, s * 0.09, s * 0.7, s * 0.08);
            b.cubic_to(s * 0.95, s * 0.06, s * 1.12, s * 0.5, s * 0.5, s * 0.92);
            b.close();
        }
        _ => {}
    }
    let mut p = sk::Pixmap::new(side, side).expect("bounded size");
    let path = match name {
        "square" => sk::Rect::from_xywh(s * 0.04, s * 0.04, s * 0.92, s * 0.92).and_then(|r| rounded(r, s * 0.06)),
        "bubble" => {
            let tail = {
                let mut t = sk::PathBuilder::new();
                poly(&mut t, &[(0.24, 0.72), (0.2, 0.94), (0.46, 0.72)]);
                t.finish()
            };
            if let Some(t) = tail {
                fill(&mut p, &t, color);
            }
            sk::Rect::from_xywh(s * 0.04, s * 0.12, s * 0.92, s * 0.605).and_then(|r| rounded(r, s * 0.16))
        }
        _ => b.finish(),
    };
    if let Some(path) = path {
        fill(&mut p, &path, color);
    }
    Image::new(side, side, 0, p.data().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_appear_in_order_and_the_layout_stays() {
        let s = |reveal: &str, text: &str| TextStyle { reveal: reveal.into(), text: text.into(), ..Default::default() };
        assert_eq!(words("Hi  you\n日本 ok"), [(0, 2), (4, 7), (8, 11), (11, 14), (15, 17)]);
        for kind in ["typewriter", "words"] {
            let t = s(kind, "One twö\nthree");
            let steps: Vec<usize> = (0..=100).map(|i| reveal(&t, i as f32 / 100.0).shown).collect();
            assert!(steps.is_sorted() && steps[0] > 0 && steps[0] < 5 && steps[100] == t.text.len());
            assert!(steps.iter().all(|&n| t.text.is_char_boundary(n)));
        }
        let t = s("highlight", "One two");
        assert_eq!((reveal(&t, 0.0).lit, reveal(&t, 0.9).lit, reveal(&t, 1.0).lit), ((0, 3), (4, 7), (0, 0)));
        reveal(&s("highlight", ""), 0.5);
        // Letters come one after another and end where a still text has them.
        for kind in LETTERS {
            let t = s(kind, "Letters come in\none by one");
            let mut r = Raster::default();
            let seen = |i: &Image| i.data.chunks_exact(4).map(|p| p[3] as u64).sum::<u64>();
            let all: Vec<u64> = [0.0, 0.3, 0.6, 1.0].iter().map(|at| seen(&r.text(&t, 300.0, 900.0, *at))).collect();
            assert!(all[0] < all[3] / 20 && all.windows(2).all(|w| w[0] < w[1]), "{kind} {all:?}");
            assert_eq!(all[3], seen(&r.text(&TextStyle { reveal: "none".into(), ..t }, 300.0, 900.0, 1.0)), "{kind}");
        }
        let mut r = Raster::default();
        let ink = |i: &Image| i.data.chunks_exact(4).map(|p| p[3] as u64).sum::<u64>();
        let (a, b) = (r.text(&s("words", "One two"), 300.0, 900.0, 0.0), r.text(&s("words", "One two"), 300.0, 900.0, 1.0));
        assert_eq!((a.width, a.height), (b.width, b.height));
        assert!(ink(&a) * 3 < ink(&b) * 2 && ink(&a) > 0);
        // The second line begins where its own bytes do.
        let lit = r.text(&TextStyle { reveal_color: [1.0, 0.0, 0.0, 1.0], ..s("highlight", "ab\ncd") }, 300.0, 900.0, 0.9);
        let red: Vec<usize> = lit.data.chunks_exact(4).enumerate().filter(|(_, p)| p[0] > 200 && p[1] < 50).map(|x| x.0 / lit.width as usize).collect();
        assert!(!red.is_empty() && red.iter().all(|y| *y > lit.height as usize / 2));
    }

    #[test]
    fn single_words_have_their_own_colour() {
        let s = |text: &str, on: f32| TextStyle { text: text.into(), accent: [1.0, 0.0, 0.0, on], ..Default::default() };
        assert_eq!(s("a *b c* d*", 0.0).marked(), ("a *b c* d*".into(), vec![]));
        assert_eq!(s("a *b c* d*", 1.0).marked(), ("a b c d*".into(), vec![2..5]));
        assert_eq!(s("**അ*ആ*", 1.0).marked(), ("അആ".into(), vec![3..6]));
        let mut r = Raster::default();
        let mut draw = |t: TextStyle| r.text(&t, 300.0, 900.0, 0.0);
        let (a, b) = (draw(s("ab\n*cd*", 1.0)), draw(TextStyle { text: "ab\ncd".into(), ..Default::default() }));
        assert_eq!((a.width, a.height), (b.width, b.height));
        let red: Vec<usize> = a.data.chunks_exact(4).enumerate().filter(|(_, p)| p[0] > 200 && p[1] < 50).map(|x| x.0 / a.width as usize).collect();
        assert!(!red.is_empty() && red.iter().all(|y| *y > a.height as usize / 2));
        // The word being said is seen among them, too.
        let lit = draw(TextStyle { reveal: "highlight".into(), reveal_color: [0.0, 1.0, 0.0, 1.0], ..s("*ab cd*", 1.0) });
        let count = |f: fn(&[u8]) -> bool| lit.data.chunks_exact(4).filter(|p| f(p)).count();
        assert!(count(|p| p[1] > 200 && p[0] < 50) > 20 && count(|p| p[0] > 200 && p[1] < 50) > 20);
    }

    #[test]
    fn text_fades_glows_and_bends() {
        let mut r = Raster::default();
        let s = TextStyle { text: "HHHHHHHH".into(), color: [1.0, 0.0, 0.0, 1.0], ..Default::default() };
        let solid = |i: &Image, y: usize| -> Vec<[u8; 4]> { i.data[y * i.width as usize * 4..][..i.width as usize * 4].chunks_exact(4).filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2], p[3]]).collect() };
        let plain = r.text(&s, 800.0, 2000.0, 0.0);
        let fade = r.text(&TextStyle { color2: [0.0, 0.0, 1.0, 1.0], ..s.clone() }, 800.0, 2000.0, 0.0);
        let rows: Vec<usize> = (0..fade.height as usize).filter(|y| solid(&fade, *y).len() > 20).collect();
        let (top, low) = (solid(&fade, rows[2])[0], solid(&fade, rows[rows.len() - 3])[0]);
        assert!(top[0] > top[2] + 60 && low[2] > low[0] + 60, "{top:?} {low:?}");
        let glow = r.text(&TextStyle { glow: 1.0, glow_color: [0.0, 1.0, 0.0, 1.0], ..s.clone() }, 800.0, 2000.0, 0.0);
        let green = |i: &Image| i.data.chunks_exact(4).filter(|p| p[1] > 60).count();
        assert!(glow.width > plain.width && green(&glow) > 2000 && green(&plain) == 0);
        // Upwards, the middle is higher than the ends; downwards, lower. Nothing is cut off.
        let ink = |i: &Image| i.data.chunks_exact(4).map(|p| p[3] as f64).sum::<f64>();
        let centre = |i: &Image, from: u32, to: u32| {
            let (mut sum, mut n) = (0.0, 0.0);
            for (k, p) in i.data.chunks_exact(4).enumerate().filter(|(k, _)| (from..to).contains(&(*k as u32 % i.width))) {
                sum += (k as u32 / i.width) as f64 * p[3] as f64;
                n += p[3] as f64;
            }
            sum / n
        };
        for amount in [0.1, 0.5, 1.0, -0.5, -1.0] {
            let b = r.text(&TextStyle { bend: amount, ..s.clone() }, 800.0, 2000.0, 0.0);
            let (end, mid) = (centre(&b, 0, b.width / 5), centre(&b, b.width * 2 / 5, b.width * 3 / 5));
            assert!((end - mid) * amount as f64 > 0.0, "{amount}: {end} {mid}");
            assert!((ink(&b) / ink(&plain) - 1.0).abs() < 0.05, "{amount}: {}", ink(&b) / ink(&plain));
        }
        // One letter cannot be bent into itself.
        let one = r.text(&TextStyle { bend: 1.0, text: "I".into(), ..s }, 800.0, 2000.0, 0.0);
        assert!(ink(&one) > 0.0);
    }

    #[cfg(emoji)]
    #[test]
    fn the_emoji_that_come_with_the_app_are_drawn() {
        let mut r = Raster::default();
        bundled_emoji(r.fonts.db_mut());
        r.emoji = "Noto Color Emoji".into();
        let drawn = r.text(&TextStyle { text: "\u{1F600}".into(), color: [1.0, 1.0, 1.0, 1.0], ..Default::default() }, 300.0, 900.0, 0.0);
        assert!(drawn.data.chunks_exact(4).any(|p| p[3] > 128 && p[0] > 128 && p[2] < 96), "no yellow face");
    }

    #[test]
    fn emoji_are_found_and_keep_their_colour() {
        assert_eq!(emoji_runs("Hi 👩\u{200D}🚀! ❤\u{FE0F}1 ❤"), [("Hi ", false), ("👩\u{200D}🚀", true), ("! ", false), ("❤\u{FE0F}", true), ("1 ❤", false)]);
        assert_eq!(emoji_runs(""), [("", false)]);
        let mut r = Raster::default();
        if r.fonts.db().faces().any(|f| f.families.iter().any(|(n, _)| *n == r.emoji)) {
            for x in ["😀", "😂", "⭐", "❤\u{FE0F}"] {
                let s = TextStyle { text: x.into(), ..Default::default() };
                let i = r.text(&s, 1000.0, 1000.0, 0.0);
                let bright = i.data.chunks_exact(4).filter(|p| p[3] > 200 && p[0].abs_diff(p[2]) > 60).count();
                assert!(bright > 100, "{x} has no colour");
            }
        }
    }
}
