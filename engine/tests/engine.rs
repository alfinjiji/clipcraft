//! End-to-end checks on real media, through the same JSON interface the app uses.
//! Needs the `ffmpeg` and `ffprobe` tools and any Vulkan device (software is fine).
//! Set CC_SHEETS=<dir> to also save rendered pictures for review.

use clipcraft_engine::api::Engine;
use clipcraft_engine::media::{FramePool, VideoDecoder};
use clipcraft_engine::model::*;
use clipcraft_engine::render::{Frame, Renderer};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

fn media() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        ffmpeg_next::init().unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let make = |name: &str, args: &[&str]| {
            if !dir.join(name).exists() {
                let ok = Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).arg(dir.join(name)).status().unwrap();
                assert!(ok.success(), "{name}");
            }
        };
        make("bars.mp4", &["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=4", "-f", "lavfi", "-i", "sine=440:r=48000:d=4",
            "-pix_fmt", "yuv420p", "-c:v", "libx264", "-g", "60", "-c:a", "aac", "-shortest"]);
        // Every frame has its own grey level, so a wrong frame is measurable.
        make("ramp.mp4", &["-f", "lavfi", "-i", "color=black:s=320x180:r=30:d=4,geq=lum='20+N*1.7':cb=128:cr=128",
            "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "10", "-g", "50", "-bf", "3"]);
        make("green.mp4", &["-f", "lavfi", "-i", "color=0x20c040:s=640x360:r=25:d=2", "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv", "-c:v", "libx264", "-crf", "8"]);
        make("still.png", &["-f", "lavfi", "-i", "mandelbrot=s=900x600", "-frames:v", "1"]);
        make("tone.mp3", &["-f", "lavfi", "-i", "sine=880:r=44100:d=5", "-c:a", "libmp3lame"]);
    });
    dir
}

struct App(Arc<Engine>, PathBuf);

