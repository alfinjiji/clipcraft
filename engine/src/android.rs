//! Hands the Java environment to the libraries that need it.

use std::ffi::{CString, c_char, c_int, c_void};

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

unsafe extern "C" {
    fn av_jni_set_java_vm(vm: *mut c_void, log: *mut c_void) -> c_int;
}

/// The file problems are noted in, see `Problems.kt`.
static NOTES: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// From now on, errors in the engine are noted for the report the person can pass on.
pub fn note_problems(data: &std::path::Path) {
    let _ = NOTES.set(data.join("problems.txt"));
}

fn note(text: &str) {
    use std::io::Write;
    let Some(to) = NOTES.get() else { return };
    if std::fs::metadata(to).is_ok_and(|m| m.len() > 200_000) {
        return;
    }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(to) {
        let _ = writeln!(f, "{at} engine: {text}");
    }
}

/// Into the system's log.
pub fn log(text: &str) {
    let text = CString::new(text).unwrap_or_default();
    // SAFETY: both are strings that end with a zero.
    unsafe { __android_log_write(5, c"clipcraft".as_ptr(), text.as_ptr()) };
}

/// Call once, before `cc_init`.
/// # Safety
/// `vm` must be the process' JavaVM and `context` a global reference to an Android context.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_android_init(vm: *mut c_void, context: *mut c_void) {
    // Standard error goes nowhere on Android.
    std::panic::set_hook(Box::new(|p| {
        note(&p.to_string());
        let text = CString::new(p.to_string()).unwrap_or_default();
        unsafe { __android_log_write(6, c"clipcraft".as_ptr(), text.as_ptr()) };
    }));
    unsafe {
        ndk_context::initialize_android_context(vm, context);
        av_jni_set_java_vm(vm, std::ptr::null_mut());
    }
}
