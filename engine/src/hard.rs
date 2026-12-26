//! Decoding by the graphics chip, or a phone's video hardware. Everything here may fail on a
//! machine nobody has tried, so nothing relies on it: a kind of video is first decoded both ways
//! and compared, any error goes on in software, and a driver that took the app down is not asked again.

use crate::media::{Image, VideoDecoder};
use ffmpeg_next as ff;
use ff::ffi;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, LazyLock, Mutex};

/// Pictures smaller than this are quicker in software.
const LEAST: u32 = 1280 * 720;
/// Chips decode only a few videos at once.
const MOST: usize = if cfg!(target_os = "android") { 3 } else { 6 };

static ON: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicUsize = AtomicUsize::new(0);
/// Says on disk that the hardware is being tried for the first time since the app started.
static FLAG: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Which way brings out a kind of video right, by codec, size and depth.
static KNOWN: LazyLock<Mutex<HashMap<Sort, Option<usize>>>> = LazyLock::new(Default::default);

type Sort = (u8, u32, u32, i32);

/// Lets hardware be used from now on, unless it ended the app the last time. Says whether it did.
pub fn allow(on: bool, flag: PathBuf) -> bool {
    let fell = flag.exists();
    ON.store(on && !fell, SeqCst);
    *FLAG.lock().unwrap() = Some(flag);
    fell
}

pub fn on() -> bool {
    ON.load(SeqCst)
}

/// Does something with the hardware that never went well before since the app started. While it
/// lasts, a file says so.
pub fn trying<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    static FINE: AtomicBool = AtomicBool::new(false);
    if FINE.load(SeqCst) {
        return work();
    }
    let _mark = Mark::new();
    let r = work();
    FINE.store(r.is_ok(), SeqCst);
    r
}

