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
    if ENGINE.get().is_some() {
        return std::ptr::null_mut();
    }
    let (d, c) = unsafe { (text(data), text(cache)) };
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
