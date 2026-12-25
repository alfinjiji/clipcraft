//! Offline export: render → bounded queue → encode/mux. Writes a temporary file next to
//! the destination and renames it only after the container is finalised.

use crate::audio;
use crate::media::{FramePool, RATE, SAMPLE, Sounds};
use crate::model::*;
use crate::study::Studies;
use crate::render::{Frame, Renderer, fit_size};
use ffmpeg_next as ff;
use ff::ffi;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, sync_channel};

type Res<T> = Result<T, String>;
fn err<E: std::fmt::Display>(what: &'static str) -> impl Fn(E) -> String {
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
    /// "h264", "hevc", "hdr" (HEVC in 10 bits, HLG), "gif", "sound" or "picture".
    pub codec: String,
    /// The moment a picture shows.
    #[serde(default)]
    pub at: Time,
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
    if !(120..=2160).contains(&s.short) || !(1..=120).contains(&s.fps) || !["h264", "hevc", "hdr", "gif", "sound", "picture"].contains(&s.codec.as_str()) {
        return Err("unsupported export size, frame rate or format".into());
    }
    if s.codec == "gif" && (s.short > 720 || p.duration() > 60 * FLICKS) {
        return Err("a GIF can be at most 720 pixels high or wide and a minute long; choose a video format instead".into());
    }
    for c in p.tracks.iter().filter(|t| !(t.hidden && t.muted)).flat_map(|t| &t.clips) {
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
    let size = fit_size(p, s.short);
    let mut pool = FramePool::new(size);
    pool.studies = studies.clone();
    let at = p.snap(s.at).clamp(0, p.duration() - p.frame());
    let (f, errors) = Renderer::new()?.render(p, at, size, &mut pool, 0)?;
    if let Some(e) = errors.into_iter().next() {
        return Err(e);
    }
    let size = tiny_skia::IntSize::from_wh(f.width, f.height).ok_or("unsupported export size")?;
    let png = tiny_skia::Pixmap::from_vec(f.data, size).and_then(|p| p.encode_png().ok()).ok_or("the picture could not be made")?;
    std::fs::write(tmp, png).map_err(err("cannot save the picture"))?;
    Ok("png".into())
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
struct SoundOut {
    enc: ff::encoder::audio::Encoder,
    stream: usize,
    sample: i64,
    mixed: Vec<f32>,
}
const PLANAR: ff::format::Sample = ff::format::Sample::F32(ff::format::sample::Type::Planar);
const SOUND_BASE: ff::Rational = ff::Rational(1, RATE as i32);

impl SoundOut {
    fn open(out: &mut ff::format::context::Output, global: bool) -> Res<SoundOut> {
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
        Ok(SoundOut { enc, stream, sample: 0, mixed: vec![0.0; chunk * 2] })
    }
    fn until(&mut self, p: &Project, pcm: &crate::sound::Bank, end: i64, last: i64, out: &mut ff::format::context::Output, to: ff::Rational) -> Res<()> {
        while self.sample < end.min(last) {
            audio::mix(p, pcm, self.sample, &mut self.mixed);
            let len = (self.mixed.len() / 2).min((last - self.sample) as usize);
            let mut af = ff::frame::Audio::new(PLANAR, len, ff::ChannelLayout::STEREO);
            af.set_rate(RATE);
            af.set_pts(Some(self.sample));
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
    fn finish(&mut self, out: &mut ff::format::context::Output, to: ff::Rational) -> Res<()> {
        self.enc.send_eof().map_err(err("encoder"))?;
        drain(&mut self.enc, out, self.stream, SOUND_BASE, to)
    }
}

fn drain(enc: &mut ff::encoder::Encoder, out: &mut ff::format::context::Output, i: usize, tb: ff::Rational, to: ff::Rational) -> Res<()> {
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

fn sound_only(p: &Project, sounds: &Sounds, progress: &Progress, tmp: &Path) -> Res<String> {
    let mut out = ff::format::output_as(tmp, "mp4").map_err(err("cannot write to that folder"))?;
    let global = out.format().flags().contains(ff::format::flag::Flags::GLOBAL_HEADER);
    let mut sound = SoundOut::open(&mut out, global)?;
    out.write_header().map_err(err("cannot write the sound"))?;
    let to = out.stream(0).unwrap().time_base();
    let (pcm, last) = (sounds.snapshot(), p.duration() / SAMPLE);
    progress.total.store(last as u64, SeqCst);
    while sound.sample < last {
        if progress.cancel.load(SeqCst) {
            return Err(CANCELLED.into());
        }
        let end = sound.sample + RATE as i64;
        sound.until(p, &pcm, end, last, &mut out, to)?;
        progress.done.store(sound.sample as u64, SeqCst);
    }
    sound.finish(&mut out, to)?;
    out.write_trailer().map_err(err("cannot finish the file (is the disk full?)"))?;
    Ok("aac".into())
}

fn run(p: &Arc<Project>, sounds: &Sounds, studies: &Studies, s: &Settings, progress: &Arc<Progress>, tmp: &Path) -> Res<String> {
    match s.codec.as_str() {
        "picture" => return picture(p, studies, s, tmp),
        "sound" => return sound_only(p, sounds, progress, tmp),
        _ => {}
    }
    let size = fit_size(p, s.short);
    let step = FLICKS / s.fps as i64;
    let frames = (p.duration() + step - 1) / step;
    progress.total.store(frames as u64, SeqCst);
    let mut renderer = Renderer::with(s.codec == "hdr")?;
    let mut pool = FramePool::new(size);
    pool.keep = s.codec == "hdr";
    pool.studies = studies.clone();
    let (tx, rx) = sync_channel::<Frame>(3);
    let (p2, sounds2, s2, tmp2, prog2) = (p.clone(), sounds.clone(), s.clone(), tmp.to_path_buf(), progress.clone());
    let encoder = std::thread::Builder::new()
        .name("encode".into())
        .spawn(move || {
            if s2.codec == "gif" { moving_picture(&s2, &tmp2, size, frames, rx, &prog2) } else { encode(&p2, &sounds2, &s2, &tmp2, size, frames, rx, &prog2) }
        })
        .map_err(err("cannot start the encoder"))?;
    let mut failure = None;
    for i in 0..frames {
        if progress.cancel.load(SeqCst) {
            failure = Some(CANCELLED.to_string());
            break;
        }
        match renderer.render(p, i * step, size, &mut pool, step) {
            // A skipped layer would silently change the film, so any error is fatal here.
            Ok((_, e)) if !e.is_empty() => failure = Some(e[0].clone()),
            Ok((f, _)) => {
                if tx.send(f).is_err() {
                    break;
                }
            }
            Err(e) => failure = Some(e),
        }
        if failure.is_some() {
            break;
        }
    }
    drop(tx);
    let done = encoder.join().map_err(|_| "the encoder stopped unexpectedly".to_string())?;
    match failure {
        Some(e) => Err(e),
        None => done,
    }
}

struct VideoOut {
    enc: ff::encoder::video::Encoder,
    pixels: ff::format::Pixel,
    name: String,
}

/// Whether an encoder is one of the operating system.
pub fn system(name: &str) -> bool {
    ["_mediacodec", "_videotoolbox", "_mf"].iter().any(|e| name.ends_with(e))
}

const HEVC: &[&str] = &["hevc_nvenc", "hevc_mediacodec", "hevc_videotoolbox", "hevc_mf", "libx265"];

/// Whether an encoder is there that may take ten bits. The one of Windows never does.
pub fn hdr() -> bool {
    HEVC.iter().any(|n| !n.ends_with("_mf") && ff::encoder::find_by_name(n).is_some())
}

fn open_video(s: &Settings, size: (u32, u32), global: bool) -> Res<VideoOut> {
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
        if name.starts_with("libx26") {
            o.set("preset", "veryfast");
            o.set("crf", crf);
            if hevc {
                o.set("x265-params", "log-level=error");
            }
        } else if name.ends_with("nvenc") {
            o.set("preset", "p4");
            o.set("rc", "vbr");
            o.set("cq", crf);
        } else {
            // Without graphics hardware a Mac encodes with its processor.
            o.set("allow_sw", "1");
            v.set_bit_rate((size.0 as f64 * size.1 as f64 * s.fps as f64 * bpp) as usize);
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
fn encode(p: &Project, sounds: &Sounds, s: &Settings, tmp: &Path, size: (u32, u32), frames: i64, rx: Receiver<Frame>, progress: &Progress) -> Res<String> {
    let mut out = ff::format::output_as(tmp, "mp4").map_err(err("cannot write to that folder"))?;
    let global = out.format().flags().contains(ff::format::flag::Flags::GLOBAL_HEADER);
    let VideoOut { enc: mut video, pixels, name } = open_video(s, size, global)?;
    let vtb = ff::Rational(1, s.fps as i32);
    out.add_stream_with(&video).map_err(err("encoder"))?.set_time_base(vtb);

    let mut sound = SoundOut::open(&mut out, global)?;
    let mut o = ff::Dictionary::new();
    o.set("movflags", "+faststart");
    drop(out.write_header_with(o).map_err(err("cannot write the video"))?);
    let bases = [out.stream(0).unwrap().time_base(), out.stream(1).unwrap().time_base()];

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
    let total_samples = frames * (FLICKS / s.fps as i64) / SAMPLE;
    let mut rgba = ff::frame::Video::new(from, size.0, size.1);

    let mut n = 0i64;
    for f in rx {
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
        let until = n * (FLICKS / s.fps as i64) / SAMPLE;
        sound.until(p, &pcm, until, total_samples, &mut out, bases[1])?;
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