impl App {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("clipcraft-{}", new_id()));
        App(Engine::new(dir.join("data"), dir.join("cache")).unwrap(), dir)
    }
    fn raw(&self, v: Value) -> Value {
        serde_json::from_str(&self.0.call(&v.to_string())).unwrap()
    }
    fn call(&self, v: Value) -> Value {
        let mut r = self.raw(v.clone());
        assert!(r.get("error").is_none(), "{v} -> {r}");
        r["ok"].take()
    }
    fn edit(&self, mut e: Value, op: &str) -> Value {
        e["op"] = json!(op);
        self.call(json!({ "cmd": "edit", "edit": e }))
    }
    fn wait(&self, kind: &str, n: usize) -> Vec<Value> {
        let (began, mut got) = (Instant::now(), vec![]);
        while got.len() < n {
            assert!(began.elapsed() < Duration::from_secs(120), "no {kind} event");
            let mut p = self.call(json!({ "cmd": "poll" }));
            for e in p["events"].as_array_mut().unwrap() {
                assert!(e["type"] == kind || !e["type"].as_str().unwrap().contains("failed"), "{e}");
                if e["type"] == kind {
                    got.push(e.take());
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        got
    }
    fn import(&self, names: &[&str]) -> Vec<String> {
        let paths: Vec<_> = names.iter().map(|n| media().join(n)).collect();
        self.call(json!({ "cmd": "import", "paths": paths }));
        self.wait("imported", names.len()).iter().map(|e| e["asset"].as_str().unwrap().into()).collect()
    }
}
impl Drop for App {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

/// What the 8-bit limited-range YUV actually stored in green.mp4 (142, 87, 63) decodes to.
const GREEN: [i32; 3] = [30, 190, 60];

fn pixel(f: &Frame, x: f32, y: f32) -> [i32; 3] {
    let i = ((y * f.height as f32) as usize * f.width as usize + (x * f.width as f32) as usize) * 4;
    [f.data[i] as i32, f.data[i + 1] as i32, f.data[i + 2] as i32]
}
fn close(a: [i32; 3], b: [i32; 3], by: i32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

fn ffprobe(p: &Path, entries: &str, stream: &str) -> String {
    let o = Command::new("ffprobe").args(["-v", "error", "-count_frames", "-select_streams", stream, "-show_entries", entries, "-of", "default=nw=1"]).arg(p).output().unwrap();
    assert!(o.stderr.is_empty(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn decoding_is_frame_exact_in_any_order() {
    let path = media().join("ramp.mp4");
    let grey = |d: &mut VideoDecoder, n: i64| {
        let i = d.frame_at(n * FLICKS / 30).unwrap();
        let mid = (i.height / 2 * i.width + i.width / 2) as usize * 4;
        i.data[mid] as i32
    };
    let mut d = VideoDecoder::open(path.to_str().unwrap(), 320, 180).unwrap();
    let forward: Vec<i32> = (0..119).map(|n| grey(&mut d, n)).collect();
    assert!(forward.windows(2).all(|w| w[1] > w[0]), "{forward:?}");
    for n in [90, 3, 61, 60, 59, 118, 0, 45, 46, 20] {
        assert_eq!(grey(&mut d, n), forward[n as usize], "frame {n}");
    }
}

#[test]
fn colours_survive_decode_render_and_export() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "c", "width": 640, "height": 360, "fps": 25 }));
    let a = app.import(&["green.mp4"]);
    let s = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let p: Project = serde_json::from_value(s["project"].clone()).unwrap();
    let mut r = Renderer::new().unwrap();
    let (f, e) = r.render(&p, 0, (640, 360), &mut FramePool::new((640, 360)), 0).unwrap();
    assert!(e.is_empty(), "{e:?}");
    assert!(close(pixel(&f, 0.5, 0.5), GREEN, 4), "{:?}", pixel(&f, 0.5, 0.5));

    let out = app.1.join("c.mp4");
    app.call(json!({ "cmd": "export", "settings": { "path": out, "short": 360, "fps": 25, "quality": "best", "codec": "h264" } }));
    app.wait("exported", 1);
    let mut d = VideoDecoder::open(out.to_str().unwrap(), 640, 360).unwrap();
    let i = d.frame_at(FLICKS).unwrap();
    let f = Frame { width: i.width, height: i.height, data: i.data.clone() };
    assert!(close(pixel(&f, 0.5, 0.5), GREEN, 6), "{:?}", pixel(&f, 0.5, 0.5));
}

/// Runs only with a sound device: `CC_SOUND=1 cargo test`. The microphone must hear a tone.
#[test]
fn voice_over_is_recorded_in_step_with_playback() {
    if std::env::var_os("CC_SOUND").is_none() {
        return;
    }
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "v", "width": 320, "height": 180, "fps": 30 }));
    // Without a film, recording starts at once and lands at the playhead.
    app.call(json!({ "cmd": "record", "silent": false }));
    std::thread::sleep(Duration::from_millis(1000));
    let s = app.call(json!({ "cmd": "stop_recording" }));
    let d = seconds(s["duration"].as_i64().unwrap());
    assert!((0.5..1.3).contains(&d), "{d}");
    app.call(json!({ "cmd": "undo" }));

    let a = app.import(&["bars.mp4"]);
    app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    app.call(json!({ "cmd": "seek", "t": FLICKS }));
    app.call(json!({ "cmd": "record", "silent": true }));
    std::thread::sleep(Duration::from_millis(1500));
    let p = app.call(json!({ "cmd": "poll" }));
    let heard = p["recording"].clone();
    let s = app.call(json!({ "cmd": "stop_recording" }));
    let voice = s["project"]["tracks"].as_array().unwrap().last().unwrap()["clips"][0].clone();
    let start = seconds(voice["start"].as_i64().unwrap());
    println!("start {start}, poll {} {heard}, {voice}", seconds(p["t"].as_i64().unwrap()));
    assert!((0.7..1.3).contains(&start), "{start}");
    // End of the recording and the playhead agree.
    let end = start + heard[0].as_f64().unwrap();
    assert!((end - seconds(p["t"].as_i64().unwrap())).abs() < 0.25, "{end}");
    app.wait("peaks", 1);
    let before = s["project"]["assets"].as_object().unwrap().len();
    app.call(json!({ "cmd": "record", "silent": true }));
    std::thread::sleep(Duration::from_millis(300));
    let s = app.call(json!({ "cmd": "stop_recording", "discard": true }));
    assert_eq!(s["project"]["assets"].as_object().unwrap().len(), before);
}

