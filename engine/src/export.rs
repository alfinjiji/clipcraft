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
    /// "h264" or "hevc".
    pub codec: String,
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
    if !(120..=2160).contains(&s.short) || !(1..=120).contains(&s.fps) {
        return Err("unsupported export size or frame rate".into());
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

fn run(p: &Arc<Project>, sounds: &Sounds, studies: &Studies, s: &Settings, progress: &Arc<Progress>, tmp: &Path) -> Res<String> {
    let size = fit_size(p, s.short);
    let step = FLICKS / s.fps as i64;
    let frames = (p.duration() + step - 1) / step;
    progress.total.store(frames as u64, SeqCst);
    let mut renderer = Renderer::new()?;
    let mut pool = FramePool::new(size);
    pool.studies = studies.clone();
    let (tx, rx) = sync_channel::<Frame>(3);
    let (p2, sounds2, s2, tmp2, prog2) = (p.clone(), sounds.clone(), s.clone(), tmp.to_path_buf(), progress.clone());
    let encoder = std::thread::Builder::new()
        .name("encode".into())
        .spawn(move || encode(&p2, &sounds2, &s2, &tmp2, size, frames, rx, &prog2))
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

fn open_video(s: &Settings, size: (u32, u32), global: bool) -> Res<VideoOut> {
    let hevc = s.codec == "hevc";
    // Hardware first; each candidate must really open before it is used.
    let names: &[&str] = if hevc {
        &["hevc_nvenc", "hevc_mediacodec", "libx265"]
    } else {
        &["h264_nvenc", "h264_mediacodec", "libx264", "libopenh264"]
    };
    let mut last = "no video encoder is installed".to_string();
    for name in names {
        let Some(codec) = ff::encoder::find_by_name(name) else { continue };
        // Phone encoders reliably take only interleaved chroma.
        let pixels = if name.ends_with("mediacodec") { ff::format::Pixel::NV12 } else { ff::format::Pixel::YUV420P };
        let mut v = ff::codec::context::Context::new_with_codec(codec).encoder().video().map_err(err("encoder"))?;
        v.set_width(size.0);
        v.set_height(size.1);
        v.set_format(pixels);
        v.set_time_base((1, s.fps as i32));
        v.set_frame_rate(Some((s.fps as i32, 1)));
        v.set_gop(s.fps * 2);
        v.set_colorspace(ff::color::Space::BT709);
        v.set_color_range(ff::color::Range::MPEG);
        v.set_color_primaries(ff::color::Primaries::BT709);
        v.set_color_transfer_characteristic(ff::color::TransferCharacteristic::BT709);
        let (crf, bpp) = match s.quality.as_str() {
            "small" => ("27", 0.05),
            "best" => ("17", 0.2),
            _ => ("21", 0.1),
        };
        let mut o = ff::Dictionary::new();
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
    Err(last)
}

#[allow(clippy::too_many_arguments)]
fn encode(p: &Project, sounds: &Sounds, s: &Settings, tmp: &Path, size: (u32, u32), frames: i64, rx: Receiver<Frame>, progress: &Progress) -> Res<String> {
    let mut out = ff::format::output_as(tmp, "mp4").map_err(err("cannot write to that folder"))?;
    let global = out.format().flags().contains(ff::format::flag::Flags::GLOBAL_HEADER);
    let VideoOut { enc: mut video, pixels, name } = open_video(s, size, global)?;
    let vtb = ff::Rational(1, s.fps as i32);
    out.add_stream_with(&video).map_err(err("encoder"))?.set_time_base(vtb);

    let codec = ff::encoder::find_by_name("aac").ok_or("no AAC encoder is installed")?;
    let mut a = ff::codec::context::Context::new_with_codec(codec).encoder().audio().map_err(err("encoder"))?;
    a.set_rate(RATE as i32);
    a.set_channel_layout(ff::ChannelLayout::STEREO);
    let planar = ff::format::Sample::F32(ff::format::sample::Type::Planar);
    a.set_format(planar);
    a.set_bit_rate(192_000);
    let atb = ff::Rational(1, RATE as i32);
    a.set_time_base(atb);
    if global {
        unsafe { (*a.as_mut_ptr()).flags |= ffi::AV_CODEC_FLAG_GLOBAL_HEADER as i32 };
    }
    let mut audio_enc = a.open().map_err(err("cannot start the audio encoder"))?;
    out.add_stream_with(&audio_enc).map_err(err("encoder"))?.set_time_base(atb);
    let mut o = ff::Dictionary::new();
    o.set("movflags", "+faststart");
    drop(out.write_header_with(o).map_err(err("cannot write the video"))?);
    let bases = [out.stream(0).unwrap().time_base(), out.stream(1).unwrap().time_base()];

    let mut sws = ff::software::scaling::Context::get(
        ff::format::Pixel::RGBA, size.0, size.1, pixels, size.0, size.1,
        ff::software::scaling::Flags::BILINEAR | ff::software::scaling::Flags::ACCURATE_RND,
    )
    .map_err(err("encoder"))?;
    unsafe {
        let c = ffi::sws_getCoefficients(ffi::SWS_CS_ITU709 as i32);
        ffi::sws_setColorspaceDetails(sws.as_mut_ptr(), c, 1, c, 0, 0, 1 << 16, 1 << 16);
    }

    let pcm = sounds.snapshot();
    let chunk = audio_enc.frame_size().max(1024) as usize;
    let total_samples = frames * (FLICKS / s.fps as i64) / SAMPLE;
    let mut sample = 0i64;
    let mut mixed = vec![0f32; chunk * 2];
    let mut rgba = ff::frame::Video::new(ff::format::Pixel::RGBA, size.0, size.1);

    fn drain(enc: &mut ff::encoder::Encoder, out: &mut ff::format::context::Output, i: usize, tb: ff::Rational, to: ff::Rational) -> Res<()> {
        let mut pkt = ff::Packet::empty();
        while enc.receive_packet(&mut pkt).is_ok() {
            pkt.set_stream(i);
            if i == 0 && pkt.duration() == 0 {
                pkt.set_duration(1);
            }
            pkt.rescale_ts(tb, to);
            pkt.write_interleaved(out).map_err(err("cannot write the video (is the disk full?)"))?;
        }
        Ok(())
    }

    let mut n = 0i64;
    for f in rx {
        let stride = rgba.stride(0);
        for (d, l) in rgba.data_mut(0).chunks_mut(stride).zip(f.data.chunks(size.0 as usize * 4)) {
            d[..l.len()].copy_from_slice(l);
        }
        let mut yuv = ff::frame::Video::empty();
        sws.run(&rgba, &mut yuv).map_err(err("encoder"))?;
        yuv.set_pts(Some(n));
        yuv.set_color_range(ff::color::Range::MPEG);
        yuv.set_color_space(ff::color::Space::BT709);
        video.send_frame(&yuv).map_err(err("the video encoder failed"))?;
        drain(&mut video, &mut out, 0, vtb, bases[0])?;
        n += 1;
        let until = n * (FLICKS / s.fps as i64) / SAMPLE;
        while sample < until.min(total_samples) {
            audio::mix(p, &pcm, sample, &mut mixed);
            let len = chunk.min((total_samples - sample) as usize);
            let mut af = ff::frame::Audio::new(planar, len, ff::ChannelLayout::STEREO);
            af.set_rate(RATE);
            af.set_pts(Some(sample));
            for ch in 0..2 {
                for (d, v) in af.plane_mut::<f32>(ch).iter_mut().zip(mixed.chunks(2)) {
                    *d = v[ch];
                }
            }
            audio_enc.send_frame(&af).map_err(err("the audio encoder failed"))?;
            drain(&mut audio_enc, &mut out, 1, atb, bases[1])?;
            sample += len as i64;
        }
        progress.done.store(n as u64, SeqCst);
    }
    if n < frames {
        // The renderer stopped early and reports why; the partial file is discarded.
        return Err(CANCELLED.into());
    }
    video.send_eof().map_err(err("encoder"))?;
    drain(&mut video, &mut out, 0, vtb, bases[0])?;
    audio_enc.send_eof().map_err(err("encoder"))?;
    drain(&mut audio_enc, &mut out, 1, atb, bases[1])?;
    out.write_trailer().map_err(err("cannot finish the video (is the disk full?)"))?;
    Ok(name)
}
