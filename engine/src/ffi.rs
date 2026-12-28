//! C interface used by Dart (commands) and by the platform runner (preview texture).

use crate::api::Engine;
use crate::render::Frame;
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, OnceLock};

static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();

fn string(s: String) -> *mut c_char {
    CString::new(s).unwrap_or_default().into_raw()
}

unsafe fn text<'a>(p: *const c_char) -> &'a str {
    if p.is_null() { "" } else { unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("") }
}

/// Starts the engine once. Returns null on success or an error string to free.
/// # Safety
/// Both arguments must be valid NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_init(data: *const c_char, cache: *const c_char) -> *mut c_char {
    if let Some(e) = ENGINE.get() {
        // Phones may end the interface and start another one in the same process. Nobody waits
        // any more for what the one before had asked for.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            e.quit();
            e.call(r#"{"cmd":"close"}"#);
        }));
        return std::ptr::null_mut();
    }
    let (d, c) = unsafe { (text(data), text(cache)) };
    #[cfg(target_os = "android")]
    crate::android::note_problems(d.as_ref());
    match catch_unwind(|| Engine::new(d.into(), c.into())) {
        Ok(Ok(e)) => {
            let _ = ENGINE.set(e);
            std::ptr::null_mut()
        }
        Ok(Err(e)) => string(e),
        Err(_) => string("the engine failed to start".into()),
    }
}

/// Runs one JSON command. The result must be released with `cc_free`.
/// # Safety
/// `json` must be a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_call(json: *const c_char) -> *mut c_char {
    let t = unsafe { text(json) };
    let r = catch_unwind(AssertUnwindSafe(|| ENGINE.get().map(|e| e.call(t))));
    string(match r {
        Ok(Some(s)) => s,
        Ok(None) => r#"{"error":"the engine is not running"}"#.into(),
        Err(_) => r#"{"error":"something went wrong in the engine"}"#.into(),
    })
}

/// Ends the engine when the app is about to close.
#[unsafe(no_mangle)]
pub extern "C" fn cc_quit() {
    if let Some(e) = ENGINE.get() {
        let _ = catch_unwind(AssertUnwindSafe(|| e.quit()));
        // Threads of the libraries inside still run, and would crash when the data of those
        // libraries is taken apart. Everything is saved, so end at once instead.
        #[cfg(unix)]
        {
            extern "C" fn end() {
                // SAFETY: only ends the process.
                unsafe { libc::_exit(0) }
            }
            // SAFETY: the function above needs nothing and lives as long as the process.
            unsafe { libc::atexit(end) };
        }
    }
}

/// # Safety
/// `p` must come from this library and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_free(p: *mut c_char) {
    if !p.is_null() {
        drop(unsafe { CString::from_raw(p) });
    }
}

/// Registers the function called, from the preview thread, whenever a frame is ready.
#[unsafe(no_mangle)]
pub extern "C" fn cc_on_frame(f: Option<extern "C" fn(*mut c_void)>, user: *mut c_void) {
    if let (Some(e), Some(f)) = (ENGINE.get(), f) {
        let user = user as usize;
        *e.player.shared.on_frame.lock().unwrap() = Some(Box::new(move || f(user as *mut c_void)));
    }
}

/// Borrows the newest frame. Release the returned handle with `cc_frame_release`.
/// # Safety
/// The out pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_frame(data: *mut *const u8, w: *mut u32, h: *mut u32) -> *const c_void {
    let Some(f) = ENGINE.get().and_then(|e| e.player.shared.frame.lock().unwrap().clone()) else {
        return std::ptr::null();
    };
    unsafe {
        *data = f.data.as_ptr();
        *w = f.width;
        *h = f.height;
    }
    Arc::into_raw(f) as *const c_void
}

/// # Safety
/// `f` must be a handle from `cc_frame`, released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_frame_release(f: *const c_void) {
    if !f.is_null() {
        drop(unsafe { Arc::from_raw(f as *const Frame) });
    }
}

/// Takes a picture of the screen from the desktop: 4 bytes for each pixel, `blue` or red first. A
/// null picture says that no more will come.
/// # Safety
/// `data` must point to `stride * height` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_screen(data: *const u8, width: u32, height: u32, stride: u32, blue: bool) {
    let _ = catch_unwind(|| {
        crate::screen::push((!data.is_null()).then(|| {
            // SAFETY: promised by the caller.
            let all = unsafe { std::slice::from_raw_parts(data, stride as usize * height as usize) };
            (all, stride as usize, width, height, blue)
        }));
    });
}

/// Sets the window that the preview is drawn into straight from the graphics memory, or null for
/// none. When this returns, the one before is no longer used. False if frames have to be copied.
/// # Safety
/// `window` must be an `ANativeWindow` that lives until another one is set.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_window(window: *mut c_void, width: u32, height: u32) -> bool {
    let Some(e) = ENGINE.get() else { return false };
    let mut screen = e.player.shared.screen.lock().unwrap_or_else(|e| e.into_inner());
    match screen.as_mut().filter(|s| s.is(window)) {
        Some(s) => s.resize((width, height)),
        None => *screen = std::ptr::NonNull::new(window).map(|w| crate::render::Screen::new(w, (width, height))),
    }
    let there = screen.is_some();
    drop(screen);
    if there {
        e.player.refresh();
    }
    there
}

/// Whether frames go straight into the window now.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "C" fn cc_straight() -> bool {
    crate::hard::on() && ENGINE.get().is_some_and(|e| e.player.shared.screen.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| !s.failed))
}