/// The file on disk, there as long as one of these is.
struct Mark;
static MARKS: Mutex<usize> = Mutex::new(0);
impl Mark {
    fn new() -> Mark {
        let mut n = MARKS.lock().unwrap();
        *n += 1;
        if let (1, Some(f)) = (*n, &*FLAG.lock().unwrap()) {
            let _ = std::fs::write(f, "");
        }
        Mark
    }
}
impl Drop for Mark {
    fn drop(&mut self) {
        let mut n = MARKS.lock().unwrap();
        *n -= 1;
        if let (0, Some(f)) = (*n, &*FLAG.lock().unwrap()) {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// The user turned it on or off.
pub fn choose(on: bool) {
    if let Some(f) = &*FLAG.lock().unwrap() {
        let _ = std::fs::remove_file(f);
    }
    ON.store(on, SeqCst);
}

/// How videos were decoded that were tried so far: nothing yet, or whether any went to the hardware.
pub fn works() -> Option<bool> {
    let k = KNOWN.lock().unwrap();
    (!k.is_empty()).then(|| k.values().any(|v| v.is_some()))
}

/// Held by a decoder for as long as it uses the hardware.
pub struct Pass(());
impl Pass {
    pub fn take() -> Option<Pass> {
        LIVE.fetch_update(SeqCst, SeqCst, |n| (n < MOST).then_some(n + 1)).ok().map(|_| Pass(()))
    }
}
impl Drop for Pass {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, SeqCst);
    }
}

/// How the hardware is reached: through FFmpeg's own decoder with one of `KINDS`, or a decoder by name.
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Way {
    Device(usize),
    Name(String),
}

/// The kinds of video that hardware may know, counted from 1; 0 is any other.
pub fn kind(id: ff::codec::Id) -> u8 {
    use ff::codec::Id;
    [Id::H264, Id::HEVC, Id::VP9, Id::AV1].iter().position(|i| *i == id).map_or(0, |i| i as u8 + 1)
}

/// The hardware fell over with such a video: it is not used for others like it.
pub fn distrust((kind, depth): (u8, i32), (w, h): (u32, u32)) {
    KNOWN.lock().unwrap().insert((kind, w, h, depth), None);
}

/// What FFmpeg calls the drivers of each system, and the pictures they give.
const KINDS: &[(ffi::AVHWDeviceType, ffi::AVPixelFormat)] = {
    use ffi::AVHWDeviceType::*;
    use ffi::AVPixelFormat::*;
    if cfg!(target_os = "linux") {
        &[(AV_HWDEVICE_TYPE_VAAPI, AV_PIX_FMT_VAAPI), (AV_HWDEVICE_TYPE_CUDA, AV_PIX_FMT_CUDA)]
    } else if cfg!(target_os = "windows") {
        &[(AV_HWDEVICE_TYPE_D3D11VA, AV_PIX_FMT_D3D11)]
    } else if cfg!(target_os = "macos") {
        &[(AV_HWDEVICE_TYPE_VIDEOTOOLBOX, AV_PIX_FMT_VIDEOTOOLBOX)]
    } else {
        &[]
    }
};

struct Device(*mut ffi::AVBufferRef);
unsafe impl Send for Device {}

/// The devices of this machine, opened once.
fn devices() -> Vec<(usize, *mut ffi::AVBufferRef)> {
    static OPEN: Mutex<Option<Vec<(usize, Device)>>> = Mutex::new(None);
    let mut open = OPEN.lock().unwrap();
    let list = open.get_or_insert_with(|| {
        let mut list = vec![];
        for (i, (kind, _)) in KINDS.iter().enumerate() {
            let mut d = std::ptr::null_mut();
            // Safety: makes a new reference that is kept until the app ends.
            if unsafe { ffi::av_hwdevice_ctx_create(&mut d, *kind, std::ptr::null(), std::ptr::null_mut(), 0) } >= 0 && !d.is_null() {
                list.push((i, Device(d)));
            }
        }
        list
    });
    list.iter().map(|(f, d)| (*f, d.0)).collect()
}

/// Picks the hardware's pictures if they are offered, otherwise what software would make.
unsafe extern "C" fn pick(ctx: *mut ffi::AVCodecContext, offered: *const ffi::AVPixelFormat) -> ffi::AVPixelFormat {
    // Safety: FFmpeg gives a list that ends with NONE, and `opaque` was set in `open`.
    unsafe {
        let wanted = (*ctx).opaque as usize as i32;
        let mut p = offered;
        while *p != ffi::AVPixelFormat::AV_PIX_FMT_NONE {
            if *p as i32 == wanted {
                return *p;
            }
            p = p.add(1);
        }
        ffi::avcodec_default_get_format(ctx, offered)
    }
}

/// Opens a decoder for this stream on the hardware.
pub fn open(parameters: ff::codec::Parameters, base: ff::Rational, way: &Way) -> Option<ff::decoder::Video> {
    let id = parameters.id();
    let mut ctx = ff::codec::context::Context::from_parameters(parameters).ok()?;
    unsafe { (*ctx.as_mut_ptr()).pkt_timebase = base.into() };
    match way {
        Way::Name(name) => ctx.decoder().open_as(ff::decoder::find_by_name(name)?).ok()?.video().ok(),
        Way::Device(i) => {
            let (_, format) = KINDS.get(*i)?;
            let device = devices().into_iter().find(|d| d.0 == *i)?.1;
            ctx.set_threading(ff::codec::threading::Config { kind: ff::codec::threading::Type::None, count: 1 });
            // Safety: the context owns the new reference; the callback only reads `opaque`.
            unsafe {
                let c = &mut *ctx.as_mut_ptr();
                c.hw_device_ctx = ffi::av_buffer_ref(device);
                c.opaque = *format as i32 as usize as *mut std::ffi::c_void;
                c.get_format = Some(pick);
            }
            ctx.decoder().open_as(ff::decoder::find(id)?).ok()?.video().ok()
        }
    }
}

/// The picture in ordinary memory. None if this is not from the hardware at all.
pub fn fetch(f: ff::frame::Video, way: &Way) -> Option<ff::frame::Video> {
    match way {
        // These are already in ordinary memory.
        Way::Name(_) => Some(f),
        Way::Device(i) => unsafe {
            let (_, format) = KINDS.get(*i)?;
            if (*f.as_ptr()).format != *format as i32 {
                return None;
            }
            let mut out = ff::frame::Video::empty();
            if ffi::av_hwframe_transfer_data(out.as_mut_ptr(), f.as_ptr(), 0) < 0 || ffi::av_frame_copy_props(out.as_mut_ptr(), f.as_ptr()) < 0 {
                return None;
            }
            Some(out)
        },
    }
}

/// How this machine might decode such a video.
fn ways(kind: u8) -> Vec<Way> {
    if kind == 0 {
        return vec![];
    }
    if cfg!(target_os = "android") {
        return vec![Way::Name(["h264", "hevc", "vp9", "av1"][kind as usize - 1].to_string() + "_mediacodec")];
    }
    if crate::reader::is_apart() {
        // Drivers are not let into this process, not even to ask which there are.
        return (0..KINDS.len()).map(Way::Device).collect();
    }
    devices().into_iter().map(|d| Way::Device(d.0)).collect()
}

/// The same moments and nearly the same pictures.
pub fn alike(a: &[(i64, Arc<Image>)], b: &[(i64, Arc<Image>)]) -> bool {
    !a.is_empty() && a.len() == b.len() && a.iter().zip(b).all(|((t, a), (u, b))| {
        // On average, and nowhere much: a wrong colour matrix or shifted lines show in one of them.
        let off = || a.data.iter().zip(&b.data).map(|(x, y)| x.abs_diff(*y));
        let (sum, far) = off().fold((0u64, 0usize), |(s, n), d| (s + d as u64, n + (d > 24) as usize));
        t == u && (a.width, a.height, a.quarter_turns) == (b.width, b.height, b.quarter_turns) && a.data.len() == b.data.len()
            && sum <= a.data.len() as u64 * 2 && far <= a.data.len() / 200
    })
}

/// Tries every way on the first pictures of this video, in their full size: made smaller, they may
/// look right although they are not. Which way is right, if any.
fn trial(path: &str, size: (u32, u32), id: u8) -> Option<usize> {
    (0..ways(id).len()).find(|i| {
        let Some(mut hard) = hardened(path, size, false, id, *i) else { return false };
        let Ok(mut soft) = VideoDecoder::open(path, size.0, size.1) else { return false };
        for n in 0..4 {
            // Two pictures at a time, since they may be large.
            match (hard.step().ok().flatten(), soft.step().ok().flatten()) {
                (Some((t, a)), Some((u, b))) => {
                    if !hard.is_hard() || !alike(&[(t, Arc::new(a))], &[(u, Arc::new(b))]) {
                        return false;
                    }
                }
                // Shorter than that.
                (None, None) => return n > 0 && hard.is_hard(),
                _ => return false,
            }
        }
        true
    })
}

fn hardened(path: &str, bound: (u32, u32), keep: bool, id: u8, way: usize) -> Option<VideoDecoder> {
    let pass = Pass::take()?;
    let mut d = VideoDecoder::open(path, bound.0, bound.1).ok()?;
    d.keep = keep;
    d.harden(ways(id).into_iter().nth(way)?, pass)
}

/// A decoder that uses the hardware if that is worth it and known to work here, else software.
pub fn decoder(path: &str, bound: (u32, u32), keep: bool) -> Result<VideoDecoder, String> {
    let mut soft = VideoDecoder::open(path, bound.0, bound.1)?;
    soft.keep = keep;
    let (id, depth) = soft.kind();
    // Phones hand over deep pictures in ways that differ from maker to maker.
    let deep = depth > 8 && cfg!(target_os = "android");
    if !ON.load(SeqCst) || soft.source.0 * soft.source.1 < LEAST || deep || id == 0 || LIVE.load(SeqCst) >= MOST {
        return Ok(soft);
    }
    let sort = (id, soft.source.0, soft.source.1, depth);
    let known = || KNOWN.lock().unwrap().get(&sort).copied();
    let way = known().unwrap_or_else(|| {
        static TRYING: Mutex<()> = Mutex::new(());
        let _turn = TRYING.lock().unwrap_or_else(|e| e.into_inner());
        known().unwrap_or_else(|| {
            let mark = Mark::new();
            let way = trial(path, soft.source, id);
            drop(mark);
            KNOWN.lock().unwrap().insert(sort, way);
            way
        })
    });
    Ok(way.and_then(|w| hardened(path, bound, keep, id, w)).unwrap_or(soft))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_picture_is_noticed() {
        let img = |f: &dyn Fn(usize) -> u8| Arc::new(Image::new(64, 64, 0, (0..64 * 64 * 4).map(f).collect()));
        let right = vec![(0, img(&|i| (i / 7 % 251) as u8)), (10, img(&|i| (i / 5 % 251) as u8))];
        assert!(alike(&right, &right));
        let nearly = vec![(0, img(&|i| (i / 7 % 251) as u8 + 1)), right[1].clone()];
        assert!(alike(&nearly, &right));
        // Green, late, or missing.
        assert!(!alike(&[(0, img(&|i| if i % 4 == 1 { 128 } else { 0 })), right[1].clone()], &right));
        assert!(!alike(&[right[0].clone(), (11, right[1].1.clone())], &right));
        assert!(!alike(&right[..1], &right) && !alike(&[], &[]));
    }

    #[test]
    fn after_a_crash_it_stays_off_until_chosen() {
        let flag = std::env::temp_dir().join(format!("clipcraft-hard-{}", crate::model::new_id()));
        assert!(!allow(false, flag.clone()));
        std::fs::write(&flag, "").unwrap();
        assert!(allow(true, flag.clone()));
        assert!(!ON.load(SeqCst));
        choose(false);
        assert!(!flag.exists() && !allow(false, flag));
    }
}
