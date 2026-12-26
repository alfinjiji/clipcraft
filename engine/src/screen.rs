//! Records the screen into a video file. On Windows and X11 this looks at the screen itself; on
//! Wayland the app's window is given pictures by the desktop and pushes them here. Android has its
//! own recorder.

use crate::export::{self, Settings, SoundOut, VideoOut, drain, err};
use crate::media::{self, SAMPLE};
use crate::model::*;
use crate::player::Shared;
use crate::record::Recording;
use ff::ffi;
use ffmpeg_next as ff;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Res<T> = Result<T, String>;

const FPS: u32 = 30;
/// Long enough for a lesson, short enough not to fill a disk unnoticed.
const MAX_SECONDS: u64 = 3 * 3600;
const MAX_SIDE: u32 = 16_384;

/// What the screen shows. Four bytes for each pixel, the last without meaning.
#[derive(Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Blue comes first; red otherwise.
    pub blue: bool,
    pub data: Vec<u8>,
}

trait Source {
    /// Fills in what the screen shows now. False if nothing changed.
    fn grab(&mut self, to: &mut Picture) -> Res<bool>;
}

// ---------------------------------------------------------------- pushed by the desktop

#[derive(Default)]
struct Pushed {
    newest: Option<Picture>,
    ended: bool,
}
static PUSHED: Mutex<Pushed> = Mutex::new(Pushed { newest: None, ended: false });

/// Takes a picture from the desktop, or with `None` the news that it stopped giving any.
pub fn push(p: Option<(&[u8], usize, u32, u32, bool)>) {
    let mut to = PUSHED.lock().unwrap();
    let Some((data, stride, width, height, blue)) = p else {
        to.ended = true;
        return;
    };
    let row = width as usize * 4;
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) || stride < row || data.len() < stride * (height as usize - 1) + row {
        return;
    }
    let mut buf = to.newest.take().map(|p| p.data).unwrap_or_default();
    buf.clear();
    data.chunks(stride).take(height as usize).for_each(|l| buf.extend_from_slice(&l[..row]));
    *to = Pushed { newest: Some(Picture { width, height, blue, data: buf }), ended: false };
}

struct FromDesktop;
impl Source for FromDesktop {
    fn grab(&mut self, to: &mut Picture) -> Res<bool> {
        let mut p = PUSHED.lock().unwrap();
        match p.newest.take() {
            Some(new) => *to = new,
            None if p.ended => return Err("the desktop ended the recording".into()),
            None => return Ok(false),
        }
        Ok(true)
    }
}

// ---------------------------------------------------------------- X11

#[cfg(target_os = "linux")]
mod own {
    use super::*;
    use x11rb::connection::Connection;
    use x11rb::protocol::{shm::ConnectionExt as _, xfixes::ConnectionExt as _, xproto::*};
    use x11rb::rust_connection::RustConnection;

    pub struct Screen {
        c: RustConnection,
        root: u32,
        width: u16,
        height: u16,
        /// Memory both sides see, which is much faster than sending.
        shared: Option<(u32, *mut u8)>,
        pointer: bool,
    }
    // SAFETY: the memory belongs to this value alone.
    unsafe impl Send for Screen {}

    pub fn there() -> bool {
        let set = |n: &str| std::env::var_os(n).is_some_and(|v| !v.is_empty());
        set("DISPLAY") && !set("WAYLAND_DISPLAY")
    }

