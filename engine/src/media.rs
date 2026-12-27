//! Media access through FFmpeg: probing, frame-accurate video decoding, decoded-audio
//! caches and timeline thumbnails. Files are untrusted: only local file access is
//! allowed and dimensions are bounded before any buffer is allocated.

use crate::model::*;
use crate::{hard, strain};
pub use crate::reader::{VideoDecoder, probe};
use crate::sound::{Bank, clean_name, part_name, stretched, warp_key};
use ffmpeg_next as ff;
use ff::ffi;
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

pub const RATE: u32 = 48_000;
/// Flicks per 48 kHz sample.
pub const SAMPLE: i64 = FLICKS / RATE as i64;
pub(crate) const MAX_SIDE: u32 = 8192;
/// Decoded audio is cached uncompressed on disk; cap it at six hours per file.
const MAX_AUDIO_SAMPLES: u64 = RATE as u64 * 3600 * 6;
pub const PEAKS_PER_SECOND: i64 = 50;

type Res<T> = Result<T, String>;

fn err<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> String {
    move |e| format!("{what}: {e}")
}

/// Premultiplied RGBA. `quarter_turns` is the clockwise rotation still to be applied.
pub struct Image {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub quarter_turns: u32,
    /// Sixteen-bit floats, where more than 1 is brighter than white, instead of bytes.
    pub deep: bool,
    pub data: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32, quarter_turns: u32, data: Vec<u8>) -> Self {
        debug_assert_eq!(data.len(), (width * height * 4) as usize);
        Image::made(width, height, quarter_turns, false, data)
    }
    pub(crate) fn made(width: u32, height: u32, quarter_turns: u32, deep: bool, data: Vec<u8>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Image { id: NEXT.fetch_add(1, Ordering::Relaxed), width, height, quarter_turns, deep, data }
    }

    pub fn upright(self) -> Self {
        if self.quarter_turns == 0 {
            return self;
        }
        let (w, h) = (self.width as usize, self.height as usize);
        let (nw, nh) = if self.quarter_turns % 2 == 1 { (h, w) } else { (w, h) };
        let mut out = vec![0u8; self.data.len()];
        for y in 0..nh {
            for x in 0..nw {
                let (sx, sy) = match self.quarter_turns {
                    1 => (y, h - 1 - x),
                    2 => (w - 1 - x, h - 1 - y),
                    _ => (w - 1 - y, x),
                };
                let (d, s) = ((y * nw + x) * 4, (sy * w + sx) * 4);
                out[d..d + 4].copy_from_slice(&self.data[s..s + 4]);
            }
        }
        Image::new(nw as u32, nh as u32, 0, out)
    }
}

pub fn premultiply(data: &mut [u8]) {
    for p in data.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
}

/// Playlists and containers that refer to other files.
const BLOCKED: &str = "hls,concat,dash,sdp,rtsp,imf";

/// The one file this process may read, once it has been locked in with it.
#[cfg(all(apart, not(target_os = "linux")))]
static ONLY: std::sync::OnceLock<File> = std::sync::OnceLock::new();
#[cfg(all(apart, not(target_os = "linux")))]
pub(crate) fn only(f: File) {
    let _ = ONLY.set(f);
}

fn open(path: &str) -> Res<ff::format::context::Input> {
    #[cfg(all(apart, not(target_os = "linux")))]
    if let Some(mut f) = ONLY.get() {
        use std::os::fd::AsRawFd;
        if !f.metadata().is_ok_and(|m| m.is_file()) {
            return Err("that is not a file".into());
        }
        // Whoever read it before is done.
        std::io::Seek::rewind(&mut f).map_err(err("cannot open the file"))?;
        let mut o = ff::Dictionary::new();
        o.set("fd", &f.as_raw_fd().to_string());
        o.set("protocol_whitelist", "fd");
        o.set("format_blacklist", BLOCKED);
        return ff::format::input_with_dictionary("fd:", o).map_err(err("unsupported or damaged file"));
    }
    let meta = std::fs::metadata(path).map_err(err("cannot open the file"))?;
    if !meta.is_file() {
        return Err("that is not a file".into());
    }
    let mut o = ff::Dictionary::new();
    // Playlists and reference containers must not reach the network or other protocols.
    o.set("protocol_whitelist", "file");
    o.set("format_blacklist", BLOCKED);
    ff::format::input_with_dictionary(&format!("file:{path}"), o)
        .map_err(err("unsupported or damaged file"))
}

fn to_flicks(ts: i64, tb: ff::Rational) -> Time {
    (ts as i128 * tb.numerator() as i128 * FLICKS as i128 / tb.denominator().max(1) as i128) as Time
}

fn turns_from_matrix(m: *const i32) -> u32 {
    let a = unsafe { ffi::av_display_rotation_get(m) };
    if a.is_nan() { 0 } else { ((-a / 90.0).round() as i32).rem_euclid(4) as u32 }
}

fn stream_turns(s: &ff::format::stream::Stream) -> u32 {
    unsafe {
        let par = (*s.as_ptr()).codecpar;
        let sd = ffi::av_packet_side_data_get(
            (*par).coded_side_data,
            (*par).nb_coded_side_data,
            ffi::AVPacketSideDataType::AV_PKT_DATA_DISPLAYMATRIX,
        );
        if sd.is_null() || (*sd).size < 36 { 0 } else { turns_from_matrix((*sd).data as *const i32) }
    }
}

fn frame_turns(f: &ff::frame::Video) -> u32 {
    unsafe {
        let sd = ffi::av_frame_get_side_data(f.as_ptr(), ffi::AVFrameSideDataType::AV_FRAME_DATA_DISPLAYMATRIX);
        if sd.is_null() || (*sd).size < 36 { 0 } else { turns_from_matrix((*sd).data as *const i32) }
    }
}