#[test]
fn speed_curves_cleaning_and_beats_reach_the_export() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "s", "width": 320, "height": 180, "fps": 30 }));
    let a = app.import(&["ramp.mp4", "tone.mp3"]);
    app.wait("peaks", 1);
    let v = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let clip = v["select"].clone();
    let s = app.edit(json!({ "clip": clip, "points": [[0.0, 4.0], [0.5, 4.0], [0.5001, 0.5], [1.0, 0.5]] }), "speed_curve");
    let d = s["duration"].as_i64().unwrap();
    let t = app.edit(json!({ "asset": a[1], "at": 0 }), "add_media")["select"].clone();
    app.edit(json!({ "clip": t, "patch": { "denoise": true } }), "props");
    app.edit(json!({ "clip": t, "speed": 1.5 }), "speed");
    app.edit(json!({ "clip": t, "end": d }), "trim");
    app.call(json!({ "cmd": "find_beats", "clip": t }));
    app.wait("beats", 1);
    let out = app.1.join("s.mp4");
    app.call(json!({ "cmd": "export", "settings": { "path": out, "short": 180, "fps": 30, "quality": "best", "codec": "h264" } }));
    app.wait("exported", 1);
    // ramp.mp4 brightens steadily, so brightness tells which source frame is shown.
    let mut film = VideoDecoder::open(out.to_str().unwrap(), 320, 180).unwrap();
    let mut source = VideoDecoder::open(media().join("ramp.mp4").to_str().unwrap(), 320, 180).unwrap();
    let grey = |d: &mut VideoDecoder, t: i64| {
        let i = d.frame_at(t).unwrap();
        i.data[(i.height / 2 * i.width + i.width / 2) as usize * 4] as i32
    };
    let p: Project = serde_json::from_value(app.call(json!({ "cmd": "state" }))["project"].clone()).unwrap();
    let c = p.clip(clip.as_str().unwrap()).unwrap();
    for i in 1..8 {
        let t = p.snap(d * i / 8);
        let (got, want) = (grey(&mut film, t), grey(&mut source, c.source_time(t)));
        assert!((got - want).abs() <= 5, "at {i}/8: {got} {want}");
    }
}