    pub fn open() -> Res<Screen> {
        let e = |e: &dyn std::fmt::Display| format!("the screen cannot be seen: {e}");
        let (c, n) = x11rb::connect(None).map_err(|x| e(&x))?;
        let s = &c.setup().roots[n];
        let (root, width, height) = (s.root, s.width_in_pixels, s.height_in_pixels);
        let four = c.setup().pixmap_formats.iter().any(|f| f.depth == s.root_depth && f.bits_per_pixel == 32);
        if !four || s.root_depth < 24 || c.setup().image_byte_order != ImageOrder::LSB_FIRST {
            return Err("this screen has too few colours to be recorded".into());
        }
        let pointer = c.xfixes_query_version(5, 0).ok().and_then(|r| r.reply().ok()).is_some();
        let shared = c.shm_query_version().ok().and_then(|r| r.reply().ok()).and_then(|_| {
            let size = width as usize * height as usize * 4;
            // SAFETY: a new piece of memory of that size; marked to go away with its last user.
            unsafe {
                let id = libc::shmget(libc::IPC_PRIVATE, size, libc::IPC_CREAT | 0o600);
                if id < 0 {
                    return None;
                }
                let at = libc::shmat(id, std::ptr::null(), 0);
                let seg = c.generate_id().ok()?;
                let joined = at as isize != -1 && c.shm_attach(seg, id as u32, false).ok().is_some_and(|r| r.check().is_ok());
                libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut());
                if !joined {
                    if at as isize != -1 {
                        libc::shmdt(at);
                    }
                    return None;
                }
                Some((seg, at as *mut u8))
            }
        });
        Ok(Screen { c, root, width, height, shared, pointer })
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            if let Some((_, at)) = self.shared {
                // SAFETY: attached in `open`, used nowhere else.
                unsafe { libc::shmdt(at as *const _) };
            }
        }
    }

    impl Source for Screen {
        fn grab(&mut self, to: &mut Picture) -> Res<bool> {
            let e = |e: &dyn std::fmt::Display| format!("the screen cannot be seen any more: {e}");
            let (w, h) = (self.width, self.height);
            (to.width, to.height, to.blue) = (w as u32, h as u32, true);
            to.data.clear();
            let all = w as usize * h as usize * 4;
            if let Some((seg, at)) = self.shared {
                self.c.shm_get_image(self.root, 0, 0, w, h, !0, ImageFormat::Z_PIXMAP.into(), seg, 0).map_err(|x| e(&x))?.reply().map_err(|x| e(&x))?;
                // SAFETY: the server filled exactly this much and writes again only when asked.
                to.data.extend_from_slice(unsafe { std::slice::from_raw_parts(at, all) });
            } else {
                to.data = self.c.get_image(ImageFormat::Z_PIXMAP, self.root, 0, 0, w, h, !0).map_err(|x| e(&x))?.reply().map_err(|x| e(&x))?.data;
                to.data.resize(all, 0);
            }
            // The pointer is not part of the picture.
            if self.pointer && let Some(p) = self.c.xfixes_get_cursor_image().ok().and_then(|r| r.reply().ok()) {
                let (x0, y0) = (p.x as i32 - p.xhot as i32, p.y as i32 - p.yhot as i32);
                for (i, v) in p.cursor_image.iter().enumerate() {
                    let (x, y) = (x0 + (i % p.width.max(1) as usize) as i32, y0 + (i / p.width.max(1) as usize) as i32);
                    if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                        let at = (y as usize * w as usize + x as usize) * 4;
                        let c = v.to_le_bytes();
                        for (d, s) in to.data[at..at + 3].iter_mut().zip(c) {
                            *d = (s as u32 + *d as u32 * (255 - c[3] as u32) / 255).min(255) as u8;
                        }
                    }
                }
            }
            Ok(true)
        }
    }
}

// ---------------------------------------------------------------- Windows

#[cfg(windows)]
mod own {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub struct Screen {
        from: HDC,
        to: HDC,
        map: HBITMAP,
        old: HGDIOBJ,
        bits: *const u8,
        width: i32,
        height: i32,
    }

    pub fn there() -> bool {
        true
    }

    pub fn open() -> Res<Screen> {
        // SAFETY: plain calls; everything made is checked and freed in `drop`.
        unsafe {
            let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            if !(1..=MAX_SIDE as i32).contains(&width) || !(1..=MAX_SIDE as i32).contains(&height) {
                return Err("no screen was found".into());
            }
            let from = GetDC(std::ptr::null_mut());
            let to = CreateCompatibleDC(from);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // from the top
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits = std::ptr::null_mut();
            let map = CreateDIBSection(from, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            let old = if map.is_null() { std::ptr::null_mut() } else { SelectObject(to, map) };
            let s = Screen { from, to, map, old, bits: bits as *const u8, width, height };
            if from.is_null() || to.is_null() || bits.is_null() { Err("the screen cannot be seen".into()) } else { Ok(s) }
        }
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            // SAFETY: made in `open`, freed once.
            unsafe {
                if !self.map.is_null() {
                    SelectObject(self.to, self.old);
                    DeleteObject(self.map);
                }
                DeleteDC(self.to);
                ReleaseDC(std::ptr::null_mut(), self.from);
            }
        }
    }