fn has_alpha(f: ff::format::Pixel) -> bool {
    f.descriptor().is_some_and(|d| unsafe { (*d.as_ptr()).flags & ffi::AV_PIX_FMT_FLAG_ALPHA as u64 != 0 })
        || f == ff::format::Pixel::PAL8
}

pub(crate) fn name_of(path: &str) -> String {
    Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// What `probe` finds out, in this process.
pub(crate) fn probe_here(path: &str) -> Res<Asset> {
    let ictx = open(path)?;
    let audio = ictx.streams().best(ff::media::Type::Audio).is_some();
    // Cover art in music files is not video.
    let video = ictx.streams().best(ff::media::Type::Video).filter(|s| {
        !s.disposition().contains(ff::format::stream::Disposition::ATTACHED_PIC)
    });
    let format = ictx.format().name().to_string();
    let mut asset = Asset {
        id: new_id(),
        path: path.into(),
        name: name_of(path),
        kind: AssetKind::Audio,
        duration: (ictx.duration().max(0) as i128 * FLICKS as i128 / 1_000_000) as Time,
        width: 0,
        height: 0,
        has_audio: audio, repeats: false, credit: String::new(),
    };
    if let Some(s) = video {
        let still = format.contains("_pipe") || format == "image2" || (s.frames() == 1 && !audio);
        asset.kind = if still { AssetKind::Image } else { AssetKind::Video };
        if !still && s.duration() > 0 {
            asset.duration = to_flicks(s.duration(), s.time_base());
        }
        asset.repeats = !still && !audio && format == "gif";
        let sar = unsafe { (*(*s.as_ptr()).codecpar).sample_aspect_ratio };
        drop(ictx);
        // Decoding one frame proves the file is usable and reveals EXIF rotation.
        let mut d = Decoder::open(path, 64, 64)?;
        let f = d.frame_at(0)?;
        let (mut w, h) = d.source;
        if sar.num > 0 && sar.den > 0 && sar.num != sar.den {
            w = ((w as i64 * sar.num as i64 / sar.den as i64).clamp(1, MAX_SIDE as i64)) as u32;
        }
        (asset.width, asset.height) = if f.quarter_turns % 2 == 1 { (h, w) } else { (w, h) };
        if still {
            asset.duration = 0;
            asset.has_audio = false;
        }
    } else if !audio {
        return Err("the file has no video, image or audio".into());
    }
    if asset.kind != AssetKind::Image && asset.duration < FLICKS / 100 {
        return Err("the file is empty or its length is unknown".into());
    }
    asset.duration = asset.duration.min(MAX_TIME);
    Ok(asset)
}

/// What `VideoDecoder` does, in this process.
pub struct Decoder {
    input: ff::format::context::Input,
    stream: usize,
    base: ff::Rational,
    start: Time,
    decoder: ff::decoder::Video,
    turns: u32,
    pub source: (u32, u32),
    bound: (u32, u32),
    scaler: Option<(ff::software::scaling::Context, ff::format::Pixel, u32, u32)>,
    hdr: Option<Hdr>,
    /// Keeps light brighter than white. Only for HDR exports.
    pub keep: bool,
    /// Decoded but not yet displayed frame (the first one after the current time).
    next: Option<(Time, ff::frame::Video)>,
    current: Option<(Time, Arc<Image>)>,
    draining: bool,
    ended: bool,
    /// `next`, made into a picture.
    coming: Option<(Time, Arc<Image>)>,
    /// Recent frames kept while stepping backwards.
    back: VecDeque<(Time, Arc<Image>)>,
    /// Set while the graphics chip decodes.
    hard: Option<hard::Way>,
    /// A packet that the hardware had no room for.
    waiting: Option<ff::Packet>,
    /// When the last frame that came out began.
    at: Option<Time>,
}

/// Said when the hardware gave up. Software goes on from there.
const LOST: &str = "the graphics chip gave up";

/// Timestamps in millisecond containers are rounded; accept frames this much early.
pub const SLOP: Time = FLICKS / 1000;
const BACK_BYTES: usize = 128 << 20;

fn soft(parameters: ff::codec::Parameters, base: ff::Rational) -> Res<ff::decoder::Video> {
    let mut ctx = ff::codec::context::Context::from_parameters(parameters).map_err(err("decoder"))?;
    ctx.set_threading(ff::codec::threading::Config { kind: ff::codec::threading::Type::Frame, count: 0 });
    unsafe {
        (*ctx.as_mut_ptr()).max_pixels = MAX_SIDE as i64 * MAX_SIDE as i64;
        (*ctx.as_mut_ptr()).pkt_timebase = base.into();
    }
    ctx.decoder().video().map_err(err("this video format cannot be decoded"))
}

impl Decoder {
    pub fn open(path: &str, max_w: u32, max_h: u32) -> Res<Self> {
        let input = open(path)?;
        let s = input.streams().best(ff::media::Type::Video).ok_or("no video in this file")?;
        let (stream, base, turns) = (s.index(), s.time_base(), stream_turns(&s));
        let origin = unsafe { (*input.as_ptr()).start_time };
        let start = if origin == ffi::AV_NOPTS_VALUE { 0 } else { to_flicks(origin, ff::Rational(1, 1_000_000)) };
        let decoder = soft(s.parameters(), base)?;
        let source = (decoder.width(), decoder.height());
        if source.0 == 0 || source.1 == 0 || source.0 > MAX_SIDE || source.1 > MAX_SIDE {
            return Err("the picture is too large".into());
        }
        Ok(Decoder {
            input, stream, base, start, decoder, turns, source,
            bound: (max_w.max(2), max_h.max(2)),
            scaler: None, hdr: None, keep: false, next: None, current: None, draining: false, ended: false,
            coming: None,
            back: VecDeque::new(),
            hard: None, waiting: None, at: None,
        })
    }

    /// The kind of video, and how many bits its colours have.
    pub fn kind(&self) -> (u8, i32) {
        let d = unsafe { ffi::av_pix_fmt_desc_get(self.decoder.format().into()).as_ref() };
        (hard::kind(self.decoder.id()), d.map_or(8, |d| d.comp[0].depth))
    }
    pub fn is_hard(&self) -> bool {
        self.hard.is_some()
    }
    /// The same, decoded by the graphics chip.
    pub fn harden(mut self, way: hard::Way) -> Option<Self> {
        self.decoder = hard::open(self.input.stream(self.stream)?.parameters(), self.base, &way)?;
        self.hard = Some(way);
        Some(self)
    }
    /// Goes on in software.
    fn soften(&mut self) -> Res<()> {
        self.decoder = soft(self.input.stream(self.stream).ok_or("no video in this file")?.parameters(), self.base)?;
        self.hard = None;
        self.back.clear();
        Ok(())
    }

    fn pull(&mut self) -> Res<Option<(Time, ff::frame::Video)>> {
        let again = ff::Error::Other { errno: ff::error::EAGAIN };
        let mut f = ff::frame::Video::empty();
        let mut idle = 0;
        loop {
            match self.decoder.receive_frame(&mut f) {
                Ok(()) => {
                    let t = f.timestamp().map_or(0, |ts| to_flicks(ts, self.base) - self.start);
                    let f = match &self.hard {
                        Some(way) => hard::fetch(f, way).ok_or(LOST)?,
                        None => f,
                    };
                    self.at = Some(t);
                    return Ok(Some((t, f)));
                }
                Err(ff::Error::Eof) => return Ok(None),
                Err(e) if e != again && self.hard.is_some() => return Err(LOST.into()),
                Err(_) => {} // Damaged frame: keep going with later packets.
            }
            if self.draining {
                // Hardware may need a moment for its last frames.
                if self.hard.is_none() || idle > 200 {
                    return Ok(None);
                }
                idle += 1;
                std::thread::sleep(std::time::Duration::from_millis(2));
                continue;
            }
            loop {
                let packet = self.waiting.take().or_else(|| {
                    self.input.packets().find(|(s, _)| s.index() == self.stream).map(|(_, p)| p)
                });
                let Some(p) = packet else {
                    let _ = self.decoder.send_eof();
                    self.draining = true;
                    break;
                };
                match self.decoder.send_packet(&p) {
                    Err(e) if self.hard.is_some() => {
                        if e != again || idle > 500 {
                            return Err(LOST.into());
                        }
                        idle += 1;
                        self.waiting = Some(p);
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    _ => idle = 0,
                }
                break;
            }
        }
    }

    pub fn seek(&mut self, t: Time) -> Res<()> {
        let us = ((t.max(0) + self.start) as i128 * 1_000_000 / FLICKS as i128) as i64;
        if self.input.seek(us, ..us + 1).is_err() {
            // Some containers have no index: start over from the beginning.
            self.input.seek(0, ..).map_err(err("this file cannot be searched"))?;
        }
        self.decoder.flush();
        (self.next, self.current, self.coming) = (None, None, None);
        (self.draining, self.ended, self.waiting, self.at) = (false, false, None, None);
        Ok(())
    }

    /// The frame on screen at source time `t`; clamps to the first and last frame.
    pub fn frame_at(&mut self, t: Time) -> Res<Arc<Image>> {
        let r = self.find_frame(t);
        if r.is_err() && self.hard.is_some() {
            self.soften()?;
            self.seek(t)?;
            return self.find_frame(t);
        }
        r
    }

    fn find_frame(&mut self, t: Time) -> Res<Arc<Image>> {
        let t = t.max(0) + SLOP;
        if let (Some((ct, img)), next) = (&self.current, &self.next)
            && *ct <= t
            && (self.ended || next.as_ref().is_some_and(|(nt, _)| *nt > t))
        {
            return Ok(img.clone());
        }
        // `back` holds consecutive frames; its last entry is where forward decoding resumes.
        let hit = self.back.iter().rposition(|(bt, _)| *bt <= t);
        if let Some(i) = hit.filter(|&i| i + 1 < self.back.len()) {
            return Ok(self.back[i].1.clone());
        }
        let backwards = self.current.as_ref().is_some_and(|(ct, _)| *ct > t);
        let far = match (&self.next, &self.current) {
            (Some((nt, _)), _) => t > *nt + FLICKS * 2,
            (None, None) => t > FLICKS / 2,
            _ => false,
        };
        if backwards || far {
            self.back.clear();
            self.seek(t)?;
        } else if !backwards && self.back.len() > 1 {
            self.back.clear();
        }
        let mut held: Option<(Time, ff::frame::Video)> = None;
        loop {
            let Some((nt, f)) = (match self.next.take() {
                Some(n) => Some(n),
                None => self.pull()?,
            }) else {
                self.ended = true;
                break;
            };
            // Always show something, even when the first frame starts late.
            if nt > t && (held.is_some() || self.current.is_some()) {
                self.next = Some((nt, f));
                break;
            }
            if let Some((ht, hf)) = held.replace((nt, f))
                && backwards
            {
                let img = Arc::new(self.convert(&hf)?);
                let max = (strain::share(BACK_BYTES) / img.data.len().max(1)).max(2);
                self.back.push_back((ht, img));
                while self.back.len() > max {
                    self.back.pop_front();
                }
            }
        }
        if let Some((ht, hf)) = held {
            let img = match self.coming.take().filter(|c| c.0 == ht) {
                Some(c) => c.1,
                None => Arc::new(self.convert(&hf)?),
            };
            if backwards {
                self.back.push_back((ht, img.clone()));
            }
            self.current = Some((ht, img));
        }
        self.current.as_ref().map(|c| c.1.clone()).ok_or_else(|| "no picture could be decoded".into())
    }

    /// After `frame_at(t)`: when that frame began, and the one that follows it.
    pub fn around(&mut self, t: Time) -> Option<(Time, Time, Arc<Image>)> {
        let t = t.max(0) + SLOP;
        if let Some(i) = self.back.iter().rposition(|(bt, _)| *bt <= t).filter(|&i| i + 1 < self.back.len()) {
            return Some((self.back[i].0, self.back[i + 1].0, self.back[i + 1].1.clone()));
        }
        let from = self.current.as_ref()?.0;
        let (to, f) = self.next.take()?;
        if self.coming.as_ref().is_none_or(|c| c.0 != to) {
            self.coming = self.convert(&f).ok().map(|i| (to, Arc::new(i)));
        }
        self.next = Some((to, f));
        Some((from, to, self.coming.as_ref()?.1.clone()))
    }

    /// The next frame in the file, whatever was asked for before.
    pub fn step(&mut self) -> Res<Option<(Time, Image)>> {
        let had = self.at;
        let mut next = self.pull();
        if next.is_err() && self.hard.is_some() {
            self.soften()?;
            self.seek(had.unwrap_or(0))?;
            next = loop {
                match self.pull()? {
                    Some((t, _)) if had.is_some_and(|h| t <= h) => {}
                    other => break Ok(other),
                }
            };
        }
        let Some((t, f)) = next? else { return Ok(None) };
        Ok(Some((t, self.convert(&f)?)))
    }

    fn convert(&mut self, f: &ff::frame::Video) -> Res<Image> {
        use ff::format::Pixel;
        use ff::software::scaling::{Context, Flags};
        let (w, h, fmt) = (f.width(), f.height(), f.format());
        if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
            return Err("the picture is too large".into());
        }
        let turns = if self.turns != 0 { self.turns } else { frame_turns(f) };
        if self.scaler.as_ref().is_none_or(|s| (s.1, s.2, s.3) != (fmt, w, h)) {
            let (bw, bh) = if turns % 2 == 1 { (self.bound.1, self.bound.0) } else { self.bound };
            // Cover the bound so that "fill" stays sharp; never enlarge.
            let k = (bw as f64 / w as f64).max(bh as f64 / h as f64).min(1.0);
            let even = |v: u32| (((v as f64 * k) / 2.0).round() as u32 * 2).max(2);
            let (ow, oh) = if k >= 1.0 { (w, h) } else { (even(w), even(h)) };
            let hdr = Hdr::of(f, self.keep);
            let to = if hdr.is_some() { Pixel::RGB48LE } else { Pixel::RGBA };
            let mut ctx = Context::get(fmt, w, h, to, ow, oh, Flags::BILINEAR | Flags::ACCURATE_RND)
                .map_err(err("cannot convert this picture format"))?;
            unsafe {
                use ffi::AVColorSpace::*;
                let r = &*f.as_ptr();
                let space = match r.colorspace {
                    AVCOL_SPC_BT709 => ffi::SWS_CS_ITU709,
                    AVCOL_SPC_BT2020_NCL | AVCOL_SPC_BT2020_CL => ffi::SWS_CS_BT2020,
                    AVCOL_SPC_UNSPECIFIED if h >= 720 && fmt != Pixel::YUVJ420P => ffi::SWS_CS_ITU709,
                    _ => ffi::SWS_CS_ITU601,
                } as i32;
                let full = r.color_range == ffi::AVColorRange::AVCOL_RANGE_JPEG
                    || matches!(fmt, Pixel::YUVJ420P | Pixel::YUVJ422P | Pixel::YUVJ444P);
                let c = ffi::sws_getCoefficients(space);
                ffi::sws_setColorspaceDetails(ctx.as_mut_ptr(), c, full as i32, c, 1, 0, 1 << 16, 1 << 16);
            }
            self.scaler = Some((ctx, fmt, w, h));
            self.hdr = hdr;
        }
        let mut out = ff::frame::Video::empty();
        self.scaler.as_mut().unwrap().0.run(f, &mut out).map_err(err("cannot convert the picture"))?;
        let (ow, oh, stride) = (out.width() as usize, out.height() as usize, out.stride(0));
        let deep = self.hdr.as_ref().is_some_and(|h| h.deep.is_some());
        let mut data = Vec::with_capacity(ow * oh * if deep { 8 } else { 4 });
        for row in out.data(0).chunks(stride).take(oh) {
            match &self.hdr {
                Some(hdr) => hdr.map(&row[..ow * 6], &mut data),
                None => data.extend_from_slice(&row[..ow * 4]),
            }
        }
        if has_alpha(fmt) {
            premultiply(&mut data);
        }
        if deep {
            return Ok(Image::made(ow as u32, oh as u32, turns, true, data));
        }
        Ok(Image::new(ow as u32, oh as u32, turns, data))
    }
}

/// Brings high dynamic range pictures (PQ or HLG) into the ordinary range. White in the
/// scene stays white; brighter light is compressed instead of cut off.
struct Hdr {
    /// Light for each encoded level, 1 being ordinary white.
    light: Vec<f32>,
    hlg: bool,
    encode: Vec<u8>,
    /// Encoded light up to `PEAK` as 16-bit floats, when nothing is to be compressed.
    deep: Option<Vec<[u8; 2]>>,
}

/// Brightest light in an HDR video, 1 being ordinary white: 1000 nits.
pub const PEAK: f32 = 1000.0 / 203.0;

/// The bits of a 16-bit float for 0..65504.
pub fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { (v * 16_777_216.0) as u16 } else { ((e << 10) as u32 + (b >> 13 & 0x3ff)) as u16 }
}

