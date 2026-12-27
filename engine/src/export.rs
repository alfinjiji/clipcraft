//! Offline export: render → bounded queue → encode/mux. Writes a temporary file next to
//! the destination and renames it only after the container is finalised.

use crate::audio;
use crate::media::{FramePool, RATE, SAMPLE, Sounds};
use crate::model::*;
use crate::study::Studies;
use crate::render::{Frame, Renderer, fit_size};
use crate::strain;
use ffmpeg_next as ff;
use ff::ffi;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, sync_channel};

type Res<T> = Result<T, String>;
pub(crate) fn err<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> String {
    move |e| format!("{what}: {e}")
}

#[derive(Clone, Debug, Deserialize)]
pub struct Settings {
    pub path: PathBuf,
    /// Short edge in pixels.
    pub short: u32,
    pub fps: u32,
    /// "small", "balanced" or "best".
    pub quality: String,
    /// "h264", "hevc", "hdr" (HEVC in 10 bits, HLG), "clear" (ProRes 4444, without the
    /// background), "gif", "sound", "wave" (sound without loss) or "picture".
    pub codec: String,
    /// The moment a picture shows.
    #[serde(default)]
    pub at: Time,
    /// Only this part of the film.
    #[serde(default)]
    pub part: Option<(Time, Time)>,
    /// Megabits a second for the picture, instead of what `quality` gives.
    #[serde(default)]
    pub megabits: Option<f64>,
    /// Leaves the background out of a picture.
    #[serde(default)]
    pub clear: bool,
}

impl Settings {
    /// Where to begin and end, on whole frames of the project.
    fn span(&self, p: &Project) -> (Time, Time) {
        let whole = p.duration();
        self.part.map_or((0, whole), |(a, b)| {
            let from = p.snap(a.clamp(0, whole - p.frame()));
            (from, p.snap(b.clamp(0, whole)).max(from + p.frame()))
        })
    }
}

#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

pub const CANCELLED: &str = "cancelled";