    impl Source for Screen {
        fn grab(&mut self, to: &mut Picture) -> Res<bool> {
            // SAFETY: `bits` holds width × height × 4 bytes as long as `map` lives.
            unsafe {
                // While Windows asks for a password there is nothing to see: keep the last picture.
                if BitBlt(self.to, 0, 0, self.width, self.height, self.from, 0, 0, SRCCOPY | CAPTUREBLT) == 0 {
                    return Ok(false);
                }
                let mut p: CURSORINFO = std::mem::zeroed();
                p.cbSize = size_of::<CURSORINFO>() as u32;
                if GetCursorInfo(&mut p) != 0 && p.flags & CURSOR_SHOWING != 0 {
                    let mut i: ICONINFO = std::mem::zeroed();
                    if GetIconInfo(p.hCursor, &mut i) != 0 {
                        DrawIconEx(self.to, p.ptScreenPos.x - i.xHotspot as i32, p.ptScreenPos.y - i.yHotspot as i32, p.hCursor, 0, 0, 0, std::ptr::null_mut(), DI_NORMAL);
                        DeleteObject(i.hbmMask);
                        if !i.hbmColor.is_null() {
                            DeleteObject(i.hbmColor);
                        }
                    }
                }
                GdiFlush();
                (to.width, to.height, to.blue) = (self.width as u32, self.height as u32, true);
                to.data.clear();
                to.data.extend_from_slice(std::slice::from_raw_parts(self.bits, self.width as usize * self.height as usize * 4));
            }
            Ok(true)
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod own {
    use super::*;
    pub struct Screen;
    pub fn there() -> bool {
        false
    }
    pub fn open() -> Res<Screen> {
        Err("the screen cannot be recorded here".into())
    }
    impl Source for Screen {
        fn grab(&mut self, _: &mut Picture) -> Res<bool> {
            Err("the screen cannot be recorded here".into())
        }
    }
}

/// Whether this can look at the screen without the desktop's help.
pub fn available() -> bool {
    own::there()
}

// ---------------------------------------------------------------- the file

#[derive(Default)]
struct State {
    stop: AtomicBool,
    /// Thousandths of a second since the first picture.
    millis: AtomicU64,
    ended: AtomicBool,
}

pub struct Capture {
    state: Arc<State>,
    thread: std::thread::JoinHandle<Res<()>>,
    /// The microphone.
    voice: Option<Recording>,
    pub path: PathBuf,
}

impl Capture {
    /// `pushed`: the desktop gives the pictures. `dir` is new and empty.
    pub fn start(dir: &Path, pushed: bool, sound: bool, shared: Arc<Shared>) -> Res<Capture> {
        // Opened here so that whatever is wrong is said at once.
        let mut source: Box<dyn Source + Send> = if pushed { Box::new(FromDesktop) } else { Box::new(Held(own::open()?)) };
        let voice = if sound { Some(Recording::start(dir.join("voice.wav"), shared, false)?) } else { None };
        let (path, state) = (dir.join("Screen.mp4"), Arc::new(State::default()));
        let (to, s) = (path.clone(), state.clone());
        let thread = std::thread::Builder::new()
            .name("screen".into())
            .spawn(move || {
                let r = write(&to, &mut *source, sound, &s);
                s.ended.store(true, SeqCst);
                r
            })
            .map_err(err("cannot start recording"))?;
        Ok(Capture { state, thread, voice, path })
    }

    /// Seconds recorded, and whether it ended by itself.
    pub fn status(&self) -> (f64, bool) {
        (self.state.millis.load(SeqCst) as f64 / 1000.0, self.state.ended.load(SeqCst))
    }

    /// Finishes the file. Takes a moment.
    pub fn stop(self) -> Res<PathBuf> {
        let voice = self.voice.map(|v| {
            let path = v.path.clone();
            (path, v.stop())
        });
        // The writer waits for this before it adds the sound.
        self.state.stop.store(true, SeqCst);
        let done = self.thread.join().unwrap_or(Err("the recording stopped unexpectedly".into()));
        *PUSHED.lock().unwrap() = Pushed::default();
        if let Some((path, _)) = voice {
            let _ = std::fs::remove_file(path);
        }
        done.map(|_| self.path)
    }
}

struct Held(own::Screen);
// SAFETY: moved once to the thread that uses it; nothing in it is tied to where it was made.
unsafe impl Send for Held {}
impl Source for Held {
    fn grab(&mut self, to: &mut Picture) -> Res<bool> {
        self.0.grab(to)
    }
}

fn write(to: &Path, from: &mut dyn Source, sound: bool, state: &State) -> Res<()> {
    let mut p = Picture::default();
    let began = Instant::now();
    while !from.grab(&mut p)? {
        if state.stop.load(SeqCst) {
            return Err("nothing was recorded".into());
        }
        if began.elapsed() > Duration::from_secs(20) {
            return Err("the desktop sends no picture".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // What the encoders of all systems take: even, and at most 4K.
    let k = (3840.0 / p.width.max(p.height) as f64).min(2160.0 / p.width.min(p.height) as f64).min(1.0);
    let side = |v: u32| (((v as f64 * k / 2.0).round() as u32) * 2).max(128);
    let (size, seen) = ((side(p.width), side(p.height)), (p.width, p.height));
    let settings = Settings { short: size.0.min(size.1), fps: FPS, quality: "best".into(), codec: "h264".into(), path: to.to_path_buf(), at: 0, part: None, megabits: None, clear: false };
    let mut out = ff::format::output_as(to, "mp4").map_err(err("cannot save the recording"))?;
    let global = out.format().flags().contains(ff::format::flag::Flags::GLOBAL_HEADER);
    let VideoOut { enc: mut video, pixels, .. } = export::open_video(&settings, size, global)?;
    let base = ff::Rational(1, FPS as i32);
    out.add_stream_with(&video).map_err(err("encoder"))?.set_time_base(base);
    let mut voice = if sound { Some(SoundOut::open(&mut out, global)?) } else { None };
    out.write_header().map_err(err("cannot save the recording"))?;
    let into = out.stream(0).ok_or("encoder")?.time_base();
    let format = if p.blue { ff::format::Pixel::BGRZ } else { ff::format::Pixel::RGBZ };
    let mut sws = ff::software::scaling::Context::get(format, seen.0, seen.1, pixels, size.0, size.1, ff::software::scaling::Flags::BILINEAR | ff::software::scaling::Flags::ACCURATE_RND)
        .map_err(err("encoder"))?;
    // SAFETY: the tables are constant and the context is alive.
    unsafe {
        let c = ffi::sws_getCoefficients(ffi::SWS_CS_ITU709 as i32);
        ffi::sws_setColorspaceDetails(sws.as_mut_ptr(), c, 1, c, 0, 0, 1 << 16, 1 << 16);
    }
    let mut rgb = ff::frame::Video::new(format, seen.0, seen.1);
    let began = Instant::now();
    let (mut last, mut changed) = (-1i64, true);
    let mut ended = Ok(());
    loop {
        let stop = state.stop.load(SeqCst) || ended.is_err() || began.elapsed().as_secs() >= MAX_SECONDS;
        let now = ((began.elapsed().as_secs_f64() * FPS as f64) as i64).max(last + 1);
        // A still screen needs few pictures, but the last one says how long it was.
        if changed || stop || now - last >= FPS as i64 / 2 {
            if changed {
                // A window may change its size meanwhile; the film cannot.
                let (stride, row) = (rgb.stride(0), seen.0.min(p.width) as usize * 4);
                let of = rgb.data_mut(0);
                for y in 0..seen.1 as usize {
                    let to = &mut of[y * stride..][..seen.0 as usize * 4];
                    to.fill(0);
                    if y < p.height as usize {
                        to[..row].copy_from_slice(&p.data[y * p.width as usize * 4..][..row]);
                    }
                }
            }
            let mut yuv = ff::frame::Video::empty();
            sws.run(&rgb, &mut yuv).map_err(err("encoder"))?;
            yuv.set_pts(Some(now));
            yuv.set_color_range(ff::color::Range::MPEG);
            yuv.set_color_space(ff::color::Space::BT709);
            video.send_frame(&yuv).map_err(err("the video encoder failed"))?;
            drain(&mut video, &mut out, 0, base, into)?;
            last = now;
        }
        state.millis.store(((now + 1) * 1000 / FPS as i64) as u64, SeqCst);
        if stop {
            break;
        }
        let next = Duration::from_secs_f64((now + 1) as f64 / FPS as f64);
        std::thread::sleep(next.saturating_sub(began.elapsed()));
        changed = match from.grab(&mut p) {
            Ok(new) => new,
            Err(e) => {
                ended = Err(e);
                false
            }
        };
    }
    video.send_eof().map_err(err("encoder"))?;
    drain(&mut video, &mut out, 0, base, into)?;
    if let Some(voice) = &mut voice {
        // The microphone goes on until somebody stops the recording.
        while !state.stop.load(SeqCst) {
            state.ended.store(true, SeqCst);
            std::thread::sleep(Duration::from_millis(20));
        }
        add_voice(voice, &to.with_file_name("voice.wav"), last + 1, &mut out)?;
    }
    out.write_trailer().map_err(err("cannot finish the recording (is the disk full?)"))
}

/// Puts the microphone's sound under `frames` pictures. Both ended together, so their ends meet.
fn add_voice(voice: &mut SoundOut, path: &Path, frames: i64, out: &mut ff::format::context::Output) -> Res<()> {
    let into = out.stream(1).ok_or("encoder")?.time_base();
    let dir = path.parent().ok_or("encoder")?;
    let pcm = media::probe(&path.to_string_lossy()).and_then(|mut a| {
        a.id = "voice".into();
        media::cache_audio(&a, dir)?;
        media::Pcm::load(&media::pcm_path(dir, &a.id))
    });
    let all = frames * (FLICKS / FPS as i64) / SAMPLE;
    // Without a sound from the microphone the pictures are still worth keeping.
    let heard = pcm.as_ref().map(|p| p.samples()).unwrap_or(&[]);
    let skip = heard.len() as i64 - all;
    voice.until(all, all, out, into, |at, to| {
        for (i, v) in to.chunks_mut(2).enumerate() {
            let s = usize::try_from(at + i as i64 + skip).ok().and_then(|i| heard.get(i)).copied().unwrap_or_default();
            (v[0], v[1]) = (s[0] as f32 / 32768.0, s[1] as f32 / 32768.0);
        }
    })?;
    voice.finish(out, into)?;
    drop(pcm);
    let _ = std::fs::remove_file(media::pcm_path(dir, "voice"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("clipcraft-screen-{}", new_id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn color(path: &Path, t: Time, x: u32, y: u32) -> [u8; 3] {
        let f = media::VideoDecoder::open(path.to_str().unwrap(), 4096, 4096).unwrap().frame_at(t).unwrap();
        let at = ((y * f.width + x) * 4) as usize;
        [f.data[at], f.data[at + 1], f.data[at + 2]]
    }

    #[test]
    fn pushed_pictures_become_a_video() {
        ff::init().unwrap();
        // Rubbish is not taken.
        push(Some((&[0; 16], 4, 2, 2, true)));
        push(Some((&[0; 16], 8, 0, 2, true)));
        push(Some((&[0; 16], 8, 2, 3, true)));
        assert!(PUSHED.lock().unwrap().newest.is_none());
        // Rows are longer than the picture is wide; an odd size; blue first.
        let paint = |c: [u8; 4], w: u32, h: u32| push(Some((&c.repeat((w as usize + 7) * h as usize), (w as usize + 7) * 4, w, h, true)));
        let d = dir();
        paint([200, 40, 20, 0], 641, 361);
        let state = Arc::new(State::default());
        let (to, s) = (d.join("Screen.mp4"), state.clone());
        let t = std::thread::spawn(move || write(&to, &mut FromDesktop, false, &s));
        // Waits until the film has shown the newest picture for this long, and answers with a moment in it.
        // Measured in the film: on a busy machine it lags behind the clock.
        let began = Instant::now();
        let shown = |millis: u64| {
            let wait = |done: &dyn Fn() -> bool| {
                while !done() {
                    assert!(!t.is_finished() && began.elapsed().as_secs() < 60, "the recording stopped");
                    std::thread::sleep(Duration::from_millis(2));
                }
            };
            wait(&|| PUSHED.lock().unwrap().newest.is_none() && state.millis.load(SeqCst) > 0);
            let end = state.millis.load(SeqCst) + millis;
            wait(&|| state.millis.load(SeqCst) >= end);
            let at = state.millis.load(SeqCst) as i64 - 500 / FPS as i64;
            at * (FLICKS / 1000)
        };
        let blue = shown(1000);
        paint([20, 40, 200, 0], 641, 361);
        let red = shown(500);
        // The window became smaller.
        paint([30, 200, 30, 0], 320, 200);
        let green = shown(500);
        push(None);
        t.join().unwrap().unwrap();
        let took = began.elapsed().as_secs_f64();
        let a = media::probe(d.join("Screen.mp4").to_str().unwrap()).unwrap();
        assert!((a.width.div_ceil(2), a.height.div_ceil(2)) == (321, 181) || (a.width, a.height) == (640, 360), "{a:?}");
        let (long, film) = (seconds(a.duration), state.millis.load(SeqCst) as f64 / 1000.0);
        assert!((long - film).abs() < 0.1 && (2.0..took + 0.1).contains(&long), "{long} of {film} in {took}");
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 14);
        let to = d.join("Screen.mp4");
        for (t, x, y, is) in [(blue, 300, 100, [20, 40, 200]), (red, 300, 100, [200, 40, 20]), (green, 100, 100, [30, 200, 30]), (green, 500, 300, [0; 3])] {
            let seen = color(&to, t, x, y);
            assert!(near(seen, is), "{seen:?} instead of {is:?} after {} seconds", seconds(t));
        }
        *PUSHED.lock().unwrap() = Pushed::default();
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_voice_ends_with_the_pictures() {
        ff::init().unwrap();
        let d = dir();
        // Two seconds, a tone in the second half; the pictures last 1.5 seconds.
        let rate = 48_000u32;
        let mut wav = crate::record::header(rate, 1, rate * 2 * 2);
        for i in 0..rate * 2 {
            let v = if i >= rate { ((i as f32 * 0.06).sin() * 12_000.0) as i16 } else { 0 };
            wav.extend(v.to_le_bytes());
        }
        std::fs::write(d.join("voice.wav"), wav).unwrap();
        struct Grey(u8);
        impl Source for Grey {
            fn grab(&mut self, to: &mut Picture) -> Res<bool> {
                self.0 = self.0.wrapping_add(3);
                *to = Picture { width: 320, height: 200, blue: false, data: [self.0, 90, 90, 0].repeat(320 * 200) };
                Ok(true)
            }
        }
        let state = Arc::new(State::default());
        let (to, s) = (d.join("Screen.mp4"), state.clone());
        let t = std::thread::spawn(move || write(&to, &mut Grey(0), true, &s));
        while state.millis.load(SeqCst) < 1500 && !t.is_finished() {
            std::thread::sleep(Duration::from_millis(5));
        }
        state.stop.store(true, SeqCst);
        t.join().unwrap().unwrap();
        let mut a = media::probe(d.join("Screen.mp4").to_str().unwrap()).unwrap();
        assert!(a.has_audio);
        a.id = "a".into();
        media::cache_audio(&a, &d).unwrap();
        let pcm = media::Pcm::load(&media::pcm_path(&d, "a")).unwrap();
        let s = pcm.samples();
        let begins = s.iter().position(|v| v[0].abs() > 3000).unwrap() as f64 / 48_000.0;
        let long = seconds(a.duration);
        assert!((long - 1.0 - begins).abs() < 0.06, "{begins} of {long}");
        drop(pcm); // Windows keeps files that are in use.
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Needs a screen that shows something: under Xvfb or on Windows.
    #[test]
    fn the_screen_itself_is_recorded() {
        ff::init().unwrap();
        let Some(mut s) = available().then(own::open) else { return eprintln!("no screen here") };
        if let Err(e) = &s {
            return eprintln!("{e}");
        }
        let s = s.as_mut().unwrap();
        let mut p = Picture::default();
        assert!(s.grab(&mut p).unwrap());
        assert_eq!(p.data.len(), (p.width * p.height * 4) as usize);
        let clock = Instant::now();
        for _ in 0..10 {
            s.grab(&mut p).unwrap();
        }
        eprintln!("{}x{} in {:?}, corner {:?}, middle {:?}", p.width, p.height, clock.elapsed() / 10, &p.data[..3], &p.data[p.data.len() / 2 + p.width as usize * 2..][..3]);
    }
}