#[test]
fn whole_journey() {
    let app = App::new();
    let s = app.call(json!({ "cmd": "create", "name": "Trip", "width": 1920, "height": 1080, "fps": 30 }));
    let project = s["project"]["id"].as_str().unwrap().to_string();
    let a = app.import(&["bars.mp4", "still.png", "tone.mp3"]);
    // Thumbnails and waveform arrive for what supports them.
    let mut p = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let first = p["select"].as_str().unwrap().to_string();
    app.edit(json!({ "clip": first, "at": 2 * FLICKS }), "split");
    app.edit(json!({ "asset": a[1], "at": 60 * FLICKS }), "add_media");
    app.edit(json!({ "asset": a[2], "at": 0 }), "add_media");
    p = app.edit(json!({ "at": FLICKS / 2, "style": { "text": "Hello" }, "duration": FLICKS }), "add_text");
    assert_eq!(p["project"]["tracks"].as_array().unwrap().len(), 3);
    let main = p["project"]["tracks"][0]["clips"].as_array().unwrap().clone();
    assert_eq!(main.len(), 3);
    app.edit(json!({ "clip": main[2]["id"], "kind": "push", "duration": FLICKS / 2 }), "transition");
    let end = p["duration"].as_i64().unwrap();
    assert_eq!(end, 7 * FLICKS);

    // Playback advances in step with the wall clock.
    app.call(json!({ "cmd": "quality", "short": 240 }));
    app.call(json!({ "cmd": "seek", "t": FLICKS }));
    // The first frame waits for the graphics device; playback is judged after that.
    let shown = |more_than: u64| {
        let began = Instant::now();
        while app.0.player.shared.shown.load(std::sync::atomic::Ordering::SeqCst) <= more_than {
            assert!(began.elapsed() < Duration::from_secs(20), "no frames are drawn");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    shown(0);
    app.call(json!({ "cmd": "play" }));
    std::thread::sleep(Duration::from_millis(1500));
    let s = app.call(json!({ "cmd": "poll" }));
    let t = seconds(s["t"].as_i64().unwrap());
    assert!((2.3..2.7).contains(&t), "{t}");
    assert_eq!(s["errors"], json!([]));
    shown(5); // Counted from the start of playback.
    app.call(json!({ "cmd": "pause" }));

    let out = app.1.join("trip.mp4");
    let export = |codec: &str| json!({ "cmd": "export", "settings": { "path": out, "short": 480, "fps": 30, "quality": "small", "codec": codec } });
    app.call(export("h264"));
    assert!(app.raw(export("h264")).get("error").is_some(), "two exports at once");
    app.wait("exported", 1);
    let v = ffprobe(&out, "stream=codec_name,width,height,nb_read_frames,color_space,avg_frame_rate", "v");
    for x in ["codec_name=h264", "width=854", "height=480", "nb_read_frames=210", "color_space=bt709", "avg_frame_rate=30/1"] {
        assert!(v.contains(x), "{x} missing in {v}");
    }
    let d = ffprobe(&out, "stream=codec_name,duration", "a");
    assert!(d.contains("codec_name=aac") && d.contains("duration=7.0"), "{d}");

    // Cancelling leaves the earlier file alone and no debris.
    let before = std::fs::metadata(&out).unwrap().len();
    app.call(export("h264"));
    std::thread::sleep(Duration::from_millis(100));
    app.call(json!({ "cmd": "cancel_export" }));
    assert_eq!(app.wait("export_failed", 1)[0]["cancelled"], true);
    assert_eq!(std::fs::metadata(&out).unwrap().len(), before);
    assert!(!std::fs::read_dir(&app.1).unwrap().flatten().any(|f| f.path().extension().is_some_and(|x| x == "part")));

    let saved = app.call(json!({ "cmd": "state" }))["project"].take();
    app.call(json!({ "cmd": "close" }));
    let list = app.call(json!({ "cmd": "projects" }));
    assert!(Path::new(list[0]["cover"].as_str().unwrap()).exists());
    assert_eq!(app.call(json!({ "cmd": "open", "id": project }))["project"], saved);
    app.wait("peaks", 2);
}

#[test]
fn bad_input_is_refused_and_leaves_the_project_alone() {
    let app = App::new();
    assert!(app.raw(json!({ "cmd": "state" })).get("error").is_some());
    app.call(json!({ "cmd": "create", "name": "x", "width": 1920, "height": 1080, "fps": 30 }));
    let evil = app.1.join("evil.m3u8");
    std::fs::write(&evil, "#EXTM3U\n#EXTINF:1,\nfile:///etc/passwd\n").unwrap();
    let junk = app.1.join("junk.mp4");
    std::fs::write(&junk, vec![0x5a; 40_000]).unwrap();
    app.call(json!({ "cmd": "import", "paths": [evil, junk, "http://127.0.0.1:9/a.mp4", "/dev/zero", "concat:/etc/passwd"] }));
    assert_eq!(app.wait("import_failed", 5).len(), 5);
    let before = app.call(json!({ "cmd": "state" }));
    for e in [json!({ "op": "split", "clip": "nope", "at": 0 }), json!({ "op": "canvas", "width": 999_999, "height": 2 }), json!({ "op": "launch" })] {
        assert!(app.raw(json!({ "cmd": "edit", "edit": e })).get("error").is_some());
    }
    assert!(app.raw(json!({ "cmd": "open", "id": "../../etc" })).get("error").is_some());
    assert_eq!(app.call(json!({ "cmd": "state" })), before);
}

/// Every look must draw without errors and visibly differ from the plain picture.
#[test]
fn every_look_changes_the_picture() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "x", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["bars.mp4", "still.png"]);
    let first = app.edit(json!({ "asset": a[1], "at": 0 }), "add_media")["select"].clone();
    let s = app.edit(json!({ "asset": a[0], "at": 9 * FLICKS }), "add_media");
    let base: Project = serde_json::from_value(s["project"].clone()).unwrap();
    let mut r = Renderer::new().unwrap();
    let mut pool = FramePool::new((320, 180));
    let mut sheets: Vec<(String, Frame)> = vec![];
    let mut draw = |name: String, p: &Project, t: Time| -> Frame {
        p.validate().unwrap();
        let (f, e) = r.render(p, t, (320, 180), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{name}: {e:?}");
        sheets.push((name, Frame { width: f.width, height: f.height, data: f.data.clone() }));
        f
    };
    let differs = |a: &Frame, b: &Frame| a.data.iter().zip(&b.data).filter(|(a, b)| a.abs_diff(**b) > 6).count() > 300;
    let mut same = vec![];
    let mut check = |ok: bool, what: String| if !ok { same.push(what) };
    // Off any whole period of the time-based effects.
    let (t1, t2) = (FLICKS * 14 / 30, 3 * FLICKS);
    let plain = draw("plain".into(), &base, t1);
    let cut = draw("cut".into(), &base, t2);
    let id = first.as_str().unwrap();
    let with = |f: &dyn Fn(&mut Clip)| {
        let mut p = base.clone();
        let (t, c) = p.find(id).unwrap();
        f(&mut p.tracks[t].clips[c]);
        p
    };
    for (kind, list) in [("filter", FILTERS), ("effect", EFFECTS), ("mask", MASKS)] {
        for x in &list[1..] {
            let p = with(&|c| match kind {
                "filter" => c.props.filter = x.to_string(),
                "effect" => c.props.effect = x.to_string(),
                _ => c.props.mask = x.to_string(),
            });
            // Moving effects rest at some instants, so look at two.
            let seen = differs(&draw(format!("{kind} {x}"), &p, t1), &plain)
                || differs(&draw(format!("{kind} {x} later"), &p, t1 + FLICKS / 5), &plain);
            check(seen, format!("{kind} {x}"));
        }
    }
    for x in &ANIMS[1..] {
        let p = with(&|c| {
            c.props.anim_in = x.to_string();
            c.props.anim_in_time = FLICKS;
        });
        check(differs(&draw(format!("anim {x}"), &p, FLICKS / 5), &plain), format!("anim {x}"));
    }
    type Tweak = (&'static str, fn(&mut Props));
    let tweaks: [Tweak; 14] = [
        ("brightness", |p| p.brightness = 0.4), ("contrast", |p| p.contrast = 0.6), ("saturation", |p| p.saturation = -0.8),
        ("temperature", |p| p.temperature = 0.7), ("tint", |p| p.tint = 0.7), ("highlights", |p| p.highlights = -0.8),
        ("shadows", |p| p.shadows = 0.8), ("vignette", |p| p.vignette = 0.9), ("grain", |p| p.grain = 0.9), ("blur", |p| p.blur = 0.6),
        ("rotation", |p| p.rotation = 30.0), ("crop", |p| p.crop = [0.2, 0.2, 0.2, 0.2]), ("flip", |p| p.flip_h = true),
        ("chroma", |p| { p.chroma = true; p.chroma_color = [0.0, 0.0, 0.2]; p.chroma_range = 0.6 }),
    ];
    for (name, f) in tweaks {
        check(differs(&draw(name.into(), &with(&|c| f(&mut c.props)), t1), &plain), format!("{name}"));
    }
    for x in TRANSITIONS {
        let mut p = base.clone();
        p.tracks[0].clips[1].transition = Some(Transition { kind: x.to_string(), duration: FLICKS });
        check(differs(&draw(format!("transition {x}"), &p, t2 + FLICKS / 4), &cut), format!("transition {x}"));
    }
    for (i, x) in SHAPES.iter().enumerate() {
        let s = app.edit(json!({ "at": (20 + i as i64 * 4) * FLICKS, "shape": x, "color": [0.84, 0.93, 0.3, 1.0] }), "add_shape");
        let p: Project = serde_json::from_value(s["project"].clone()).unwrap();
        let f = draw(format!("shape {x}"), &p, (21 + i as i64 * 4) * FLICKS);
        check(f.data.chunks(4).filter(|c| c[1] > 150).count() > 100, format!("shape {x}"));
    }
    for (i, style) in [
        json!({ "text": "Plain title" }), json!({ "text": "Outline", "outline": 0.1, "outline_color": [0, 0, 0, 1], "color": [1, 0.9, 0.2, 1] }),
        json!({ "text": "Boxed", "background": [0.84, 0.93, 0.3, 1], "color": [0.1, 0.1, 0.1, 1] }),
        json!({ "text": "Two lines\nin italics", "italic": true, "bold": true, "shadow": 0.8 }), json!({ "text": "മലയാളം नमस्ते عربى" }),
    ].iter().enumerate() {
        let s = app.edit(json!({ "at": i as i64 * 4 * FLICKS / 8, "style": style, "duration": FLICKS / 3 }), "add_text");
        let p: Project = serde_json::from_value(s["project"].clone()).unwrap();
        let t = i as i64 * FLICKS / 2 + FLICKS / 10;
        check(differs(&draw(format!("text {i}"), &p, t), if t < 3 * FLICKS { &plain } else { &cut }), format!("text {i}"));
    }
    if let Ok(dir) = std::env::var("CC_SHEETS") {
        for (i, (n, f)) in sheets.iter().enumerate() {
            let size = tiny_skia::IntSize::from_wh(f.width, f.height).unwrap();
            let png = tiny_skia::Pixmap::from_vec(f.data.clone(), size).unwrap();
            png.save_png(Path::new(&dir).join(format!("{i:03} {n}.png"))).unwrap();
        }
    }
    assert!(same.is_empty(), "no visible change: {same:?}");
}