pub fn export(p: Arc<Project>, sounds: &Sounds, studies: &Studies, s: &Settings, progress: Arc<Progress>) -> Res<String> {
    if p.duration() == 0 {
        return Err("add a clip before exporting".into());
    }
    if !(120..=2160).contains(&s.short) || !(1..=120).contains(&s.fps) || !["h264", "hevc", "hdr", "clear", "gif", "sound", "wave", "picture"].contains(&s.codec.as_str()) {
        return Err("unsupported export size, frame rate or format".into());
    }
    if s.megabits.is_some_and(|m| !(0.1..=400.0).contains(&m)) {
        return Err("choose between 0.1 and 400 megabits a second".into());
    }
    let (from, to) = s.span(&p);
    if s.codec == "gif" && (s.short > 720 || to - from > 60 * FLICKS) {
        return Err("a GIF can be at most 720 pixels high or wide and a minute long; choose a video format instead".into());
    }
    for c in p.every_clip().filter(|c| c.1 || c.2).map(|c| c.0) {
        if let Content::Media { asset, .. } = &c.content
            && !Path::new(&p.assets[asset].path).is_file()
        {
            return Err(format!("\"{}\" is missing. Relink or remove it before exporting", p.assets[asset].name));
        }
    }
    let name = s.path.file_name().ok_or("choose a file name")?.to_string_lossy().into_owned();
    let tmp = s.path.with_file_name(format!(".{name}.{}.part", std::process::id()));
    let result = run(&p, sounds, studies, s, &progress, &tmp)
        .and_then(|enc| std::fs::rename(&tmp, &s.path).map_err(err("cannot save the video")).map(|_| enc));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn picture(p: &Project, studies: &Studies, s: &Settings, tmp: &Path) -> Res<String> {
    std::fs::write(tmp, still(p, studies, s.at, s.short, s.clear)?.0).map_err(err("cannot save the picture"))?;
    Ok("png".into())
}

/// A moment of the film as a PNG, and its size.
pub fn still(p: &Project, studies: &Studies, at: Time, short: u32, clear: bool) -> Res<(Vec<u8>, (u32, u32))> {
    let size = fit_size(p, short);
    let mut pool = FramePool::new(size);
    pool.studies = studies.clone();
    let at = p.snap(at).clamp(0, (p.duration() - p.frame()).max(0));
    let mut renderer = Renderer::new()?;
    renderer.clear = clear;
    let (mut f, errors) = renderer.render(p, at, size, &mut pool, 0)?;
    if let Some(e) = errors.into_iter().next() {
        return Err(e);
    }
    if !clear {
        // Where even the background was cut away it is black, as in a video.
        f.data.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    }
    let size = tiny_skia::IntSize::from_wh(f.width, f.height).ok_or("unsupported export size")?;
    let png = tiny_skia::Pixmap::from_vec(f.data, size).and_then(|p| p.encode_png().ok()).ok_or("the picture could not be made")?;
    Ok((png, (f.width, f.height)))
}

fn moving_picture(s: &Settings, tmp: &Path, size: (u32, u32), frames: i64, rx: Receiver<Frame>, progress: &Progress) -> Res<String> {
    let e = |e: gif::EncodingError| format!("cannot write the GIF: {e}");
    let file = std::io::BufWriter::new(std::fs::File::create(tmp).map_err(err("cannot write to that folder"))?);
    let mut out = gif::Encoder::new(file, size.0 as u16, size.1 as u16, &[]).map_err(e)?;
    out.set_repeat(gif::Repeat::Infinite).map_err(e)?;
    let speed = match s.quality.as_str() {
        "small" => 20,
        "best" => 3,
        _ => 10,
    };
    let mut n = 0;
    for mut f in rx {
        let mut g = gif::Frame::from_rgba_speed(size.0 as u16, size.1 as u16, &mut f.data, speed);
        // Times are whole hundredths of a second; spread the rounding.
        let time = |n: i64| n * 100 / s.fps as i64;
        g.delay = (time(n + 1) - time(n)) as u16;
        out.write_frame(&g).map_err(e)?;
        n += 1;
        progress.done.store(n as u64, SeqCst);
    }
    if n < frames {
        return Err(CANCELLED.into());
    }
    std::io::Write::flush(&mut out.into_inner().map_err(err("cannot write the GIF"))?).map_err(err("cannot write the GIF"))?;
    Ok("gif".into())
}

/// Encodes sound up to a moment, so that it can be written in step with the picture.
pub(crate) struct SoundOut {
    enc: ff::encoder::audio::Encoder,
    stream: usize,
    /// Where in the film the file begins, and where it is now.
    first: i64,
    sample: i64,
    mixed: Vec<f32>,
}
const PLANAR: ff::format::Sample = ff::format::Sample::F32(ff::format::sample::Type::Planar);
const SOUND_BASE: ff::Rational = ff::Rational(1, RATE as i32);

impl SoundOut {
    pub fn open(out: &mut ff::format::context::Output, global: bool) -> Res<SoundOut> {
        let codec = ff::encoder::find_by_name("aac").ok_or("no AAC encoder is installed")?;
        let mut a = ff::codec::context::Context::new_with_codec(codec).encoder().audio().map_err(err("encoder"))?;
        a.set_rate(RATE as i32);
        a.set_channel_layout(ff::ChannelLayout::STEREO);
        a.set_format(PLANAR);
        a.set_bit_rate(192_000);
        a.set_time_base(SOUND_BASE);
        if global {
            unsafe { (*a.as_mut_ptr()).flags |= ffi::AV_CODEC_FLAG_GLOBAL_HEADER as i32 };
        }
        let enc = a.open().map_err(err("cannot start the audio encoder"))?;
        let mut st = out.add_stream_with(&enc).map_err(err("encoder"))?;
        st.set_time_base(SOUND_BASE);
        let stream = st.index();
        let chunk = enc.frame_size().max(1024) as usize;
        Ok(SoundOut { enc, stream, first: 0, sample: 0, mixed: vec![0.0; chunk * 2] })
    }
    fn begin(&mut self, at: i64) {
        (self.first, self.sample) = (at, at);
    }
    /// `fill` gives the sound from a sample on, left and right in turn.
    pub fn until(&mut self, end: i64, last: i64, out: &mut ff::format::context::Output, to: ff::Rational, fill: impl Fn(i64, &mut [f32])) -> Res<()> {
        while self.sample < end.min(last) {
            fill(self.sample, &mut self.mixed);
            let len = (self.mixed.len() / 2).min((last - self.sample) as usize);
            let mut af = ff::frame::Audio::new(PLANAR, len, ff::ChannelLayout::STEREO);
            af.set_rate(RATE);
            af.set_pts(Some(self.sample - self.first));
            for ch in 0..2 {
                for (d, v) in af.plane_mut::<f32>(ch).iter_mut().zip(self.mixed.chunks(2)) {
                    *d = v[ch];
                }
            }
            self.enc.send_frame(&af).map_err(err("the audio encoder failed"))?;
            drain(&mut self.enc, out, self.stream, SOUND_BASE, to)?;
            self.sample += len as i64;
        }
        Ok(())
    }
    pub fn finish(&mut self, out: &mut ff::format::context::Output, to: ff::Rational) -> Res<()> {
        self.enc.send_eof().map_err(err("encoder"))?;
        drain(&mut self.enc, out, self.stream, SOUND_BASE, to)
    }
}

pub(crate) fn drain(enc: &mut ff::encoder::Encoder, out: &mut ff::format::context::Output, i: usize, tb: ff::Rational, to: ff::Rational) -> Res<()> {
    let mut pkt = ff::Packet::empty();
    while enc.receive_packet(&mut pkt).is_ok() {
        pkt.set_stream(i);
        if pkt.duration() == 0 && tb != SOUND_BASE {
            pkt.set_duration(1);
        }
        pkt.rescale_ts(tb, to);
        pkt.write_interleaved(out).map_err(err("cannot write the file (is the disk full?)"))?;
    }
    Ok(())
}

/// The sound as it is, in 24 bits, as a WAV file.
fn wave(p: &Project, sounds: &Sounds, s: &Settings, progress: &Progress, tmp: &Path) -> Res<String> {
    use std::io::Write;
    let (from, to) = s.span(p);
    let (pcm, first, last) = (sounds.snapshot(), from / SAMPLE, to / SAMPLE);
    let bytes = u32::try_from((last - first) * 6).ok().filter(|b| *b < u32::MAX - 100).ok_or("a WAV file can hold at most four hours; choose the other sound format")?;
    let e = |e: std::io::Error| format!("cannot save the sound: {e}");
    let mut f = std::io::BufWriter::new(std::fs::File::create(tmp).map_err(e)?);
    f.write_all(&crate::record::header_of(RATE, 2, 3, bytes)).map_err(e)?;
    progress.total.store((last - first) as u64, SeqCst);
    let mut mixed = vec![0f32; 9600];
    let mut at = first;
    while at < last {
        if progress.cancel.load(SeqCst) {
            return Err(CANCELLED.into());
        }
        let len = (last - at).min(mixed.len() as i64 / 2);
        audio::mix(p, &pcm, at, &mut mixed);
        for v in &mixed[..len as usize * 2] {
            let v = (v.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            f.write_all(&v.to_le_bytes()[..3]).map_err(e)?;
        }
        at += len;
        progress.done.store((at - first) as u64, SeqCst);
    }
    f.into_inner().map_err(|e| format!("cannot save the sound: {e}"))?.sync_all().map_err(e)?;
    Ok("wav".into())
}

fn sound_only(p: &Project, sounds: &Sounds, s: &Settings, progress: &Progress, tmp: &Path) -> Res<String> {
    let mut out = ff::format::output_as(tmp, "mp4").map_err(err("cannot write to that folder"))?;
    let global = out.format().flags().contains(ff::format::flag::Flags::GLOBAL_HEADER);
    let mut sound = SoundOut::open(&mut out, global)?;
    out.write_header().map_err(err("cannot write the sound"))?;
    let to = out.stream(0).unwrap().time_base();
    let (from, to_t) = s.span(p);
    let (pcm, last) = (sounds.snapshot(), to_t / SAMPLE);
    sound.begin(from / SAMPLE);
    progress.total.store((last - sound.first) as u64, SeqCst);
    while sound.sample < last {
        if progress.cancel.load(SeqCst) {
            return Err(CANCELLED.into());
        }
        let end = sound.sample + RATE as i64;
        sound.until(end, last, &mut out, to, |at, into| _ = audio::mix(p, &pcm, at, into))?;
        progress.done.store((sound.sample - sound.first) as u64, SeqCst);
    }
    sound.finish(&mut out, to)?;
    out.write_trailer().map_err(err("cannot finish the file (is the disk full?)"))?;
    Ok("aac".into())
}

/// How many pictures may be on their way out of the graphics memory while others are painted.
const AHEAD: usize = 2;

fn run(p: &Arc<Project>, sounds: &Sounds, studies: &Studies, s: &Settings, progress: &Arc<Progress>, tmp: &Path) -> Res<String> {
    match s.codec.as_str() {
        "picture" => return picture(p, studies, s, tmp),
        "sound" => return sound_only(p, sounds, s, progress, tmp),
        "wave" => return wave(p, sounds, s, progress, tmp),
        _ => {}
    }
    let size = fit_size(p, s.short);
    let step = FLICKS / s.fps as i64;
    let (from, to) = s.span(p);
    let frames = (to - from + step - 1) / step;
    progress.total.store(frames as u64, SeqCst);
    // The chosen cover goes into the file, where galleries and file managers look for it.
    let cover = match p.cover {
        Some(at) if !["gif", "clear"].contains(&s.codec.as_str()) => Some(still(p, studies, at, s.short.min(720), false)?),
        _ => None,
    };
    let mut renderer = Renderer::with(s.codec == "hdr")?;
    renderer.clear = s.codec == "clear";
    let mut pool = FramePool::new(size);
    pool.keep = s.codec == "hdr";
    pool.studies = studies.clone();
    let (tx, rx) = sync_channel::<Frame>(3);
    let (p2, sounds2, s2, tmp2, prog2) = (p.clone(), sounds.clone(), s.clone(), tmp.to_path_buf(), progress.clone());
    let encoder = std::thread::Builder::new()
        .name("encode".into())
        .spawn(move || {
            if s2.codec == "gif" { moving_picture(&s2, &tmp2, size, frames, rx, &prog2) } else { encode(&p2, &sounds2, &s2, &tmp2, size, frames, rx, &prog2, cover) }
        })
        .map_err(err("cannot start the encoder"))?;
    let mut failure = None;
    // The graphics chip finishes one picture while the next is decoded and painted.
    let mut leaving = std::collections::VecDeque::new();
    for i in 0..=frames {
        if progress.cancel.load(SeqCst) {
            failure = Some(CANCELLED.to_string());
            break;
        }
        let mut one = || -> Res<bool> {
            if i < frames {
                let errors = renderer.paint(p, from + i * step, size, &mut pool, step)?;
                // A skipped layer would silently change the film, so any error is fatal here.
                if let Some(e) = errors.into_iter().next() {
                    return Err(e);
                }
                leaving.push_back(renderer.send_out()?);
            }
            let ahead = if i < frames && strain::memory() < 2 { AHEAD } else { 0 };
            while leaving.len() > ahead {
                let f = renderer.receive(leaving.pop_front().unwrap())?;
                if tx.send(f).is_err() {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        match one() {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }
    drop(tx);
    let done = encoder.join().map_err(|_| "the encoder stopped unexpectedly".to_string())?;
    match failure {
        Some(e) => Err(e),
        None => done,
    }
}

pub(crate) struct VideoOut {
    pub enc: ff::encoder::video::Encoder,
    pub pixels: ff::format::Pixel,
    name: String,
}

/// Whether an encoder is one of the operating system.
pub fn system(name: &str) -> bool {
    ["_mediacodec", "_videotoolbox", "_mf"].iter().any(|e| name.ends_with(e))
}

const HEVC: &[&str] = &["hevc_nvenc", "hevc_mediacodec", "hevc_videotoolbox", "hevc_mf", "libx265"];

/// Whether an encoder starts in ten bits. Some phones have one that does not take such pictures,
/// and the one of Windows never does. Tried once.
pub fn hdr() -> bool {
    static CAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAN.get_or_init(|| {
        let s = Settings { path: PathBuf::new(), short: 720, fps: 30, quality: "balanced".into(), codec: "hdr".into(), at: 0, part: None, megabits: None, clear: false };
        open_video(&s, (1280, 720), false).is_ok()
    })
}

/// Whether videos can be made that are transparent where nothing is.
pub fn clear() -> bool {
    !cfg!(target_os = "android") && ff::encoder::find_by_name(CLEAR).is_some()
}
const CLEAR: &str = "prores_ks";

fn open_clear(s: &Settings, size: (u32, u32), global: bool) -> Res<VideoOut> {
    let codec = ff::encoder::find_by_name(CLEAR).ok_or("this version cannot make transparent videos")?;
    let pixels = ff::format::Pixel::YUVA444P10LE;
    let mut v = ff::codec::context::Context::new_with_codec(codec).encoder().video().map_err(err("encoder"))?;
    v.set_width(size.0);
    v.set_height(size.1);
    v.set_format(pixels);
    v.set_time_base((1, s.fps as i32));
    v.set_frame_rate(Some((s.fps as i32, 1)));
    v.set_colorspace(space(false));
    v.set_color_range(ff::color::Range::MPEG);
    v.set_color_primaries(ff::color::Primaries::BT709);
    v.set_color_transfer_characteristic(ff::color::TransferCharacteristic::BT709);
    v.set_threading(ff::threading::Config { kind: ff::threading::Type::Slice, count: 0 });
    // SAFETY: plain fields, set before the encoder is opened.
    unsafe {
        if global {
            (*v.as_mut_ptr()).flags |= ffi::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
        }
    }
    let mut o = ff::Dictionary::new();
    o.set("profile", "4444");
    o.set("vendor", "apl0"); // Some editors open no other.
    let enc = v.open_with(o).map_err(err("cannot start the video encoder"))?;
    Ok(VideoOut { enc, pixels, name: CLEAR.into() })
}

pub(crate) fn open_video(s: &Settings, size: (u32, u32), global: bool) -> Res<VideoOut> {
    if s.codec == "clear" {
        return open_clear(s, size, global);
    }
    let hdr = s.codec == "hdr";
    let hevc = s.codec == "hevc" || hdr;
    // Hardware first; each candidate must really open before it is used.
    let names: &[&str] = if hevc {
        HEVC
    } else {
        &["h264_nvenc", "h264_mediacodec", "h264_videotoolbox", "h264_mf", "libx264", "libopenh264"]
    };
    let mut last = "no video encoder is installed".to_string();
    for name in names {
        let Some(codec) = ff::encoder::find_by_name(name).filter(|_| !(hdr && name.ends_with("_mf"))) else { continue };
        // The encoders of phones, Macs and Windows reliably take only interleaved chroma.
        use ff::format::Pixel;
        let pixels = match (system(name), hdr) {
            (true, false) => Pixel::NV12,
            (false, false) => Pixel::YUV420P,
            (_, true) if *name == "libx265" => Pixel::YUV420P10LE,
            (_, true) => Pixel::P010LE,
        };
        let mut v = ff::codec::context::Context::new_with_codec(codec).encoder().video().map_err(err("encoder"))?;
        v.set_width(size.0);
        v.set_height(size.1);
        v.set_format(pixels);
        v.set_time_base((1, s.fps as i32));
        v.set_frame_rate(Some((s.fps as i32, 1)));
        v.set_gop(s.fps * 2);
        v.set_colorspace(space(hdr));
        v.set_color_range(ff::color::Range::MPEG);
        v.set_color_primaries(if hdr { ff::color::Primaries::BT2020 } else { ff::color::Primaries::BT709 });
        v.set_color_transfer_characteristic(if hdr { ff::color::TransferCharacteristic::ARIB_STD_B67 } else { ff::color::TransferCharacteristic::BT709 });
        let (crf, bpp) = match s.quality.as_str() {
            "small" => ("27", 0.05),
            "best" => ("17", 0.2),
            _ => ("21", 0.1),
        };
        let mut o = ff::Dictionary::new();
        if hdr {
            o.set("profile", "main10");
        }
        let own = s.megabits.map(|m| (m * 1e6) as usize);
        if let Some(rate) = own {
            v.set_bit_rate(rate);
            v.set_max_bit_rate(rate * 3 / 2);
            // SAFETY: a plain number, set before the encoder is opened.
            unsafe { (*v.as_mut_ptr()).rc_buffer_size = (rate * 2).min(i32::MAX as usize) as i32 };
        }
        if name.starts_with("libx26") {
            o.set("preset", "veryfast");
            if own.is_none() {
                o.set("crf", crf);
            }
            if hevc {
                o.set("x265-params", "log-level=error");
            }
        } else if name.ends_with("nvenc") {
            o.set("preset", "p4");
            o.set("rc", "vbr");
            if own.is_none() {
                o.set("cq", crf);
            }
        } else {
            // Without graphics hardware a Mac encodes with its processor.
            o.set("allow_sw", "1");
            v.set_bit_rate(own.unwrap_or((size.0 as f64 * size.1 as f64 * s.fps as f64 * bpp) as usize));
        }
        unsafe {
            if hevc {
                // 'hvc1' is the tag Apple players require.
                (*v.as_mut_ptr()).codec_tag = u32::from_le_bytes(*b"hvc1");
            }
            if global && !name.ends_with("mediacodec") {
                (*v.as_mut_ptr()).flags |= ffi::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
            }
        }
        match v.open_with(o) {
            Ok(enc) => return Ok(VideoOut { enc, pixels, name: name.to_string() }),
            Err(e) => last = format!("cannot start the video encoder: {e}"),
        }
    }
    Err(if hdr { format!("this device cannot make HDR video; choose HEVC instead ({last})") } else { last })
}

fn space(hdr: bool) -> ff::color::Space {
    if hdr { ff::color::Space::BT2020NCL } else { ff::color::Space::BT709 }
}

#[allow(clippy::too_many_arguments)]
fn encode(p: &Project, sounds: &Sounds, s: &Settings, tmp: &Path, size: (u32, u32), frames: i64, rx: Receiver<Frame>, progress: &Progress, cover: Option<(Vec<u8>, (u32, u32))>) -> Res<String> {
    let mut out = ff::format::output_as(tmp, if s.codec == "clear" { "mov" } else { "mp4" }).map_err(err("cannot write to that folder"))?;
    let global = out.format().flags().contains(ff::format::flag::Flags::GLOBAL_HEADER);
    let VideoOut { enc: mut video, pixels, name } = open_video(s, size, global)?;
    let vtb = ff::Rational(1, s.fps as i32);
    out.add_stream_with(&video).map_err(err("encoder"))?.set_time_base(vtb);

    let mut sound = SoundOut::open(&mut out, global)?;
    if let Some((_, (w, h))) = &cover {
        // SAFETY: the stream is new and belongs to `out`, whose header is not written yet.
        unsafe {
            let st = ffi::avformat_new_stream(out.as_mut_ptr(), std::ptr::null());
            let st = st.as_mut().ok_or("not enough memory")?;
            st.disposition = ffi::AV_DISPOSITION_ATTACHED_PIC as i32;
            let c = &mut *st.codecpar;
            c.codec_type = ffi::AVMediaType::AVMEDIA_TYPE_VIDEO;
            c.codec_id = ffi::AVCodecID::AV_CODEC_ID_PNG;
            (c.width, c.height) = (*w as i32, *h as i32);
        }
    }
    let mut o = ff::Dictionary::new();
    o.set("movflags", "+faststart");
    drop(out.write_header_with(o).map_err(err("cannot write the video"))?);
    let bases = [out.stream(0).unwrap().time_base(), out.stream(1).unwrap().time_base()];

    if let Some((png, _)) = &cover {
        let mut pkt = ff::Packet::copy(png);
        pkt.set_stream(2);
        pkt.set_pts(Some(0));
        pkt.set_dts(Some(0));
        pkt.set_flags(ff::packet::Flags::KEY);
        pkt.write_interleaved(&mut out).map_err(err("cannot write the cover"))?;
    }

    let hdr = s.codec == "hdr";
    let from = if hdr { ff::format::Pixel::RGBA64LE } else { ff::format::Pixel::RGBA };
    let mut sws = ff::software::scaling::Context::get(
        from, size.0, size.1, pixels, size.0, size.1,
        ff::software::scaling::Flags::BILINEAR | ff::software::scaling::Flags::ACCURATE_RND,
    )
    .map_err(err("encoder"))?;
    unsafe {
        let c = ffi::sws_getCoefficients(if hdr { ffi::SWS_CS_BT2020 } else { ffi::SWS_CS_ITU709 } as i32);
        ffi::sws_setColorspaceDetails(sws.as_mut_ptr(), c, 1, c, 0, 0, 1 << 16, 1 << 16);
    }

    let pcm = sounds.snapshot();
    let first = s.span(p).0 / SAMPLE;
    sound.begin(first);
    let total_samples = first + frames * (FLICKS / s.fps as i64) / SAMPLE;
    let mut rgba = ff::frame::Video::new(from, size.0, size.1);

    let mut n = 0i64;
    for mut f in rx {
        if s.codec == "clear" {
            // Colours are kept as they are, not darkened by how much shows through.
            for c in f.data.chunks_exact_mut(4).filter(|c| c[3] < 255) {
                let a = c[3].max(1) as u32;
                (0..3).for_each(|i| c[i] = ((c[i] as u32 * 255 + a / 2) / a).min(255) as u8);
            }
        }
        let stride = rgba.stride(0);
        for (d, l) in rgba.data_mut(0).chunks_mut(stride).zip(f.data.chunks(size.0 as usize * if hdr { 8 } else { 4 })) {
            d[..l.len()].copy_from_slice(l);
        }
        let mut yuv = ff::frame::Video::empty();
        sws.run(&rgba, &mut yuv).map_err(err("encoder"))?;
        yuv.set_pts(Some(n));
        yuv.set_color_range(ff::color::Range::MPEG);
        yuv.set_color_space(space(hdr));
        video.send_frame(&yuv).map_err(err("the video encoder failed"))?;
        drain(&mut video, &mut out, 0, vtb, bases[0])?;
        n += 1;
        let until = first + n * (FLICKS / s.fps as i64) / SAMPLE;
        sound.until(until, total_samples, &mut out, bases[1], |at, into| _ = audio::mix(p, &pcm, at, into))?;
        progress.done.store(n as u64, SeqCst);
    }
    if n < frames {
        // The renderer stopped early and reports why; the partial file is discarded.
        return Err(CANCELLED.into());
    }
    video.send_eof().map_err(err("encoder"))?;
    drain(&mut video, &mut out, 0, vtb, bases[0])?;
    sound.finish(&mut out, bases[1])?;
    out.write_trailer().map_err(err("cannot finish the video (is the disk full?)"))?;
    Ok(name)
}