/// The number a 16-bit float stands for, if it is not negative.
pub fn whole(v: u16) -> f32 {
    let (e, m) = ((v >> 10 & 31) as i32, (v & 0x3ff) as f32);
    if e == 0 { m / 16_777_216.0 } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) }
}

impl Hdr {
    const WHITE: f32 = 203.0; // nits, ITU-R BT.2408

    fn of(f: &ff::frame::Video, keep: bool) -> Option<Hdr> {
        use ffi::AVColorTransferCharacteristic::*;
        let hlg = match unsafe { (*f.as_ptr()).color_trc } {
            AVCOL_TRC_SMPTE2084 => false,
            AVCOL_TRC_ARIB_STD_B67 => true,
            _ => return None,
        };
        let light = (0..4096)
            .map(|i| {
                let e = i as f32 / 4095.0;
                if hlg {
                    if e <= 0.5 { e * e / 3.0 } else { (((e - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92) / 12.0 }
                } else {
                    let p = e.powf(1.0 / 78.84375);
                    ((p - 0.8359375).max(0.0) / (18.851_562 - 18.6875 * p)).powf(1.0 / 0.159_301_76) * 10_000.0 / Self::WHITE
                }
            })
            .collect();
        let encode = (0..4096).map(|i| ((i as f32 / 4095.0).powf(2.0 / 2.2) * 255.0).round() as u8).collect();
        let deep = keep.then(|| (0..4096).map(|i| half(((i as f32 / 4095.0).powi(2) * PEAK).powf(1.0 / 2.2)).to_le_bytes()).collect());
        Some(Hdr { light, hlg, encode, deep })
    }

    fn map(&self, row: &[u8], out: &mut Vec<u8>) {
        for p in row.chunks_exact(6) {
            let v = |i: usize| self.light[u16::from_le_bytes([p[i * 2], p[i * 2 + 1]]) as usize >> 4];
            let (mut r, mut g, mut b) = (v(0), v(1), v(2));
            if self.hlg {
                // From scene light to a 1000 nit display.
                let k = (0.2627 * r + 0.678 * g + 0.0593 * b).powf(0.2) * 1000.0 / Self::WHITE;
                (r, g, b) = (r * k, g * k, b * k);
            }
            // BT.2020 to BT.709 colours.
            let c = [
                1.6605 * r - 0.5876 * g - 0.0728 * b,
                -0.1246 * r + 1.1329 * g - 0.0083 * b,
                -0.0182 * r - 0.1006 * g + 1.1187 * b,
            ];
            let top = c[0].max(c[1]).max(c[2]);
            if let Some(deep) = &self.deep {
                let k = (PEAK / top.max(PEAK)) / PEAK;
                out.extend(c.iter().flat_map(|x| deep[((x * k).clamp(0.0, 1.0).sqrt() * 4095.0) as usize]));
                out.extend(half(1.0).to_le_bytes());
                continue;
            }
            const KNEE: f32 = 0.7;
            let k = if top > KNEE { (KNEE + (1.0 - KNEE) * (1.0 - (-(top - KNEE) / (1.0 - KNEE) * 0.5).exp())) / top } else { 1.0 };
            out.extend(c.map(|x| self.encode[((x * k).clamp(0.0, 1.0).sqrt() * 4095.0) as usize]));
            out.push(255);
        }
    }
}

/// Decodes from `from` up to `to`, in order. `see` returns whether to go on; so does this.
pub fn frames(path: &str, bound: (u32, u32), from: Time, to: Time, see: &mut dyn FnMut(Time, Image) -> Res<bool>) -> Res<bool> {
    let mut d = hard::decoder(path, bound, false)?;
    if from > 0 {
        d.seek(from)?;
    }
    while let Some((t, img)) = d.step()? {
        if t >= to {
            break;
        }
        if t >= from && !see(t, img)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn still(a: &Asset, bound: (u32, u32)) -> Res<Image> {
    VideoDecoder::open(&a.path, bound.0, bound.1)?.step()?.map(|x| x.1).ok_or_else(|| "no picture could be decoded".into())
}

// ---------------------------------------------------------------- decoder threads

struct Request {
    t: Time,
    step: Time,
    /// Also fill the time until the following frame.
    flowing: bool,
    reply: Option<Sender<Res<Shot>>>,
}

/// A frame and, if asked for, how it turns into the next.
type Shot = (Arc<Image>, Option<Between>);

/// A moment between two frames of a video.
pub struct Between {
    pub next: Arc<Image>,
    pub flow: Arc<Image>,
    /// How far on the way to the next frame, 0..1.
    pub at: f32,
}

/// One thread per clip: layers decode in parallel and the following frame is prepared
/// while the current one is being composited.
struct Worker {
    tx: Sender<Request>,
    used: u64,
}

pub struct FramePool {
    workers: HashMap<(String, String), Worker>,
    pub studies: crate::study::Studies,
    /// Folder of light stand-ins for heavy files. Never set for exports.
    pub proxies: Option<PathBuf>,
    /// Keeps light brighter than white. Only for HDR exports.
    pub keep: bool,
    stills: HashMap<String, (u64, Arc<Image>)>,
    bound: (u32, u32),
    tick: u64,
}

const MAX_WORKERS: usize = 10;
const MAX_STILLS: usize = 24;

fn worker(path: String, bound: (u32, u32), keep: bool, rx: Receiver<Request>) {
    let mut dec: Option<Res<VideoDecoder>> = None;
    let mut ready: Option<((Time, bool), Res<Shot>)> = None;
    let mut flow: Option<((u64, u64), Option<Arc<Image>>)> = None;
    let mut queued: Option<Request> = None;
    loop {
        let Some(rq) = queued.take().or_else(|| rx.recv().ok()) else { return };
        let d = dec.get_or_insert_with(|| hard::decoder(&path, bound, keep));
        let flowing = rq.flowing;
        let mut get = |t: Time| -> Res<Shot> {
            let d = d.as_mut().map_err(|e| e.clone())?;
            let img = d.frame_at(t)?;
            if !flowing {
                return Ok((img, None));
            }
            let between = d.around(t).and_then(|(from, to, next)| {
                let at = (t - from) as f32 / (to - from).max(1) as f32;
                // Far apart, two frames say little about what lies between them.
                if to - from > FLICKS / 5 || !(0.02..1.0).contains(&at) {
                    return None;
                }
                let pair = (img.id, next.id);
                if flow.as_ref().is_none_or(|f| f.0 != pair) {
                    flow = Some((pair, crate::flow::between(&img, &next).map(Arc::new)));
                }
                Some(Between { next, flow: flow.as_ref()?.1.clone()?, at })
            });
            Ok((img, between))
        };
        match rq.reply {
            Some(reply) => {
                let r = match ready.take() {
                    Some((t, r)) if t == (rq.t, flowing) => r,
                    _ => get(rq.t),
                };
                let _ = reply.send(r);
                queued = rx.try_recv().ok();
                if queued.is_none() && rq.step != 0 {
                    let t = rq.t + rq.step;
                    ready = Some(((t, flowing), get(t)));
                }
            }
            None if ready.as_ref().is_none_or(|r| r.0 != (rq.t, flowing)) => ready = Some(((rq.t, flowing), get(rq.t))),
            None => {}
        }
    }
}

impl FramePool {
    pub fn new(bound: (u32, u32)) -> Self {
        FramePool { workers: HashMap::new(), studies: Default::default(), proxies: None, keep: false, stills: HashMap::new(), bound, tick: 0 }
    }
    pub fn set_bound(&mut self, bound: (u32, u32)) {
        if bound != self.bound {
            self.workers.clear();
            self.stills.clear();
            self.bound = bound;
        }
    }

    /// Lets go of everything that can be read again.
    pub fn forget(&mut self) {
        self.workers.clear();
        self.stills.clear();
    }

    fn path(&self, a: &Asset) -> String {
        let small = self.bound.0.min(self.bound.1) <= crate::proxy::SHORT;
        let proxy = self.proxies.as_ref().filter(|_| small && crate::proxy::wanted(a)).map(|d| crate::proxy::path(d, &a.id));
        proxy.filter(|p| p.exists()).map_or(a.path.clone(), |p| p.to_string_lossy().into_owned())
    }

    fn send(&mut self, clip: &str, a: &Asset, rq: Request) {
        self.tick += 1;
        let path = self.path(a);
        let key = (clip.to_string(), path.clone());
        let (bound, keep) = (self.bound, self.keep);
        let w = self.workers.entry(key).or_insert_with(|| {
            let (tx, rx) = channel();
            std::thread::Builder::new().name("decode".into()).spawn(move || worker(path, bound, keep, rx)).ok();
            Worker { tx, used: 0 }
        });
        w.used = self.tick;
        let _ = w.tx.send(rq);
        while self.workers.len() > strain::share(MAX_WORKERS).max(2) {
            let old = self.workers.iter().min_by_key(|(_, w)| w.used).map(|(k, _)| k.clone()).unwrap();
            self.workers.remove(&old);
        }
    }

    /// Starts decoding; call `wait` on the result once every layer has been requested.
    /// `flowing` asks for the moment between two frames.
    pub fn request(&mut self, clip: &str, a: &Asset, t: Time, step: Time, flowing: bool) -> Pending {
        if a.kind == AssetKind::Image {
            self.tick += 1;
            if let Some((used, img)) = self.stills.get_mut(&a.id) {
                *used = self.tick;
                return Pending::Ready(Ok((img.clone(), None)));
            }
            let r = VideoDecoder::open(&a.path, self.bound.0, self.bound.1).and_then(|mut d| {
                d.keep = self.keep;
                d.frame_at(0)
            });
            if let Ok(img) = &r {
                self.stills.insert(a.id.clone(), (self.tick, img.clone()));
                while self.stills.len() > strain::share(MAX_STILLS) {
                    let old = self.stills.iter().min_by_key(|(_, s)| s.0).map(|(k, _)| k.clone()).unwrap();
                    self.stills.remove(&old);
                }
            }
            return Pending::Ready(r.map(|i| (i, None)));
        }
        let (tx, rx) = channel();
        self.send(clip, a, Request { t, step, flowing, reply: Some(tx) });
        Pending::Waiting(rx)
    }

    /// Prepares a clip that is about to appear.
    pub fn warm(&mut self, clip: &str, a: &Asset, t: Time) {
        if a.kind == AssetKind::Video && !self.workers.contains_key(&(clip.to_string(), self.path(a))) {
            self.send(clip, a, Request { t, step: 0, flowing: false, reply: None });
        }
    }
}

pub enum Pending {
    Ready(Res<Shot>),
    Waiting(Receiver<Res<Shot>>),
}
impl Pending {
    pub fn wait(self) -> Res<Shot> {
        match self {
            Pending::Ready(r) => r,
            Pending::Waiting(rx) => rx.recv().unwrap_or_else(|_| Err("the decoder stopped".into())),
        }
    }
}

// ---------------------------------------------------------------- audio

/// Whole-file 48 kHz stereo PCM, memory-mapped from the cache directory.
pub struct Pcm {
    map: Option<memmap2::Mmap>,
    /// Sound that was made rather than read.
    made: Vec<[i16; 2]>,
}
impl Pcm {
    pub fn load(path: &Path) -> Res<Pcm> {
        let f = File::open(path).map_err(err("audio cache"))?;
        let len = f.metadata().map_err(err("audio cache"))?.len();
        if len < 4 {
            return Ok(Pcm { map: None, made: vec![] });
        }
        // Safety: cache files are private to the app and only ever replaced by rename.
        let map = unsafe { memmap2::Mmap::map(&f) }.map_err(err("audio cache"))?;
        Ok(Pcm { map: Some(map), made: vec![] })
    }
    pub fn made(made: Vec<[i16; 2]>) -> Pcm {
        Pcm { map: None, made }
    }
    pub fn from_samples(s: &[[i16; 2]], path: &Path) -> Res<Pcm> {
        std::fs::write(path, bytemuck::cast_slice::<_, u8>(s)).map_err(err("audio cache"))?;
        Pcm::load(path)
    }
    pub fn samples(&self) -> &[[i16; 2]] {
        self.map.as_ref().map_or(&self.made, |m| bytemuck::cast_slice(&m[..m.len() / 4 * 4]))
    }
}

/// Moves a finished temporary file into place so readers never see a partial cache.
fn publish(tmp: &Path, to: &Path) -> Res<()> {
    std::fs::rename(tmp, to).map_err(err("cannot write the cache"))
}

pub fn pcm_path(cache: &Path, asset: &str) -> PathBuf {
    cache.join(format!("{asset}.pcm"))
}

/// Decodes the best audio stream to the PCM cache unless it already exists.
pub fn cache_audio(a: &Asset, cache: &Path) -> Res<()> {
    let to = pcm_path(cache, &a.id);
    if to.exists() {
        return Ok(());
    }
    let tmp = to.with_extension("pcm.tmp");
    let out = File::create(&tmp).map_err(err("cannot write the cache"))?;
    let done = crate::reader::sound(&a.path, out);
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.and_then(|_| publish(&tmp, &to))
}

/// Writes the sound of a file as 48 kHz stereo, in this process.
pub(crate) fn sound_here(path: &str, out: File) -> Res<()> {
    let mut input = open(path)?;
    let s = input.streams().best(ff::media::Type::Audio).ok_or("no audio in this file")?;
    let (index, base) = (s.index(), s.time_base());
    let origin = unsafe { (*input.as_ptr()).start_time };
    let start = if origin == ffi::AV_NOPTS_VALUE { 0 } else { to_flicks(origin, ff::Rational(1, 1_000_000)) };
    let ctx = ff::codec::context::Context::from_parameters(s.parameters()).map_err(err("decoder"))?;
    let mut dec = ctx.decoder().audio().map_err(err("this audio format cannot be decoded"))?;
    let mut out = BufWriter::with_capacity(1 << 20, out);
    let mut written: u64 = 0;
    let mut swr: Option<(ff::software::resampling::Context, ff::format::Sample, u32, u16)> = None;
    let stereo = ff::ChannelLayout::STEREO;
    let packed = ff::format::Sample::I16(ff::format::sample::Type::Packed);

    let mut frame = ff::frame::Audio::empty();
    let mut eof = false;
    'all: loop {
        loop {
            match dec.receive_frame(&mut frame) {
                Ok(()) => {}
                Err(ff::Error::Eof) => break 'all,
                Err(_) => break,
            }
            if frame.channels() == 0 || frame.rate() == 0 {
                continue;
            }
            if frame.channel_layout().is_empty() {
                frame.set_channel_layout(ff::ChannelLayout::default(frame.channels() as i32));
            }
            let sig = (frame.format(), frame.rate(), frame.channels());
            if swr.as_ref().is_none_or(|s| (s.1, s.2, s.3) != sig) {
                let c = ff::software::resampling::Context::get(sig.0, frame.channel_layout(), sig.1, packed, stereo, RATE)
                    .map_err(err("cannot convert this audio"))?;
                swr = Some((c, sig.0, sig.1, sig.2));
            }
            // Keep picture and sound aligned when a stream starts late or has holes.
            if let Some(ts) = frame.timestamp() {
                let want = ((to_flicks(ts, base) - start) / SAMPLE).max(0) as u64;
                if want > written + RATE as u64 / 25 && want < MAX_AUDIO_SAMPLES {
                    std::io::copy(&mut std::io::Read::take(std::io::repeat(0), (want - written) * 4), &mut out)
                        .map_err(err("cannot write the cache"))?;
                    written = want;
                }
            }
            let mut conv = ff::frame::Audio::new(
                packed,
                (frame.samples() as u64 * RATE as u64 / sig.1 as u64) as usize + 256,
                stereo,
            );
            conv.set_rate(RATE);
            swr.as_mut().unwrap().0.run(&frame, &mut conv).map_err(err("cannot convert this audio"))?;
            out.write_all(&conv.data(0)[..conv.samples() * 4]).map_err(err("cannot write the cache"))?;
            written += conv.samples() as u64;
            if written > MAX_AUDIO_SAMPLES {
                break 'all;
            }
        }
        if eof {
            break;
        }
        match input.packets().next() {
            Some((s, p)) if s.index() == index => drop(dec.send_packet(&p)),
            Some(_) => {}
            None => {
                let _ = dec.send_eof();
                eof = true;
            }
        }
    }
    out.into_inner().map_err(|e| e.to_string())?.sync_all().map_err(err("cannot write the cache"))
}

/// Loudest sample per 1/50 s as one byte each, for waveforms.
pub fn peaks(pcm: &Pcm) -> Vec<u8> {
    pcm.samples()
        .chunks((RATE as i64 / PEAKS_PER_SECOND) as usize)
        .map(|c| (c.iter().flatten().map(|s| s.unsigned_abs()).max().unwrap_or(0) >> 7).min(255) as u8)
        .collect()
}

pub struct Strip {
    pub path: PathBuf,
    pub tiles: u32,
}

/// Evenly spaced thumbnails in one horizontal PNG.
pub fn thumbnails(a: &Asset, cache: &Path) -> Res<Strip> {
    const H: u32 = 80;
    let w = ((H as f64 * a.width as f64 / a.height.max(1) as f64).round() as u32).clamp(30, 200);
    let tiles = match a.kind {
        AssetKind::Video => ((seconds(a.duration) / 1.5).ceil() as u32).clamp(1, (8000 / w).min(48)),
        _ => 1,
    };
    let path = cache.join(format!("{}.png", a.id));
    if path.exists() {
        return Ok(Strip { path, tiles });
    }
    let mut d = VideoDecoder::open(&a.path, w, H)?;
    let mut strip = tiny_skia::Pixmap::new(w * tiles, H).ok_or("thumbnail")?;
    for i in 0..tiles {
        let t = a.duration / tiles as i64 * i as i64;
        let img = d.frame_at(t)?;
        let img = Image::new(img.width, img.height, img.quarter_turns, img.data.clone()).upright();
        let Some(p) = tiny_skia::PixmapRef::from_bytes(&img.data, img.width, img.height) else { continue };
        let ts = tiny_skia::Transform::from_scale(w as f32 / img.width as f32, H as f32 / img.height as f32)
            .post_translate((i * w) as f32, 0.0);
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        strip.draw_pixmap(0, 0, p, &paint, ts, None);
    }
    let tmp = path.with_extension("png.tmp");
    std::fs::write(&tmp, strip.encode_png().map_err(err("thumbnail"))?).map_err(err("thumbnail"))?;
    publish(&tmp, &path)?;
    Ok(Strip { path, tiles })
}

/// Loaded PCM by asset, shared by playback and export.
#[derive(Default, Clone)]
pub struct Sounds(Arc<Mutex<Bank>>);
impl Sounds {
    pub fn insert(&self, asset: &str, pcm: Arc<Pcm>) {
        self.0.lock().unwrap().pcm.insert(asset.into(), pcm);
    }
    pub fn clear(&self) {
        *self.0.lock().unwrap() = Default::default();
    }
    pub fn forget(&self, asset: &str) {
        let mut b = self.0.lock().unwrap();
        b.pcm.retain(|name, _| name.split('.').next() != Some(asset));
        b.warp.clear();
    }
    /// Prepares what the clips of `p` need beyond plain sound. Returns whether anything
    /// changed. `stop` ends the work early when the project has moved on.
    pub fn prepare(&self, p: &Project, cache: &Path, stop: &dyn Fn() -> bool) -> Res<bool> {
        // Playback and export may both ask; they must not write the same file at once.
        static ONE: Mutex<()> = Mutex::new(());
        let _turn = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let clips = || p.every_clip().map(|c| c.0);
        let keys: std::collections::HashSet<u64> = clips().filter(|c| stretched(c)).map(warp_key).collect();
        self.0.lock().unwrap().warp.retain(|k, _| keys.contains(k));
        let mut changed = false;
        for c in clips() {
            if stop() {
                break;
            }
            let bank = self.snapshot();
            let Content::Media { asset, frozen: false, .. } = &c.content else { continue };
            let part = part_name(c, asset);
            if !bank.pcm.contains_key(&part)
                && let Some(pcm) = bank.pcm.get(asset)
            {
                if !crate::split::available() {
                    return Err("this copy of ClipCraft was built without what takes voices apart".into());
                }
                let to = ["voice", "music"].map(|k| pcm_path(cache, &crate::split::name(asset, k)));
                if !crate::split::cache(pcm, [&to[0], &to[1]], stop)? {
                    break;
                }
                self.insert(&part, Arc::new(Pcm::load(&pcm_path(cache, &part))?));
                changed = true;
            }
            let bank = self.snapshot();
            if c.props.denoise
                && !bank.pcm.contains_key(&clean_name(&part))
                && let Some(pcm) = bank.pcm.get(&part)
            {
                crate::sound::cache_clean(&part, pcm, cache)?;
                self.insert(&clean_name(&part), Arc::new(Pcm::load(&pcm_path(cache, &clean_name(&part)))?));
                changed = true;
            }
            let bank = self.snapshot();
            if c.props.voice != "none"
                && let Some((pcm, false)) = bank.source(c)
                && let Some(name) = crate::sound::sound_name(c)
            {
                let to = pcm_path(cache, &name);
                crate::voice::cache(&c.props.voice, pcm, &to)?;
                self.insert(&name, Arc::new(Pcm::load(&to)?));
                changed = true;
            }
            let bank = self.snapshot();
            if stretched(c)
                && !bank.warp.contains_key(&warp_key(c))
                && let Some((pcm, true)) = bank.source(c)
            {
                let table = Arc::new(crate::sound::warp(c, pcm.samples()));
                self.0.lock().unwrap().warp.insert(warp_key(c), table);
                changed = true;
            }
        }
        Ok(changed)
    }
    pub fn snapshot(&self) -> Bank {
        self.0.lock().unwrap().clone()
    }
}
