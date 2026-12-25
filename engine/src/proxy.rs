//! Light stand-ins for heavy videos, so that 4K footage plays smoothly in the preview.
//! Frame times match the original exactly. Exports never use them.

use crate::media;
use crate::model::*;
use ffmpeg_next as ff;
use std::path::{Path, PathBuf};

type Res<T> = Result<T, String>;

/// Short edge of a stand-in; also the largest preview it is good enough for.
pub const SHORT: u32 = 720;

pub fn path(cache: &Path, asset: &str) -> PathBuf {
    cache.join(format!("{asset}.proxy.mp4"))
}

/// Only pictures larger than Full HD are worth it.
pub fn wanted(a: &Asset) -> bool {
    a.kind == AssetKind::Video && a.width.min(a.height) > 1080
}

/// Makes the stand-in unless it exists. False if stopped early.
pub fn make(a: &Asset, cache: &Path, stop: &dyn Fn() -> bool) -> Res<bool> {
    let to = path(cache, &a.id);
    if to.exists() {
        return Ok(true);
    }
    let tmp = to.with_extension("tmp");
    let r = encode(a, &tmp, stop);
    match r {
        Ok(true) => std::fs::rename(&tmp, &to).map(|_| true).map_err(|e| format!("cannot write the cache: {e}")),
        other => {
            let _ = std::fs::remove_file(&tmp);
            other
        }
    }
}

fn encode(a: &Asset, tmp: &Path, stop: &dyn Fn() -> bool) -> Res<bool> {
    fn e<E: std::fmt::Display>(e: E) -> String {
        format!("cannot make a light copy for the preview: {e}")
    }
    use ff::format::Pixel;
    use ff::software::scaling::{Context, Flags};
    let k = SHORT as f64 / a.width.min(a.height) as f64;
    let even = |v: u32| ((v as f64 * k / 2.0).round() as u32 * 2).max(2);
    let (w, h) = (even(a.width), even(a.height));
    let base = ff::Rational(1, 90_000);

    let mut out = ff::format::output_as(tmp, "mp4").map_err(e)?;
    let mut opened = None;
    for name in ["libx264", "h264_mediacodec", "h264_videotoolbox", "h264_mf", "libopenh264"] {
        let Some(codec) = ff::encoder::find_by_name(name) else { continue };
        let pixels = if crate::export::system(name) { Pixel::NV12 } else { Pixel::YUV420P };
        let mut v = ff::codec::context::Context::new_with_codec(codec).encoder().video().map_err(e)?;
        v.set_width(w);
        v.set_height(h);
        v.set_format(pixels);
        v.set_time_base(base);
        v.set_frame_rate(Some((30, 1)));
        // Many whole pictures make jumping around quick.
        v.set_gop(12);
        v.set_max_b_frames(0);
        v.set_colorspace(ff::color::Space::BT709);
        v.set_color_range(ff::color::Range::MPEG);
        let mut o = ff::Dictionary::new();
        if name == "libx264" {
            o.set("preset", "ultrafast");
            o.set("tune", "fastdecode");
            o.set("crf", "20");
        } else {
            o.set("allow_sw", "1");
            v.set_bit_rate((w * h * 6) as usize);
        }
        if !name.ends_with("mediacodec") {
            unsafe { (*v.as_mut_ptr()).flags |= ff::ffi::AV_CODEC_FLAG_GLOBAL_HEADER as i32 };
        }
        if let Ok(v) = v.open_with(o) {
            opened = Some((v, pixels));
            break;
        }
    }
    let (mut enc, pixels) = opened.ok_or("no video encoder is installed")?;
    out.add_stream_with(&enc).map_err(e)?.set_time_base(base);
    out.write_header().map_err(e)?;
    let to = out.stream(0).ok_or("no stream")?.time_base();

    let mut sws: Option<(Context, u32, u32)> = None;
    let mut last = -1i64;
    let mut write = |enc: &mut ff::encoder::video::Encoder| -> Res<()> {
        let mut pkt = ff::Packet::empty();
        while enc.receive_packet(&mut pkt).is_ok() {
            pkt.set_stream(0);
            pkt.rescale_ts(base, to);
            pkt.write_interleaved(&mut out).map_err(e)?;
        }
        Ok(())
    };
    let whole = media::frames(&a.path, (w, h), 0, MAX_TIME, &mut |t, img| {
        let img = img.upright();
        let mut pts = (t as i128 * 90_000 / FLICKS as i128) as i64;
        // The first picture covers any gap before it, as it does in the original.
        if last < 0 {
            pts = 0;
        }
        if pts <= last {
            return Ok(true);
        }
        last = pts;
        if sws.as_ref().is_none_or(|s| (s.1, s.2) != (img.width, img.height)) {
            let mut c = Context::get(Pixel::RGBA, img.width, img.height, pixels, w, h, Flags::BILINEAR | Flags::ACCURATE_RND).map_err(e)?;
            unsafe {
                let m = ff::ffi::sws_getCoefficients(ff::ffi::SWS_CS_ITU709 as i32);
                ff::ffi::sws_setColorspaceDetails(c.as_mut_ptr(), m, 1, m, 0, 0, 1 << 16, 1 << 16);
            }
            sws = Some((c, img.width, img.height));
        }
        let mut rgba = ff::frame::Video::new(Pixel::RGBA, img.width, img.height);
        let stride = rgba.stride(0);
        for (d, l) in rgba.data_mut(0).chunks_mut(stride).zip(img.data.chunks(img.width as usize * 4)) {
            d[..l.len()].copy_from_slice(l);
        }
        let mut yuv = ff::frame::Video::empty();
        sws.as_mut().unwrap().0.run(&rgba, &mut yuv).map_err(e)?;
        yuv.set_pts(Some(pts));
        yuv.set_color_space(ff::color::Space::BT709);
        yuv.set_color_range(ff::color::Range::MPEG);
        enc.send_frame(&yuv).map_err(e)?;
        write(&mut enc)?;
        Ok(!stop())
    })?;
    if !whole || last < 0 {
        return Ok(false);
    }
    enc.send_eof().map_err(e)?;
    write(&mut enc)?;
    out.write_trailer().map_err(e)?;
    Ok(true)
}
