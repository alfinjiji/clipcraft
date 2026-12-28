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
    // On Windows the tests run on another computer than the one that built them.
    let dir = std::env::var_os("CC_MEDIA").map_or(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media"), PathBuf::from);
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
        // Hand-held: a still picture seen through a trembling frame.
        make("shaky.mp4", &["-f", "lavfi", "-i", "mandelbrot=s=900x600", "-vf",
            "select=eq(n\\,0),loop=119:1:0,setpts=N/30/TB,crop=640:360:x='130+7*sin(n*1.9)+5*cos(n*3.1)':y='120+6*sin(n*2.3)+5*cos(n*1.3)'",
            "-r", "30", "-frames:v", "120", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "12"]);
        // Light at 5, 50, 203 and 1000 nits in four strips, as phones record it.
        make("hdr.mkv", &["-f", "lavfi", "-i", "color=black:s=640x360:r=30:d=1,format=yuv420p10le,geq=lum='64+876*if(lt(X,160),0.2587,if(lt(X,320),0.4403,if(lt(X,480),0.5807,0.7518)))':cb=512:cr=512,setparams=range=tv:color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc",
            "-c:v", "ffv1", "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-color_primaries", "bt2020", "-color_range", "tv"]);
        make("large.mp4", &["-f", "lavfi", "-i", "color=black:s=2560x1440:r=30:d=1,geq=lum='20+N*7':cb=128:cr=128",
            "-pix_fmt", "yuv420p", "-c:v", "libx264", "-preset", "ultrafast", "-g", "50"]);
        if !dir.join("person.mp4").exists() {
            person(&dir.join("person.mp4"));
        }
        if !dir.join("kite.mp4").exists() {
            kite(&dir.join("kite.mp4"));
        }
    });
    dir
}

/// Where the kite is in frame `i`, in pixels, and its size.
fn kite_at(i: i64) -> (f32, f32, f32) {
    let t = i as f32 / 30.0;
    (320.0 + 190.0 * (t * 1.3).sin(), 180.0 + 80.0 * (t * 2.1).sin(), 1.0 + 0.12 * t)
}

fn fill(p: &mut tiny_skia::Pixmap, x: f32, y: f32, w: f32, h: f32, c: [u8; 3]) {
    use tiny_skia::*;
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color_rgba8(c[0], c[1], c[2], 255);
    p.fill_rect(Rect::from_xywh(x, y, w, h).unwrap(), &paint, Transform::identity(), None);
}

fn behind_kite() -> tiny_skia::Pixmap {
    let mut p = tiny_skia::Pixmap::new(640, 360).unwrap();
    for k in 0..240u32 {
        let v = k.wrapping_mul(2_654_435_761);
        fill(&mut p, (v % 640) as f32 - 20.0, (v / 640 % 360) as f32 - 20.0, 60.0, 50.0, [90 + (v >> 8) as u8 % 60, 100 + (v >> 16) as u8 % 60, 90 + (v >> 24) as u8 % 60]);
    }
    p
}

/// A patterned square that wanders over a busy background and slowly comes closer.
fn kite(to: &Path) {
    use std::io::Write;
    let mut ff = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "640x360", "-r", "30", "-i", "-", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-g", "50"])
        .arg(to)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = ff.stdin.take().unwrap();
    for i in 0..120 {
        let mut p = behind_kite();
        let (x, y, s) = kite_at(i);
        for (n, c) in [[230, 40, 40], [250, 240, 80], [30, 30, 120], [250, 250, 250], [20, 20, 20], [240, 140, 30], [60, 200, 90], [160, 40, 200], [250, 200, 200]].into_iter().enumerate() {
            fill(&mut p, x + ((n % 3) as f32 - 1.5) * 20.0 * s, y + ((n / 3) as f32 - 1.5) * 20.0 * s, 20.0 * s, 20.0 * s, c);
        }
        pipe.write_all(p.data()).unwrap();
    }
    drop(pipe);
    assert!(ff.wait().unwrap().success());
}

/// A drawn figure who stands on the left, then walks to the right.
fn person(to: &Path) {
    use std::io::Write;
    use tiny_skia::*;
    let mut ff = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "640x360", "-r", "30", "-i", "-", "-pix_fmt", "yuv420p", "-c:v", "libx264"])
        .arg(to)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = ff.stdin.take().unwrap();
    for i in 0..120 {
        let cx = 130.0 + 380.0 * ((i as f32 - 45.0) / 30.0).clamp(0.0, 1.0);
        let mut p = Pixmap::new(640, 360).unwrap();
        p.fill(Color::from_rgba8(110, 140, 120, 255));
        let mut oval = |x0: f32, y0: f32, x1: f32, y1: f32, c: [u8; 3]| {
            let mut paint = Paint { anti_alias: true, ..Default::default() };
            paint.set_color_rgba8(c[0], c[1], c[2], 255);
            let path = PathBuilder::from_oval(Rect::from_ltrb(cx + x0, y0, cx + x1, y1).unwrap()).unwrap();
            p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        };
        oval(-95.0, 235.0, 95.0, 520.0, [40, 60, 120]);
        oval(-22.0, 180.0, 22.0, 260.0, [205, 150, 120]);
        oval(-58.0, 60.0, 58.0, 200.0, [50, 35, 28]);
        oval(-45.0, 80.0, 45.0, 205.0, [222, 170, 140]);
        for e in [-18.0, 18.0] {
            oval(e - 8.0, 125.0, e + 8.0, 135.0, [250, 250, 250]);
            oval(e - 4.0, 125.0, e + 4.0, 135.0, [40, 30, 30]);
        }
        oval(-16.0, 172.0, 16.0, 181.0, [170, 70, 70]);
        pipe.write_all(p.data()).unwrap();
    }
    drop(pipe);
    assert!(ff.wait().unwrap().success());
}

/// The last part holds what arrived together with an import, such as a quick waveform.
struct App(Arc<Engine>, PathBuf, std::sync::Mutex<Vec<Value>>);

impl App {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("clipcraft-{}", new_id()));
        App(Engine::new(dir.join("data"), dir.join("cache")).unwrap(), dir, Default::default())
    }
    fn raw(&self, v: Value) -> Value {
        if v["cmd"] == "close" {
            self.2.lock().unwrap().clear();
        }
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
        let (mut began, mut done) = (Instant::now(), Value::Null);
        let mut early = self.2.lock().unwrap();
        let mut got: Vec<Value> = early.extract_if(.., |e| e["type"] == kind).collect();
        while got.len() < n {
            assert!(began.elapsed() < Duration::from_secs(120), "no {kind} event; export at {done}");
            let mut p = self.call(json!({ "cmd": "poll" }));
            // A processor that draws like a graphics card is slow, which is not the same as stuck.
            if p["export"] != done {
                (began, done) = (Instant::now(), p["export"].clone());
            }
            for e in p["events"].as_array_mut().unwrap() {
                assert!(e["type"] == kind || !e["type"].as_str().unwrap().contains("failed"), "{e}");
                if e["type"] == kind {
                    got.push(e.take());
                } else if kind == "imported" {
                    early.push(e.take());
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        got
    }
    fn poll_failed(&self) -> String {
        let began = Instant::now();
        loop {
            let p = self.call(json!({ "cmd": "poll" }));
            if let Some(e) = p["events"].as_array().unwrap().iter().find(|e| e["type"] == "export_failed") {
                return e["error"].as_str().unwrap().into();
            }
            assert!(began.elapsed() < Duration::from_secs(60), "nothing failed");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    fn import(&self, names: &[&str]) -> Vec<String> {
        let paths: Vec<_> = names.iter().map(|n| media().join(n)).collect();
        self.call(json!({ "cmd": "import", "paths": paths }));
        self.wait("imported", names.len()).iter().map(|e| e["asset"].as_str().unwrap().into()).collect()
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.0.quit();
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

/// The quick shaders are chosen for clips that need nothing special. Nobody may see a difference.
#[test]
fn plain_pictures_are_drawn_the_same_quickly() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 640, "height": 360, "fps": 25 }));
    let a = app.import(&["bars.mp4", "ramp.mp4"]);
    app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    app.edit(json!({ "at": 0 }), "add_text");
    let s = app.edit(json!({ "asset": a[1], "at": 0, "overlay": true }), "add_media");
    let plain: Project = serde_json::from_value(s["project"].clone()).unwrap();
    let mut changed = plain.clone();
    for (i, c) in changed.tracks.iter_mut().flat_map(|t| &mut t.clips).enumerate() {
        let p = &mut c.props;
        (p.scale, p.x, p.rotation, p.opacity, p.flip_h) = (0.7, 0.05 * i as f32, 20.0, 0.8, true);
        (p.brightness, p.contrast, p.saturation, p.temperature) = (0.1, 0.3, -0.4, 0.5);
        (p.highlights, p.shadows, p.vignette, p.grain, p.round) = (0.3, -0.2, 0.6, 0.5, 0.4);
        p.crop = [0.1, 0.0, 0.05, 0.2];
    }
    let mut special = plain.clone();
    let p = &mut special.tracks.iter_mut().flat_map(|t| &mut t.clips).find(|c| matches!(&c.content, Content::Media { asset, .. } if a[1] == *asset)).unwrap().props;
    (p.effect, p.effect_amount, p.filter, p.mask) = ("glow".into(), 0.8, "ember".into(), "circle".into());
    let mut r = Renderer::new().unwrap();
    let mut pool = FramePool::new((640, 360));
    let mut seen = vec![];
    for p in [&plain, &changed, &special] {
        let mut draw = |thorough| {
            r.thorough = thorough;
            let (f, e) = r.render(p, FLICKS / 2, (640, 360), &mut pool, 0).unwrap();
            assert!(e.is_empty(), "{e:?}");
            f.data
        };
        let (quick, full) = (draw(false), draw(true));
        let most = quick.iter().zip(&full).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        // Compilers may round the last bit another way.
        assert!(most <= 1, "off by {most}");
        seen.push(quick);
    }
    assert!(seen[0] != seen[1] && seen[0] != seen[2]);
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
    app.call(json!({ "cmd": "settings", "quality": 240 }));
    app.call(json!({ "cmd": "seek", "t": FLICKS }));
    // The first frame waits for the graphics device; playback is judged after that.
    let shown = |more_than: u64| {
        let began = Instant::now();
        while app.0.player.shared.shown.load(std::sync::atomic::Ordering::SeqCst) <= more_than {
            assert!(began.elapsed() < Duration::from_secs(20), "not more than {more_than} frames are drawn: {}", app.raw(json!({ "cmd": "poll" })));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    shown(0);
    app.call(json!({ "cmd": "play" }));
    // How soon a sound device starts is up to the system; from then on it has to keep time.
    let now = || (Instant::now(), seconds(app.call(json!({ "cmd": "poll" }))["t"].as_i64().unwrap()));
    let pressed = Instant::now();
    while now().1 < 1.1 {
        assert!(pressed.elapsed() < Duration::from_secs(2), "playback does not start");
        std::thread::sleep(Duration::from_millis(5));
    }
    let from = now();
    std::thread::sleep(Duration::from_millis(1400));
    let to = now();
    let (real, played) = ((to.0 - from.0).as_secs_f64(), to.1 - from.1);
    assert!((real - played).abs() < 0.1, "{played} s in {real} s");
    let s = app.call(json!({ "cmd": "poll" }));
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

/// What the interface makes of an answer: clips that are only named are as they were.
fn filled(mut new: Value, old: &Value) -> Value {
    if new["project"]["assets"].is_null() {
        new["project"]["assets"] = old["project"]["assets"].clone();
    }
    let known: Vec<&Value> = old["project"]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).collect();
    for c in new["project"]["tracks"].as_array_mut().unwrap().iter_mut().flat_map(|t| t["clips"].as_array_mut().unwrap()) {
        if let Some(id) = c.as_str() {
            *c = known.iter().copied().find(|k| k["id"] == id).unwrap().clone();
        }
    }
    new
}

#[test]
fn edits_answer_with_only_what_changed() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "x", "width": 640, "height": 360, "fps": 30 }));
    let items: Vec<_> = (0..200i64).map(|i| json!({ "start": i * FLICKS, "end": (i + 1) * FLICKS, "text": format!("line {i}") })).collect();
    let mut have = app.edit(json!({ "items": items }), "add_captions");
    let whole = have.to_string().len();
    let id = |s: &Value, n: usize| s["project"]["tracks"].as_array().unwrap().last().unwrap()["clips"][n]["id"].clone();
    let (a, b, c) = (id(&have, 0), id(&have, 1), id(&have, 2));
    let edit = |e: Value| json!({ "cmd": "edit", "edit": e });
    let steps = [
        edit(json!({ "op": "props", "clip": a, "patch": { "x": 0.25 } })),
        edit(json!({ "op": "split", "clip": b, "at": FLICKS * 3 / 2 })),
        edit(json!({ "op": "delete", "clips": [c] })),
        edit(json!({ "op": "canvas", "width": 360, "height": 640 })),
        edit(json!({ "op": "duplicate", "clip": a })),
        json!({ "cmd": "undo" }),
        json!({ "cmd": "undo" }),
        json!({ "cmd": "undo" }),
        json!({ "cmd": "redo" }),
    ];
    for (i, mut step) in steps.into_iter().enumerate() {
        if i == 4 {
            // Media arrives without an answer that has the project in it.
            app.import(&["still.png"]);
        }
        step["have"] = have["rev"].clone();
        let new = app.call(step.clone());
        assert!(new.to_string().len() < whole / 2, "{step}");
        have = filled(new, &have);
        let now = app.call(json!({ "cmd": "state" }));
        assert_eq!(have["project"], now["project"], "{step}");
        assert_eq!((&have["undo"], &have["redo"], &have["duration"]), (&now["undo"], &now["redo"], &now["duration"]));
    }
    assert_eq!(have["project"]["assets"].as_object().unwrap().len(), 1);
    // Whoever has another state, or none, gets everything.
    for old in [json!(have["rev"].as_u64().unwrap() - 1), Value::Null] {
        let all = app.call(json!({ "cmd": "undo", "have": old }));
        assert_eq!(all["project"], app.call(json!({ "cmd": "state" }))["project"]);
    }
}

/// Needs the speech model (`models/fetch.sh`) and a voice (`espeak-ng`); CI has both.
#[test]
fn speech_becomes_captions_at_the_right_time() {
    if !clipcraft_engine::speech::available() {
        assert!(std::env::var_os("CI").is_none(), "the speech model is missing");
        return eprintln!("skipped: no speech model");
    }
    let app = App::new();
    let wav = app.1.join("talk.wav");
    let said = "Good morning everyone. Today we are going to walk along the river. Afterwards we will have lunch in the village.";
    assert!(Command::new("espeak-ng").args(["-v", "en-us", "-s", "150", "-w"]).arg(&wav).arg(said).status().unwrap().success());
    app.call(json!({ "cmd": "create", "name": "t", "width": 640, "height": 360, "fps": 30 }));
    app.call(json!({ "cmd": "import", "paths": [&wav] }));
    let a = app.wait("imported", 1).remove(0)["asset"].clone();
    let clip = app.edit(json!({ "asset": a, "at": 5 * FLICKS }), "add_media")["select"].clone();
    app.call(json!({ "cmd": "transcribe", "clip": clip, "language": "en" }));
    let e = app.wait("speech", 1).remove(0);
    let lines = e["lines"].as_array().unwrap_or_else(|| panic!("{e}"));
    let text = lines.iter().map(|l| l["text"].as_str().unwrap()).collect::<Vec<_>>().join(" ").to_lowercase();
    for word in ["morning", "river", "lunch", "village"] {
        assert!(text.contains(word), "{text}");
    }
    assert!(lines.len() >= 3 && lines.iter().all(|l| l["text"].as_str().unwrap().len() < 60), "{lines:?}");
    // Nothing before the speech starts, and the last words come at its end.
    let end = project(&app.call(json!({ "cmd": "state" }))).duration();
    let at = |l: &Value, k: &str| l[k].as_i64().unwrap();
    assert!(at(&lines[0], "start") >= FLICKS * 49 / 10 && at(lines.last().unwrap(), "end") <= end);
    let lunch = lines.iter().find(|l| l["text"].as_str().unwrap().contains("lunch")).unwrap();
    assert!(at(lunch, "start") > (5 * FLICKS + end) / 2, "{lines:?}");
    app.edit(json!({ "items": lines }), "add_captions");
    // Word by word, to cut the clip by its text.
    app.call(json!({ "cmd": "transcribe", "clip": clip, "language": "en", "words": true }));
    let e = app.wait("words", 1).remove(0);
    let words = e["lines"].as_array().unwrap_or_else(|| panic!("{e}"));
    assert!(e["clip"] == clip && (17..24).contains(&words.len()), "{words:?}");
    assert!(words.iter().all(|w| !w["text"].as_str().unwrap().contains(' ')), "{words:?}");
    assert!(words.windows(2).all(|w| at(&w[0], "end") <= at(&w[1], "start") + FLICKS / 5), "{words:?}");
    let river = words.iter().find(|w| w["text"].as_str().unwrap().contains("river")).unwrap();
    let part = (at(river, "start") - 5 * FLICKS) as f64 / (end - 5 * FLICKS) as f64;
    assert!((0.3..0.62).contains(&part), "{part}");
    // Stopping is quick, and nothing arrives afterwards.
    app.call(json!({ "cmd": "transcribe", "language": "en" }));
    std::thread::sleep(Duration::from_millis(300));
    app.call(json!({ "cmd": "stop_transcribing" }));
    let began = Instant::now();
    while !app.call(json!({ "cmd": "poll" }))["transcribing"].is_null() {
        assert!(began.elapsed() < Duration::from_secs(1), "it did not stop");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(app.raw(json!({ "cmd": "transcribe", "language": "ml" })).get("ok").is_some());
    assert!(app.wait("speech", 1)[0]["error"].as_str().unwrap().contains("language"));
}

fn project(state: &Value) -> Project {
    serde_json::from_value(state["project"].clone()).unwrap()
}

#[test]
fn stickers_are_cut_out_of_pictures() {
    let app = App::new();
    let to = app.1.join("cut.png");
    let cut = |file: &str, person: bool| {
        let _ = std::fs::remove_file(&to);
        app.call(json!({ "cmd": "cut_out", "path": media().join(file), "to": to, "person": person }));
        app.wait("cutout", 1).remove(0)
    };
    let e = cut("person.mp4", true);
    assert!(e.get("error").is_none(), "{e}");
    let p = tiny_skia::Pixmap::load_png(&to).unwrap();
    // Nothing of the empty field on the right is left, the face is whole and the corner is clear.
    assert!(p.width() < 330, "{}", p.width());
    assert_eq!(p.pixel(0, 0).unwrap().alpha(), 0);
    assert!(p.pixel(p.width() / 2, p.height() / 3).unwrap().alpha() > 250);
    // All of it, with nothing taken away.
    assert!(cut("still.png", false).get("error").is_none());
    let p = tiny_skia::Pixmap::load_png(&to).unwrap();
    assert!((p.width(), p.height()) == (900, 600) && p.pixels().iter().all(|x| x.alpha() == 255));
    assert!(cut("green.mp4", true)["error"].as_str().unwrap().contains("no person"));
    assert!(!to.exists());
    assert!(cut("tone.mp3", false).get("error").is_some());
}

#[test]
fn people_are_cut_out_and_followed() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 720, "height": 1280, "fps": 30 }));
    let a = app.import(&["person.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    app.call(json!({ "cmd": "find_subject", "clip": clip }));
    let e = app.wait("subject", 1).remove(0);
    assert!(e["points"].as_array().unwrap().len() > 35, "{e}");
    let s = app.edit(json!({ "clip": clip, "points": e["points"] }), "follow");
    app.edit(json!({ "clip": clip, "patch": { "cutout": true } }), "props");
    app.edit(json!({ "color": [1.0, 0.0, 0.0] }), "background");
    let p = project(&app.call(json!({ "cmd": "state" })));
    let c = p.clip(clip.as_str().unwrap()).unwrap();
    // One pan, not a trail of small corrections.
    let keys = &c.keys["x"];
    assert!((2..=8).contains(&keys.len()) && c.props.fill, "{keys:?}");
    assert!(keys[0].v > keys.last().unwrap().v + 0.8, "{keys:?}");
    assert!(s["undo"].as_bool().unwrap());

    let studies = clipcraft_engine::study::Studies::default();
    let cache = app.1.join("cache");
    assert!(studies.prepare(&p, &cache, &|| false, &|_| {}).unwrap());
    assert!(!studies.prepare(&p, &cache, &|| false, &|_| {}).unwrap(), "nothing left to do");
    let mut pool = FramePool::new((360, 640));
    pool.studies = studies;
    let mut r = Renderer::new().unwrap();
    for t in [FLICKS / 2, FLICKS * 7 / 2] {
        let (f, e) = r.render(&p, t, (360, 640), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        // The face is in the middle and the field behind it is gone.
        assert!(close(pixel(&f, 0.5, 0.42), [222, 170, 140], 40), "{:?}", pixel(&f, 0.5, 0.42));
        assert!(close(pixel(&f, 0.05, 0.05), [255, 0, 0], 12), "{:?}", pixel(&f, 0.05, 0.05));
        if let Some(to) = std::env::var_os("CC_PICTURE") {
            let (f, _) = r.render(&p, t, (1080, 1920), &mut pool, 0).unwrap();
            let size = tiny_skia::IntSize::from_wh(f.width, f.height).unwrap();
            tiny_skia::Pixmap::from_vec(f.data, size).unwrap().save_png(to).unwrap();
        }
    }
    // A picture without people is refused, and asking for the impossible changes nothing.
    let still = app.import(&["ramp.mp4"]);
    let other = app.edit(json!({ "asset": still[0], "at": 9 * FLICKS }), "add_media")["select"].clone();
    app.call(json!({ "cmd": "find_subject", "clip": other }));
    let e = app.wait("subject", 1).remove(0);
    let r = app.raw(json!({ "cmd": "edit", "edit": { "op": "follow", "clip": other, "points": e["points"] } }));
    assert!(r["error"].as_str().unwrap().contains("no person"), "{r}");
}

#[test]
fn stickers_stay_on_what_they_follow() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "k", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["kite.mp4"]);
    let film = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    // Shown turned, smaller and backwards at double speed: following happens in the source.
    for how in ["plain", "changed"] {
        if how == "changed" {
            app.edit(json!({ "clip": film, "patch": { "rotation": 20, "scale": 0.8, "x": 0.05, "flip_h": true } }), "props");
            app.edit(json!({ "clip": film, "speed": 2.0 }), "speed");
            app.edit(json!({ "clip": film }), "reverse");
        }
        let place = |t: Time| {
            let p = project(&app.call(json!({ "cmd": "state" })));
            let c = p.clip(film.as_str().unwrap()).unwrap();
            let source = c.source_time(t) - if how == "changed" { FLICKS / 60 } else { 0 };
            let (x, y, s) = kite_at((seconds(source) * 30.0).floor() as i64);
            let (mut u, v) = ((x / 640.0 - 0.5) * c.props.scale, (y / 360.0 - 0.5) * c.props.scale);
            if c.props.flip_h { u = -u }
            let (sin, cos) = c.props.rotation.to_radians().sin_cos();
            (c.props.x + u * cos - v * sin * 9.0 / 16.0, v * cos + u * sin * 16.0 / 9.0, s)
        };
        let end = if how == "plain" { 4 * FLICKS } else { 2 * FLICKS };
        let at = end * 2 / 5 / (FLICKS / 30) * (FLICKS / 30);
        let (x, y, s0) = place(at);
        let star = app.edit(json!({ "at": 0, "shape": "star", "color": [1, 1, 0, 1], "props": { "x": x, "y": y, "scale": 0.3 } }), "add_shape")["select"].clone();
        app.edit(json!({ "clip": star, "end": end }), "trim");
        app.call(json!({ "cmd": "follow_object", "clip": star, "at": at, "resize": true, "turn": true }));
        assert!(app.raw(json!({ "cmd": "follow_object", "clip": star, "at": at })).get("error").is_some(), "two at once");
        let e = app.wait("keys", 1).remove(0);
        assert!(e.get("error").is_none(), "{e}");
        app.edit(json!({ "clip": star, "keys": e["keys"] }), "set_keys");
        let p = project(&app.call(json!({ "cmd": "state" })));
        let c = p.clip(star.as_str().unwrap()).unwrap();
        for i in 0..end / (FLICKS / 30) {
            let t = i * FLICKS / 30;
            let (x, y, s) = place(t);
            let q = c.props_at(t);
            let off = ((q.x - x) * 1280.0).hypot((q.y - y) * 720.0);
            assert!(q.rotation.abs() < 3.0, "{how}: turned {} at {i}", q.rotation);
            assert!(off < 5.0, "{how}: {off} pixels away at {i}: {} {}, not {x} {y}", q.x, q.y);
            assert!((q.scale / 0.3 / (s / s0) - 1.0).abs() < 0.12, "{how}: size {} at {i}, not {}", q.scale / 0.3, s / s0);
        }
        assert!(c.keys["x"].len() < 90, "{}", c.keys["x"].len());
        app.edit(json!({ "clips": [star] }), "delete");
    }
    // Nothing beneath, and a search that is called off.
    let text = app.edit(json!({ "at": 0, "style": {}, "props": { "x": 3.0 } }), "add_text")["select"].clone();
    assert!(app.raw(json!({ "cmd": "follow_object", "clip": text, "at": 0 })).get("error").is_some());
    app.edit(json!({ "clip": text, "patch": { "x": 0 } }), "props");
    app.call(json!({ "cmd": "follow_object", "clip": text, "at": 0 }));
    app.call(json!({ "cmd": "stop_finding" }));
    assert!(app.wait("keys", 1)[0].get("keys").is_none());
}

#[test]
fn other_formats_voices_and_quiet_music() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "f", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["green.mp4", "tone.mp3"]);
    app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let music = app.edit(json!({ "asset": a[1], "at": 0 }), "add_media")["select"].clone();
    app.edit(json!({ "clip": music, "end": 2 * FLICKS }), "trim");
    let out = |name: &str| app.1.join(name);
    let export = |name: &str, codec: &str, short: u32| json!({ "cmd": "export", "settings": { "path": out(name), "short": short, "fps": 15, "quality": "balanced", "codec": codec, "at": FLICKS } });

    app.call(export("a.gif", "gif", 180));
    app.wait("exported", 1);
    let v = ffprobe(&out("a.gif"), "stream=codec_name,width,height,nb_read_frames,duration", "v");
    for x in ["codec_name=gif", "width=320", "height=180", "nb_read_frames=30", "duration=2.0"] {
        assert!(v.contains(x), "{x} missing in {v}");
    }
    let mut d = VideoDecoder::open(out("a.gif").to_str().unwrap(), 320, 180).unwrap();
    let i = d.frame_at(FLICKS).unwrap();
    let f = Frame { width: i.width, height: i.height, data: i.data.clone() };
    assert!(close(pixel(&f, 0.5, 0.5), GREEN, 8), "{:?}", pixel(&f, 0.5, 0.5));

    app.call(export("a.png", "picture", 720));
    app.wait("exported", 1);
    let png = tiny_skia::Pixmap::load_png(out("a.png")).unwrap();
    let f = Frame { width: png.width(), height: png.height(), data: png.data().to_vec() };
    assert_eq!((f.width, f.height), (1280, 720));
    assert!(close(pixel(&f, 0.5, 0.5), GREEN, 4), "{:?}", pixel(&f, 0.5, 0.5));

    // The sound alone, plain and through a telephone.
    let mut sounds = vec![];
    for (name, voice) in [("a.m4a", "none"), ("b.m4a", "high")] {
        app.edit(json!({ "clip": music, "patch": { "voice": voice } }), "props");
        app.call(export(name, "sound", 720));
        app.wait("exported", 1);
        let s = ffprobe(&out(name), "stream=codec_name,duration", "a");
        assert!(s.contains("codec_name=aac") && s.contains("duration=2.0"), "{s}");
        assert!(ffprobe(&out(name), "stream=codec_name", "v").is_empty());
        let raw = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(out(name)).args(["-f", "s16le", "-ac", "1", "-ar", "48000", "-"]).output().unwrap().stdout;
        let s: Vec<i16> = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let s = &s[20_000..68_000];
        sounds.push(s.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count() as i32);
    }
    // Without loss, and as long as the film.
    app.call(export("a.wav", "wave", 720));
    app.wait("exported", 1);
    let s = ffprobe(&out("a.wav"), "stream=codec_name,channels,duration", "a");
    assert!(s.contains("codec_name=pcm_s24le") && s.contains("channels=2") && s.contains("duration=2.0"), "{s}");
    let raw = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(out("a.wav")).args(["-f", "s16le", "-ac", "1", "-"]).output().unwrap().stdout;
    let s: Vec<i16> = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    let high = s[20_000..68_000].windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count() as i32;
    assert!((high - 1320).abs() < 12, "{high}");
    assert!((sounds[0] - 880).abs() < 5 && (sounds[1] - 1320).abs() < 12, "{sounds:?}");

    assert!(app.raw(export("x.gif", "gif", 1080)).get("ok").is_some());
    assert!(app.poll_failed().contains("GIF"));
    assert!(!out("x.gif").exists());

    // Nothing else is heard, then a voice comes.
    app.call(json!({ "cmd": "make_way", "clip": music }));
    assert!(app.wait("keys", 1)[0]["error"].is_string());
    let boom = app.call(json!({ "cmd": "add_sound", "sound": "riser", "at": FLICKS }))["select"].clone();
    app.call(json!({ "cmd": "make_way", "clip": music }));
    let e = app.wait("keys", 1).remove(0);
    app.edit(json!({ "clip": music, "keys": e["keys"] }), "set_keys");
    let p = project(&app.call(json!({ "cmd": "state" })));
    let c = p.clip(music.as_str().unwrap()).unwrap();
    assert!(p.clip(boom.as_str().unwrap()).is_some());
    assert!(c.gain_at(FLICKS / 4) == 1.0 && c.gain_at(FLICKS * 19 / 10) < 0.3, "{e}");
}

#[test]
fn trembling_footage_becomes_steady() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "s", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["shaky.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let p = project(&app.edit(json!({ "clip": clip, "patch": { "stabilise": 0.5 } }), "props"));
    let mut r = Renderer::new().unwrap();
    let mut shake = |pool: &mut FramePool| -> f64 {
        let mut last: Option<Vec<u8>> = None;
        let mut sum = 0.0;
        for i in 30..60 {
            let (f, e) = r.render(&p, i * FLICKS / 30, (640, 360), pool, 0).unwrap();
            assert!(e.is_empty(), "{e:?}");
            if let Some(l) = last.replace(f.data.clone()) {
                sum += l.iter().zip(&f.data).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / f.data.len() as f64;
            }
        }
        sum / 29.0
    };
    let before = shake(&mut FramePool::new((640, 360)));
    let mut pool = FramePool::new((640, 360));
    pool.studies.prepare(&p, &app.1.join("cache"), &|| false, &|_| {}).unwrap();
    let after = shake(&mut pool);
    assert!(after < before * 0.35, "{before} {after}");
}

#[test]
fn hdr_and_large_videos() {
    // Shadows and skin keep their place, white is near white, and highlights stay below it.
    let mut d = VideoDecoder::open(media().join("hdr.mkv").to_str().unwrap(), 640, 360).unwrap();
    let f = d.frame_at(0).unwrap();
    let v: Vec<u8> = [80, 240, 400, 560].iter().map(|x| f.data[(180 * 640 + x) * 4]).collect();
    assert!((35..60).contains(&v[0]) && (115..150).contains(&v[1]) && (220..240).contains(&v[2]) && v[3] > v[2] + 8, "{v:?}");
    let mid = &f.data[(180 * 640 + 240) * 4..][..4];
    assert!(mid[0].abs_diff(mid[1]) < 3 && mid[1].abs_diff(mid[2]) < 3, "{mid:?}");

    // The light copy shows the same frame at every moment, in a smaller picture.
    let mut a = clipcraft_engine::media::probe(media().join("large.mp4").to_str().unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("clipcraft-proxy-{}", new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(clipcraft_engine::proxy::wanted(&a));
    assert!(!clipcraft_engine::proxy::make(&a, &dir, &|| true).unwrap(), "stopped");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    assert!(clipcraft_engine::proxy::make(&a, &dir, &|| false).unwrap());
    let light = clipcraft_engine::proxy::path(&dir, &a.id);
    let (mut x, mut y) = (VideoDecoder::open(&a.path, 640, 360).unwrap(), VideoDecoder::open(light.to_str().unwrap(), 640, 360).unwrap());
    assert_eq!(y.source, (1280, 720));
    for i in [0, 1, 7, 21, 20, 29, 12] {
        let t = i * FLICKS / 30 + 5;
        let (p, q) = (x.frame_at(t).unwrap().data[4000], y.frame_at(t).unwrap().data[4000]);
        assert!(p.abs_diff(q) <= 3, "frame {i}: {p} {q}");
    }
    // Previews use the copy even when the original is gone; exports never do.
    a.path = "/nowhere.mp4".into();
    let mut pool = FramePool::new((640, 360));
    assert!(pool.request("c", &a, 0, 0, false).wait().is_err());
    pool.proxies = Some(dir.clone());
    assert!(pool.request("c", &a, 0, 0, false).wait().is_ok());
    drop((y, pool));
    let _ = std::fs::remove_dir_all(dir); // Windows refuses while a thread is still letting go.
}

#[test]
fn templates_effects_settings_and_deleted_projects() {
    let app = App::new();
    let list = app.call(json!({ "cmd": "templates" }));
    assert_eq!(list.as_array().unwrap().len(), 14);
    let files: Vec<_> = ["bars.mp4", "still.png"].iter().map(|n| media().join(n)).collect();
    app.call(json!({ "cmd": "use_template", "id": list[0]["id"], "name": "Made", "paths": files }));
    let e = app.wait("made", 1).remove(0);
    let s = app.call(json!({ "cmd": "open", "id": e["project"] }));
    let p = project(&s);
    assert_eq!((p.name.as_str(), p.assets.len(), p.tracks[0].clips.len()), ("Made", 2, 8));
    // Sound effects are files of their own, made once.
    let s = app.call(json!({ "cmd": "add_sound", "sound": "whoosh", "at": 0 }));
    let s2 = app.call(json!({ "cmd": "add_sound", "sound": "whoosh", "at": 2 * FLICKS }));
    assert_eq!((project(&s).assets.len(), project(&s2).assets.len()), (3, 3));
    assert!(app.raw(json!({ "cmd": "add_sound", "sound": "é", "at": 0 })).get("error").is_some());
    app.call(json!({ "cmd": "save_template", "name": "Mine" }));
    let list = app.call(json!({ "cmd": "templates" }));
    assert_eq!((&list[0]["name"], &list[0]["own"], &list[0]["places"]), (&json!("Mine"), &json!(true), &json!(2)));
    // Trying a sound out works with a speaker and is refused politely without one.
    let r = app.raw(json!({ "cmd": "try_out", "sound": "ding" }));
    assert!(r.get("ok").is_some() || r["error"] == "no speaker was found", "{r}");
    app.call(json!({ "cmd": "stop_trial" }));

    assert!(app.raw(json!({ "cmd": "clear_cache" })).get("error").is_some(), "a project is open");
    app.call(json!({ "cmd": "close" }));
    app.call(json!({ "cmd": "clear_cache" }));
    app.call(json!({ "cmd": "settings", "quality": 360, "proxies": false }));
    assert!(app.raw(json!({ "cmd": "settings", "quality": 5 })).get("error").is_some());
    let again = Engine::new(app.1.join("data"), app.1.join("cache")).unwrap();
    assert!(again.call(r#"{"cmd":"settings"}"#).contains(r#""quality":360"#));

    app.call(json!({ "cmd": "delete_template", "id": list[0]["id"] }));
    app.call(json!({ "cmd": "delete_project", "id": e["project"] }));
    assert_eq!(app.call(json!({ "cmd": "projects" })).as_array().unwrap().len(), 0);
    assert_eq!(app.call(json!({ "cmd": "deleted" }))[0]["name"], "Made");
    app.call(json!({ "cmd": "restore", "id": e["project"] }));
    assert_eq!(app.call(json!({ "cmd": "projects" }))[0]["name"], "Made");
    app.call(json!({ "cmd": "delete_project", "id": e["project"] }));
    app.call(json!({ "cmd": "erase", "id": e["project"] }));
    assert_eq!(app.call(json!({ "cmd": "deleted" })).as_array().unwrap().len(), 0);
    let r = app.raw(json!({ "cmd": "transcribe" }));
    assert!(r.get("error").is_some(), "nothing is open");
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
                _ => {
                    c.props.mask = x.to_string();
                    c.props.mask_points = vec![[-0.6, -0.8], [0.7, -0.5], [0.0, 0.0], [0.5, 0.8]];
                }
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
    for x in &LOOPS[1..] {
        let p = with(&|c| c.props.anim_loop = x.to_string());
        // A heart rests between its beats.
        let seen = [0, FLICKS / 5, FLICKS * 2 / 3].iter().any(|on| differs(&draw(format!("loop {x} {on}"), &p, t1 + on), &plain));
        check(seen, format!("loop {x}"));
    }
    type Tweak = (&'static str, fn(&mut Props));
    let tweaks: [Tweak; 30] = [
        ("round", |p| p.round = 1.0), ("outline", |p| { p.scale = 0.7; p.outline = 1.0 }), ("shade", |p| { p.scale = 0.7; p.shade = 1.0 }),
        ("tilt", |p| { p.tilt_x = 40.0; p.tilt_y = -15.0 }), ("pin", |p| p.pin = vec![[-0.9, -0.5], [0.6, -0.9], [0.8, 0.9], [-0.5, 0.6]]),
        ("brightness", |p| p.brightness = 0.4), ("contrast", |p| p.contrast = 0.6), ("saturation", |p| p.saturation = -0.8),
        ("temperature", |p| p.temperature = 0.7), ("tint", |p| p.tint = 0.7), ("highlights", |p| p.highlights = -0.8),
        ("shadows", |p| p.shadows = 0.8), ("vignette", |p| p.vignette = 0.9), ("grain", |p| p.grain = 0.9), ("blur", |p| p.blur = 0.6),
        ("rotation", |p| p.rotation = 30.0), ("crop", |p| p.crop = [0.2, 0.2, 0.2, 0.2]), ("flip", |p| p.flip_h = true),
        ("sharpen", |p| p.sharpen = 1.0), ("shift", |p| p.shift_x = 0.3),
        ("mixer hue", |p| p.mixer = [[0.8, 0.0, 0.0]; 6]), ("mixer saturation", |p| p.mixer = [[0.0, -1.0, 0.0]; 6]),
        ("mixer light", |p| p.mixer = [[0.0, 0.0, -0.8]; 6]),
        ("wheel of shadows", |p| p.wheels[0] = [0.8, 0.0, 0.0]), ("wheel of the middle", |p| p.wheels[1] = [0.0, 0.8, 0.0]),
        ("wheel of highlights", |p| p.wheels[2] = [0.0, 0.0, -0.8]),
        ("mask moved", |p| { p.mask = "circle".into(); p.mask_x = -0.5; p.mask_y = 0.4 }),
        ("mask turned", |p| { p.mask = "rectangle".into(); p.mask_rotation = 30.0 }),
        ("mask split", |p| { p.mask = "split".into(); p.mask_size = 0.2; p.mask_rotation = 45.0 }),
        ("chroma", |p| { p.chroma = true; p.chroma_color = [0.0, 0.0, 0.2]; p.chroma_range = 0.6 }),
    ];
    for (name, f) in tweaks {
        check(differs(&draw(name.into(), &with(&|c| f(&mut c.props)), t1), &plain), format!("{name}"));
    }
    // Two pictures in every blend mode, each unlike all others.
    let mut blended: Vec<(&str, Frame)> = vec![];
    for x in BLENDS {
        let mut p = base.clone();
        let mut over = p.tracks[0].clips[1].clone();
        (over.id, over.start, over.props.blend) = ("over".into(), 0, x.to_string());
        p.tracks.push(Track { clips: vec![over], ..Track::new(TrackKind::Overlay) });
        let f = draw(format!("blend {x}"), &p, t1);
        for (y, g) in &blended {
            check(differs(&f, g), format!("blend {x} is like {y}"));
        }
        blended.push((x, f));
    }
    for x in TRANSITIONS {
        let mut p = base.clone();
        p.tracks[0].clips[1].transition = Some(Transition { kind: x.to_string(), duration: FLICKS });
        check(differs(&draw(format!("transition {x}"), &p, t2 + FLICKS / 4), &cut), format!("transition {x}"));
    }
    for (i, x) in MOVING.iter().enumerate() {
        let s = app.edit(json!({ "at": (200 + i as i64 * 4) * FLICKS, "shape": x, "color": [0.84, 0.93, 0.3, 1.0] }), "add_shape");
        let p: Project = serde_json::from_value(s["project"].clone()).unwrap();
        let at = |t: Time| (200 + i as i64 * 4) * FLICKS + t;
        let f: Vec<Frame> = (1..5).map(|n| draw(format!("moving {x} {n}"), &p, at(n * FLICKS * 11 / 30))).collect();
        check(f.iter().any(|f| f.data.chunks(4).filter(|c| c[1] > 120).count() > 100) && differs(&f[0], &f[1]), format!("moving {x}"));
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
        json!({ "text": "😀🎉", "size": 0.3 }),
    ].iter().enumerate() {
        let s = app.edit(json!({ "at": i as i64 * 4 * FLICKS / 8, "style": style, "duration": FLICKS / 3 }), "add_text");
        let p: Project = serde_json::from_value(s["project"].clone()).unwrap();
        let t = i as i64 * FLICKS / 2 + FLICKS / 10;
        check(differs(&draw(format!("text {i}"), &p, t), if t < 3 * FLICKS { &plain } else { &cut }), format!("text {i}"));
    }
    // A narrow picture with itself behind it: no bare edge, and softer there.
    let mut p = with(&|c| c.props.scale = 0.6);
    p.background = [1.0, 0.0, 1.0];
    let bare = draw("small".into(), &p, t1);
    p.backdrop = 0.6;
    let soft = draw("small on itself".into(), &p, t1);
    let pink = |f: &Frame| f.data.chunks(4).filter(|c| c[0] > 240 && c[1] < 15 && c[2] > 240).count();
    check(pink(&bare) > 10_000 && pink(&soft) == 0, "backdrop".into());
    check(pixel(&bare, 0.5, 0.5) == pixel(&soft, 0.5, 0.5), "backdrop covers the picture".into());
    // Skin is evened out; other colours stay.
    let mut skin = plain.data.clone();
    for (i, c) in skin.chunks_mut(4).enumerate() {
        let n = (i * 7919 % 13) as u8;
        c.copy_from_slice(&if i % 320 < 160 { [205 + n, 150 + n, 125 + n, 255] } else { [60 + n, 110 + n, 190 + n, 255] });
    }
    let file = app.1.join("skin.png");
    tiny_skia::Pixmap::from_vec(skin, tiny_skia::IntSize::from_wh(320, 180).unwrap()).unwrap().save_png(&file).unwrap();
    app.call(json!({ "cmd": "import", "paths": [file] }));
    let id = app.wait("imported", 1)[0]["asset"].as_str().unwrap().to_string();
    let s = app.edit(json!({ "asset": id, "at": 99 * FLICKS }), "add_media");
    let mut p: Project = serde_json::from_value(s["project"].clone()).unwrap();
    let last = p.tracks[0].clips.len() - 1;
    p.tracks.truncate(1);
    let t = p.tracks[0].clips[last].start + FLICKS;
    let rough = |f: &Frame, from: usize| -> i64 {
        f.data.chunks(4).collect::<Vec<_>>().windows(2).enumerate().filter(|(i, _)| (from..from + 120).contains(&(i % 320))).map(|(_, w)| w[0][0].abs_diff(w[1][0]) as i64).sum()
    };
    let raw = draw("skin".into(), &p, t);
    p.tracks[0].clips[last].props.smooth = 1.0;
    let even = draw("skin smoothed".into(), &p, t);
    check(rough(&even, 20) * 3 < rough(&raw, 20), format!("smooth {} {}", rough(&even, 20), rough(&raw, 20)));
    check(rough(&even, 180) * 10 > rough(&raw, 180) * 9, "smooth touches other colours".into());
    if let Ok(dir) = std::env::var("CC_SHEETS") {
        for (i, (n, f)) in sheets.iter().enumerate() {
            let size = tiny_skia::IntSize::from_wh(f.width, f.height).unwrap();
            let png = tiny_skia::Pixmap::from_vec(f.data.clone(), size).unwrap();
            png.save_png(Path::new(&dir).join(format!("{i:03} {n}.png"))).unwrap();
        }
    }
    assert!(same.is_empty(), "no visible change: {same:?}");
}

#[test]
fn shots_pauses_loudness_and_music_from_the_commands() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "s", "width": 320, "height": 180, "fps": 30 }));
    std::fs::create_dir_all(&app.1).unwrap();
    let film = app.1.join("shots.mp4");
    // Three moving shots of 1, 1.5 and 1 seconds; a tone is heard in the first and the last.
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=1", "-f", "lavfi", "-i", "mandelbrot=s=320x180:r=30", "-f", "lavfi", "-i"])
        .args(["life=s=320x180:r=30:mold=10:ratio=0.3:seed=4:death_color=#204060:life_color=#ffcc88", "-f", "lavfi", "-i", "sine=f=500:r=48000:d=3.5"])
        .args(["-filter_complex", "[1]trim=0:1.5,setpts=PTS-STARTPTS[b];[2]trim=0:1,setpts=PTS-STARTPTS[c];[0][b][c]concat=n=3[v];[3]volume='if(between(t,1,2.5),0,1)':eval=frame[a]"])
        .args(["-map", "[v]", "-map", "[a]", "-pix_fmt", "yuv420p", "-c:a", "aac"])
        .arg(&film)
        .status()
        .unwrap();
    assert!(ok.success());
    app.call(json!({ "cmd": "import", "paths": [film] }));
    let a = app.wait("imported", 1).remove(0)["asset"].clone();
    let add = || app.edit(json!({ "asset": a, "at": 0 }), "add_media")["select"].clone();
    let near = |v: &Value, want: f64| assert!((seconds(v.as_i64().unwrap()) - want).abs() < 0.05, "{v} is not {want}");
    let clip = add();
    for (reverse, want) in [(false, [1.0, 2.5]), (true, [1.0, 2.5])] {
        if reverse {
            app.edit(json!({ "clip": clip }), "reverse");
        }
        app.call(json!({ "cmd": "find_scenes", "clip": clip }));
        let e = app.wait("found", 1).remove(0);
        let times = e["times"].as_array().unwrap_or_else(|| panic!("{e}"));
        assert_eq!(times.len(), 2, "{e}");
        times.iter().zip(want).for_each(|(t, w)| near(t, w));
        if reverse {
            assert_eq!(app.edit(json!({ "clip": clip, "times": times }), "split_many")["project"]["tracks"][0]["clips"].as_array().unwrap().len(), 3);
            app.call(json!({ "cmd": "undo" }));
        }
    }
    app.call(json!({ "cmd": "find_pauses", "clip": clip, "least": FLICKS / 2 }));
    let e = app.wait("found", 1).remove(0);
    let spans = e["spans"].as_array().unwrap();
    assert_eq!(spans.len(), 1, "{e}");
    assert!((seconds(spans[0][0].as_i64().unwrap()) - 1.12).abs() < 0.08 && (seconds(spans[0][1].as_i64().unwrap()) - 2.38).abs() < 0.08, "{e}");
    let s = app.edit(json!({ "clip": clip, "spans": spans }), "cut_out");
    assert!((seconds(s["duration"].as_i64().unwrap()) - 2.25).abs() < 0.15, "{}", s["duration"]);

    // Both halves are as loud as each other afterwards, and a still has nothing to find.
    app.call(json!({ "cmd": "match_level", "clip": clip, "all": true }));
    let e = app.wait("found", 1).remove(0);
    let v: Vec<f64> = e["volumes"].as_object().unwrap().values().map(|v| v.as_f64().unwrap()).collect();
    assert!(v.len() == 2 && (v[0] / v[1] - 1.0).abs() < 0.25, "{e}");
    assert!(app.raw(json!({ "cmd": "find_scenes", "clip": "nope" })).get("error").is_some());

    // A search is worth nothing once its clip has changed.
    app.call(json!({ "cmd": "find_scenes", "clip": clip }));
    app.edit(json!({ "clip": clip, "patch": { "x": 0.1 } }), "props");
    let e = app.wait("found", 1).remove(0);
    assert!(e["error"].is_string() || e["times"].is_array(), "{e}");

    app.call(json!({ "cmd": "add_music", "music": "tiptoe", "length": 12 * FLICKS, "at": 0 }));
    let e = app.wait("ready", 1).remove(0);
    let s = app.edit(json!({ "asset": e["asset"], "at": 0 }), "add_media");
    let p = project(&s);
    let m = p.clip(s["select"].as_str().unwrap()).unwrap();
    assert!((seconds(m.duration) - 12.0).abs() < 0.04);
    assert!(app.raw(json!({ "cmd": "add_music", "music": "../é", "length": 1, "at": 0 })).get("error").is_some());
}

#[test]
fn curves_change_the_picture_as_drawn() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "s", "width": 256, "height": 64, "fps": 30 }));
    let file = app.1.join("grey.png");
    std::fs::create_dir_all(&app.1).unwrap();
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "color=s=256x64:d=1,format=rgb24,geq=r='X':g='X':b='X'", "-frames:v", "1"])
        .arg(&file)
        .status()
        .unwrap();
    assert!(ok.success());
    app.call(json!({ "cmd": "import", "paths": [file] }));
    let a = app.wait("imported", 1).remove(0)["asset"].clone();
    let clip = app.edit(json!({ "asset": a, "at": 0 }), "add_media")["select"].clone();
    let straight = json!([0.0, 0.25, 0.5, 0.75, 1.0]);
    let mut r = Renderer::new().unwrap();
    let mut pool = FramePool::new((256, 64));
    let mut row = |curves: Value| -> Vec<[u8; 3]> {
        let p = project(&app.edit(json!({ "clip": clip, "patch": { "curves": curves } }), "props"));
        let (f, e) = r.render(&p, 0, (256, 64), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        (0..256).map(|x| { let i = (32 * f.width as usize + x) * 4; [f.data[i], f.data[i + 1], f.data[i + 2]] }).collect()
    };
    let plain = row(json!([straight, straight, straight, straight]));
    assert!(plain.iter().enumerate().all(|(x, p)| p.iter().all(|v| v.abs_diff(x as u8) <= 2)), "{plain:?}");
    // Points are met, all rises stay rises, and one colour leaves the others alone.
    let bright = row(json!([[0.1, 0.5, 0.7, 0.85, 1.0], straight, straight, straight]));
    for (x, want) in [(0, 26), (64, 128), (128, 179), (191, 217), (255, 255)] {
        assert!(bright[x][0].abs_diff(want) <= 3, "{x}: {:?}", bright[x]);
    }
    assert!(bright.windows(2).all(|w| w[1][0].saturating_add(1) >= w[0][0]));
    let red = row(json!([straight, [0.0, 0.1, 0.2, 0.6, 1.0], straight, straight]));
    assert!(red[128][0].abs_diff(51) <= 3 && red[128][1].abs_diff(128) <= 2 && red[128][2].abs_diff(128) <= 2, "{:?}", red[128]);
}

#[test]
fn looks_from_files_are_drawn_kept_and_deleted() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "s", "width": 64, "height": 64, "fps": 30 }));
    let file = app.1.join("flat.png");
    std::fs::create_dir_all(&app.1).unwrap();
    let ok = std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=c=0x30a0f0:s=64x64", "-frames:v", "1"]).arg(&file).status().unwrap();
    assert!(ok.success());
    app.call(json!({ "cmd": "import", "paths": [file] }));
    let a = app.wait("imported", 1).remove(0)["asset"].clone();
    let clip = app.edit(json!({ "asset": a, "at": 0 }), "add_media")["select"].clone();
    // Red becomes blue, blue becomes red.
    let mut text = String::from("LUT_3D_SIZE 2\n");
    for i in 0..8 {
        text += &format!("{} {} {}\n", i >> 2 & 1, i >> 1 & 1, i & 1);
    }
    let id = app.call(json!({ "cmd": "add_look", "name": "Swap", "text": text }));
    assert_eq!(app.call(json!({ "cmd": "looks" })), json!([{ "id": id, "name": "Swap" }]));
    let mut r = Renderer::new().unwrap();
    let mut pool = FramePool::new((64, 64));
    let mut colour = |amount: f32| -> [u8; 3] {
        let p = project(&app.edit(json!({ "clip": clip, "patch": { "lut": id, "lut_amount": amount } }), "props"));
        let (f, e) = r.render(&p, 0, (64, 64), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        let i = (32 * 64 + 32) * 4;
        [f.data[i], f.data[i + 1], f.data[i + 2]]
    };
    let near = |a: [u8; 3], b: [u8; 3]| assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3), "{a:?} is not {b:?}");
    near(colour(1.0), [0xf0, 0xa0, 0x30]);
    near(colour(0.5), [0x90, 0xa0, 0x90]);
    near(colour(0.0), [0x30, 0xa0, 0xf0]);
    app.call(json!({ "cmd": "delete_look", "id": id }));
    near(colour(1.0), [0x30, 0xa0, 0xf0]);
    for bad in ["../x", "", "0"] {
        assert!(app.raw(json!({ "cmd": "delete_look", "id": bad })).get("error").is_some());
    }
    assert!(app.raw(json!({ "cmd": "edit", "edit": { "op": "props", "clip": clip, "patch": { "lut": "../../x" } } })).get("error").is_some());
}

#[test]
fn faces_are_found_and_reshaped() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["person.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let mut pool = FramePool::new((640, 360));
    let mut r = Renderer::new().unwrap();
    let cache = app.1.join("cache");
    let mut draw = |shape: [f32; 5]| {
        let p = project(&app.edit(json!({ "clip": clip, "patch": { "face": shape } }), "props"));
        pool.studies.prepare(&p, &cache, &|| false, &|_| {}).unwrap();
        let (f, e) = r.render(&p, FLICKS, (640, 360), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        if let Some(to) = std::env::var_os("CC_PICTURE") {
            let size = tiny_skia::IntSize::from_wh(f.width, f.height).unwrap();
            let name = format!("{}{shape:?}.png", to.to_string_lossy());
            tiny_skia::Pixmap::from_vec(f.data.clone(), size).unwrap().save_png(name).unwrap();
        }
        f
    };
    let plain = draw([0.0; 5]);
    let count = |f: &clipcraft_engine::render::Frame, c: [u8; 3], far: u8| f.data.chunks_exact(4).filter(|p| (0..3).all(|i| p[i].abs_diff(c[i]) < far)).count() as f32;
    let (skin, pupil) = ([222, 170, 140], [30, 28, 28]);
    let count_eyes = |f: &clipcraft_engine::render::Frame| (110..150).flat_map(|y| (80..180).map(move |x| (y * 640 + x) * 4)).filter(|i| (0..3).all(|c| f.data[i + c].abs_diff(pupil[c]) < 14)).count() as f32;
    let slim = draw([1.0, 0.0, 0.0, 0.0, 0.0]);
    let round = draw([-1.0, 0.0, 0.0, 0.0, 0.0]);
    let k = |f| count(f, skin, 25) / count(&plain, skin, 25);
    assert!(k(&slim) < 0.97 && k(&round) > 1.03, "slim {} round {}", k(&slim), k(&round));
    let eyes = draw([0.0, 1.0, 0.0, 0.0, 0.0]);
    assert!(count_eyes(&eyes) > count_eyes(&plain) * 1.3, "{} {}", count_eyes(&eyes), count_eyes(&plain));
    // The rest of the picture stays as it is.
    let same = (0..360).flat_map(|y| (400..640).map(move |x| (y * 640 + x) * 4)).all(|i| slim.data[i..i + 3] == plain.data[i..i + 3]);
    assert!(same);
    assert!(app.raw(json!({ "cmd": "edit", "edit": { "op": "props", "clip": clip, "patch": { "face": [2, 0, 0, 0, 0] } } })).get("error").is_some());
}

/// A person who stands, drawn from round pieces.
fn standing(to: &Path) {
    use tiny_skia::*;
    let mut p = Pixmap::new(640, 640).unwrap();
    p.fill(Color::from_rgba8(110, 140, 120, 255));
    let mut oval = |x: f32, y: f32, rx: f32, ry: f32, c: [u8; 3]| {
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.set_color_rgba8(c[0], c[1], c[2], 255);
        let r = Rect::from_ltrb(320.0 + x - rx, 40.0 + y - ry, 320.0 + x + rx, 40.0 + y + ry).unwrap();
        p.fill_path(&PathBuilder::from_oval(r).unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
    };
    let (skin, shirt, jeans) = ([222, 170, 140], [40, 60, 120], [60, 60, 70]);
    let mut limb = |a: [f32; 3], b: [f32; 3], c: [u8; 3]| {
        for i in 0..=60 {
            let [x, y, r] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * i as f32 / 60.0);
            oval(x, y, r, r, c);
        }
    };
    for s in [-1.0, 1.0] {
        limb([s * 30.0, 275.0, 24.0], [s * 34.0, 400.0, 17.0], jeans);
        limb([s * 34.0, 400.0, 17.0], [s * 36.0, 510.0, 11.0], jeans);
        limb([s * 36.0, 520.0, 9.0], [s * 50.0, 528.0, 8.0], [30, 20, 20]);
        limb([s * 58.0, 125.0, 15.0], [s * 85.0, 210.0, 11.0], shirt);
        limb([s * 85.0, 210.0, 11.0], [s * 103.0, 305.0, 8.0], skin);
        limb([s * 40.0, 133.0, 22.0], [s * 24.0, 210.0, 18.0], shirt);
        limb([s * 24.0, 210.0, 18.0], [s * 30.0, 265.0, 23.0], shirt);
    }
    limb([0.0, 135.0, 24.0], [0.0, 265.0, 24.0], shirt);
    limb([0.0, 85.0, 14.0], [0.0, 115.0, 16.0], [205, 150, 120]);
    oval(0.0, 42.0, 36.0, 44.0, [50, 35, 28]);
    oval(0.0, 50.0, 28.0, 36.0, skin);
    for s in [-11.0, 11.0] {
        oval(s, 46.0, 5.0, 3.0, [255; 3]);
        oval(s, 46.0, 2.4, 2.8, [30, 28, 28]);
    }
    oval(0.0, 58.0, 3.0, 4.0, [200, 145, 115]);
    oval(0.0, 70.0, 9.0, 3.0, [170, 70, 70]);
    p.save_png(to).unwrap();
}

#[test]
fn bodies_are_found_and_reshaped() {
    let app = App::new();
    let photo = app.1.join("standing.png");
    standing(&photo);
    app.call(json!({ "cmd": "create", "name": "b", "width": 640, "height": 640, "fps": 30 }));
    let a = app.import(&[photo.to_str().unwrap()]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let mut pool = FramePool::new((640, 640));
    let mut r = Renderer::new().unwrap();
    let cache = app.1.join("cache");
    let mut draw = |shape: [f32; 6]| {
        let p = project(&app.edit(json!({ "clip": clip, "patch": { "body": shape } }), "props"));
        pool.studies.prepare(&p, &cache, &|| false, &|_| {}).unwrap();
        let (f, e) = r.render(&p, FLICKS, (640, 640), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        if let Some(to) = std::env::var_os("CC_PICTURE") {
            let size = tiny_skia::IntSize::from_wh(f.width, f.height).unwrap();
            tiny_skia::Pixmap::from_vec(f.data.clone(), size).unwrap().save_png(format!("{}{shape:?}.png", to.to_string_lossy())).unwrap();
        }
        f.data
    };
    let person = |f: &[u8], x: usize, y: usize| (0..3).any(|c| f[(y * 640 + x) * 4 + c].abs_diff([110, 140, 120][c]) > 20);
    // How many pixels of a row belong to the person, between two columns.
    let wide = |f: &[u8], y: usize, x: std::ops::Range<usize>| x.filter(|x| person(f, *x, y)).count() as f32;
    let rows = |f: &[u8]| {
        let of: Vec<usize> = (0..640).filter(|y| wide(f, *y, 0..640) > 0.0).collect();
        (of[0], *of.last().unwrap())
    };
    let plain = draw([0.0; 6]);
    let one = |i: usize, v: f32| std::array::from_fn(|k| if k == i { v } else { 0.0 });
    let waist = draw(one(0, 1.0));
    assert!(wide(&waist, 250, 260..380) < wide(&plain, 250, 260..380) * 0.88, "{} {}", wide(&waist, 250, 260..380), wide(&plain, 250, 260..380));
    assert!(wide(&draw(one(0, -1.0)), 250, 260..380) > wide(&plain, 250, 260..380) * 1.1);
    let legs = draw(one(1, 1.0));
    assert!(wide(&legs, 380, 0..640) < wide(&plain, 380, 0..640) * 0.9, "{} {}", wide(&legs, 380, 0..640), wide(&plain, 380, 0..640));
    let arms = draw(one(2, 1.0));
    assert!(wide(&arms, 290, 400..450) < wide(&plain, 290, 400..450) * 0.9, "{} {}", wide(&arms, 290, 400..450), wide(&plain, 290, 400..450));
    let shoulders = draw(one(3, 1.0));
    assert!(wide(&shoulders, 165, 0..640) > wide(&plain, 165, 0..640) * 1.06, "{} {}", wide(&shoulders, 165, 0..640), wide(&plain, 165, 0..640));
    let head = draw(one(4, 1.0));
    assert!(wide(&head, 85, 0..640) < wide(&plain, 85, 0..640) * 0.93, "{} {}", wide(&head, 85, 0..640), wide(&plain, 85, 0..640));
    let (long, before) = (rows(&draw(one(5, 1.0))), rows(&plain));
    assert!(long.1 - long.0 > before.1 - before.0 + 20 && long.0 > 0 && long.1 < 639, "{long:?} {before:?}");
    // Corners of the picture stay as they are.
    for f in [&waist, &legs, &arms, &shoulders, &head] {
        assert!((0..100).all(|y| f[y * 2560..y * 2560 + 400] == plain[y * 2560..y * 2560 + 400]));
    }
    assert!(app.raw(json!({ "cmd": "edit", "edit": { "op": "props", "clip": clip, "patch": { "body": [0, 0, 0, 0, 0, 2] } } })).get("error").is_some());
}

#[test]
fn make_up_colours_only_the_face() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["person.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let mut pool = FramePool::new((640, 360));
    let mut r = Renderer::new().unwrap();
    let cache = app.1.join("cache");
    let mut draw = |v: [f32; 4]| {
        let p = project(&app.edit(json!({ "clip": clip, "patch": { "makeup": v, "makeup_colors": [[0.8, 0.0, 0.1], [0.9, 0.3, 0.3], [0.2, 0.3, 0.9]] } }), "props"));
        pool.studies.prepare(&p, &cache, &|| false, &|_| {}).unwrap();
        let (f, e) = r.render(&p, FLICKS, (640, 360), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        if let Some(to) = std::env::var_os("CC_PICTURE") {
            let size = tiny_skia::IntSize::from_wh(f.width, f.height).unwrap();
            tiny_skia::Pixmap::from_vec(f.data.clone(), size).unwrap().save_png(format!("{}{v:?}.png", to.to_string_lossy())).unwrap();
        }
        f
    };
    let plain = draw([0.0; 4]);
    let mut middles = vec![];
    for i in 0..3 {
        let mut v = [0.0; 4];
        v[i] = 1.0;
        let f = draw(v);
        let changed: Vec<(usize, usize)> = (0..360 * 640)
            .filter(|p| (0..3).any(|c| f.data[p * 4 + c].abs_diff(plain.data[p * 4 + c]) > 12))
            .map(|p| (p % 640, p / 640))
            .collect();
        assert!(changed.len() > 60, "{i}: {}", changed.len());
        // The face is on the left; nothing else may change.
        assert!(changed.iter().all(|(x, y)| (60..200).contains(x) && (70..230).contains(y)), "{i}");
        middles.push(changed.iter().map(|p| p.1).sum::<usize>() / changed.len());
    }
    // Eyelids are above the cheeks, and those are above the lips.
    assert!(middles[2] < middles[1] && middles[1] < middles[0], "{middles:?}");
    assert!(app.raw(json!({ "cmd": "edit", "edit": { "op": "props", "clip": clip, "patch": { "makeup": [2, 0, 0, 0] } } })).get("error").is_some());
}

#[test]
fn several_cameras_are_lined_up_by_their_sound() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "c", "width": 640, "height": 360, "fps": 30 }));
    let mut r = 77u32;
    let mut next = move || {
        r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (r >> 8) as f32 / 16_777_216.0
    };
    let mut said = vec![];
    while said.len() < 14 * 48_000 {
        let (n, loud) = ((next() * 12_000.0) as usize + 2_000, (next() - 0.3).max(0.0) * 30_000.0);
        said.extend((0..n).map(|_| [((next() - 0.5) * loud) as i16; 2]));
    }
    // Red began at 0 s, blue at 2 s; a third heard something else.
    let other: Vec<[i16; 2]> = (0..8 * 48_000).map(|i| [(((i / 9_000 % 3) as f32) * (next() - 0.5) * 9_000.0) as i16; 2]).collect();
    let film = |name: &str, sound: &[[i16; 2]]| {
        let (wav, to) = (app.1.join(format!("{name}.wav")), app.1.join(format!("{name}.mp4")));
        std::fs::write(&wav, clipcraft_engine::fx::wav(sound)).unwrap();
        let picture = format!("color={name}:s=320x180:r=30:d={}", sound.len() / 48_000);
        assert!(std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", &picture, "-i"]).arg(&wav).args(["-shortest", "-pix_fmt", "yuv420p"]).arg(&to).status().unwrap().success());
        to
    };
    let paths = [film("red", &said[..10 * 48_000]), film("blue", &said[2 * 48_000..]), film("green", &other)];
    app.call(json!({ "cmd": "import", "paths": paths }));
    let ids: Vec<Value> = app.wait("imported", 3).iter().map(|e| e["asset"].clone()).collect();
    let red = app.edit(json!({ "asset": ids[0], "at": 0 }), "add_media")["select"].clone();
    let blue = app.edit(json!({ "asset": ids[1], "at": 0, "overlay": true }), "add_media")["select"].clone();
    let green = app.edit(json!({ "asset": ids[2], "at": 0, "overlay": true }), "add_media")["select"].clone();
    app.call(json!({ "cmd": "line_up", "clips": [red, green] }));
    assert!(app.wait("aligned", 1)[0]["error"].as_str().unwrap().contains("did not hear the same"));
    assert!(app.raw(json!({ "cmd": "line_up", "clips": [red] })).get("error").is_some());
    app.call(json!({ "cmd": "line_up", "clips": [blue, red] }));
    let e = app.wait("aligned", 1).remove(0);
    assert_eq!(e["clip"], red);
    let shift = e["angles"][1]["shift"].as_i64().unwrap();
    // The sound of a file may begin a little late, but never by a whole frame.
    assert!((shift + 2 * FLICKS).abs() < FLICKS / 60, "{}", shift as f64 / FLICKS as f64);
    app.edit(json!({ "clip": e["clip"], "angles": e["angles"], "remove": e["remove"] }), "cameras");
    app.edit(json!({ "clips": [green] }), "delete");
    let p = project(&app.edit(json!({ "clip": red, "at": 5 * FLICKS, "angle": 1 }), "angle"));
    let mut pool = FramePool::new((640, 360));
    let mut r = Renderer::new().unwrap();
    let mut colour = |t: Time| {
        let f = r.render(&p, t, (640, 360), &mut pool, 0).unwrap().0;
        let i = (180 * 640 + 320) * 4;
        [f.data[i], f.data[i + 1], f.data[i + 2]]
    };
    assert!(colour(4 * FLICKS)[0] > 200 && colour(6 * FLICKS)[2] > 200);
}

#[test]
fn joined_clips_look_like_before_and_move_as_one() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "j", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["bars.mp4", "still.png"]);
    let video = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let photo = app.edit(json!({ "asset": a[1], "at": 60 * FLICKS }), "add_media")["select"].clone();
    app.edit(json!({ "clip": photo, "kind": "push", "duration": FLICKS / 2 }), "transition");
    let star = app.edit(json!({ "at": 0, "shape": "star", "color": [1, 0.8, 0, 1], "props": { "x": 0.2, "scale": 0.4, "rotation": 10, "blend": "screen", "opacity": 0.8 } }), "add_shape")["select"].clone();
    let layer = app.edit(json!({ "at": 0, "props": { "filter": "noir", "mask": "circle", "mask_x": -0.4 } }), "add_layer")["select"].clone();
    let mut pool = FramePool::new((640, 360));
    let mut r = Renderer::new().unwrap();
    let mut draw = |p: &Project, t: Time| {
        let (f, e) = r.render(p, t, (640, 360), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        (f, r.bounds.clone())
    };
    let apart = project(&app.call(json!({ "cmd": "state" })));
    let seam = apart.clip(photo.as_str().unwrap()).unwrap().start;
    let film = app.edit(json!({ "clips": [video, photo, star, layer] }), "wrap")["select"].clone();
    let whole = project(&app.call(json!({ "cmd": "state" })));
    assert_eq!(whole.tracks.len(), 1);
    for t in [FLICKS / 3, seam - FLICKS / 8, seam + FLICKS / 8, seam + FLICKS] {
        let (one, two) = (draw(&apart, t).0, draw(&whole, t).0);
        let far = one.data.iter().zip(&two.data).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(far <= 3, "at {t}: {far}");
    }
    // Half the size, with nothing around it, and only the whole can be taken hold of.
    app.edit(json!({ "clip": film, "patch": { "scale": 0.5 } }), "props");
    let small = project(&app.edit(json!({ "color": [0, 0, 1] }), "background"));
    let (f, bounds) = draw(&small, FLICKS / 3);
    assert_eq!(bounds.len(), 1);
    assert_eq!(f.data[..3], [0, 0, 255]);
    let (big, _) = draw(&apart, FLICKS / 3);
    let at = |f: &Frame, x: usize, y: usize| f.data[(y * 640 + x) * 4];
    assert!(at(&f, 200, 180).abs_diff(at(&big, 80, 180)) < 12);
    // A star alone is seen with what is beneath it around it.
    app.edit(json!({ "clip": film }), "unwrap");
    app.edit(json!({ "clips": [layer] }), "delete");
    let other = app.edit(json!({ "at": 0, "shape": "heart", "color": [1, 0, 0, 1], "props": { "x": -0.3, "scale": 0.2 } }), "add_shape")["select"].clone();
    app.edit(json!({ "clip": star, "patch": { "blend": "normal" } }), "props");
    let apart = project(&app.call(json!({ "cmd": "state" })));
    let whole = project(&app.edit(json!({ "clips": [star, other] }), "wrap"));
    let (one, two) = (draw(&apart, FLICKS / 3).0, draw(&whole, FLICKS / 3).0);
    let far = one.data.iter().zip(&two.data).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(far <= 3, "{far}");
    // Exports take the same way.
    let to = app.1.join("out.mp4");
    app.call(json!({ "cmd": "export", "settings": { "path": to, "short": 360, "fps": 30, "quality": "small", "codec": "h264" } }));
    app.wait("exported", 1);
}

#[test]
fn only_voices_or_none_reach_the_export() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "k", "width": 320, "height": 180, "fps": 30 }));
    if app.call(json!({ "cmd": "options" }))["keeps"].as_array().unwrap().is_empty() {
        return eprintln!("built without the model");
    }
    app.call(json!({ "cmd": "add_music", "music": "neon", "length": 6 * FLICKS, "at": 0 }));
    let made = app.wait("ready", 1)[0]["asset"].clone();
    let clip = app.edit(json!({ "asset": made, "at": 0 }), "add_media")["select"].clone();
    let loud = |keep: &str| {
        app.edit(json!({ "clip": clip, "patch": { "keep": keep } }), "props");
        let to = app.1.join(format!("{keep}.m4a"));
        app.call(json!({ "cmd": "export", "settings": { "path": to, "short": 180, "fps": 30, "quality": "best", "codec": "sound" } }));
        app.wait("exported", 1);
        let pcm = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&to).args(["-f", "s16le", "-ac", "1", "-"]).output().unwrap().stdout;
        assert!(pcm.len() > 5 * 48000 * 2, "{}", pcm.len());
        pcm.chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as f64).powi(2)).sum::<f64>()
    };
    let (all, voice, music) = (loud("all"), loud("voice"), loud("music"));
    // A tune without any voice stays whole in one part and is gone from the other.
    assert!(voice < all * 0.1 && music > all * 0.8 && music < all * 1.2, "{all} {voice} {music}");
    assert!(app.raw(json!({ "cmd": "edit", "edit": { "op": "props", "clip": clip, "patch": { "keep": "drums" } } })).get("error").is_some());
}

#[test]
fn bright_light_can_be_seen_on_an_ordinary_screen() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "d", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["hdr.mkv"]);
    let p = project(&app.edit(json!({ "asset": a[0], "at": 0 }), "add_media"));
    let look = |dim: bool| {
        let mut pool = FramePool::new((640, 360));
        pool.keep = dim;
        let mut r = if dim { Renderer::dim() } else { Renderer::new() }.unwrap();
        let (f, e) = r.render(&p, FLICKS / 2, (640, 360), &mut pool, 0).unwrap();
        assert!(e.is_empty() && f.data.len() == 640 * 360 * 4, "{e:?}");
        [400, 560].map(|x| f.data[(100 * 640 + x) * 4 + 1] as i32)
    };
    let (plain, dim) = (look(false), look(true));
    // White and light five times as bright: nearly alike before, far apart now.
    assert!(plain[1] - plain[0] < 45, "{plain:?}");
    assert!((dim[0] - 124).abs() < 6 && dim[1] > 245, "{dim:?}");
    // The preview changes over and back.
    let shown = |on: bool| {
        app.call(json!({ "cmd": "dim", "on": on }));
        let began = Instant::now();
        loop {
            let v = app.0.player.shared.frame.lock().unwrap().as_ref().map(|f| f.data[((f.height * 100 / 360) as usize * f.width as usize + f.width as usize * 400 / 640) * 4 + 1] as i32);
            if v.is_some_and(|v| (v < 150) == on && v > 100) {
                break;
            }
            assert!(began.elapsed() < Duration::from_secs(60), "{on}: {v:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    app.call(json!({ "cmd": "seek", "t": FLICKS / 2 }));
    shown(false);
    shown(true);
    shown(false);
}

#[test]
fn hdr_exports_keep_bright_light() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "h", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["hdr.mkv"]);
    app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    // Ordinary white from the app itself, for comparison.
    let square = app.edit(json!({ "at": 0, "shape": "square", "color": [1, 1, 1, 1], "props": { "x": 0.375, "y": 0.3, "scale": 0.2 } }), "add_shape")["select"].clone();
    app.edit(json!({ "clip": square, "end": FLICKS }), "trim");
    let to = app.1.join("out.mp4");
    app.call(json!({ "cmd": "export", "settings": { "path": to, "short": 360, "fps": 30, "quality": "best", "codec": "hdr" } }));
    // Windows has no encoder for it: the app must not offer it, and trying says why.
    let can = app.call(json!({ "cmd": "options" }))["hdr"].as_bool().unwrap();
    assert_eq!(can, !cfg!(windows));
    if !can {
        assert!(app.poll_failed().contains("cannot make HDR"));
        return assert!(!to.exists());
    }
    app.wait("exported", 1);
    let probe = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v", "-show_entries", "stream=pix_fmt,color_transfer,color_primaries,color_space,codec_tag_string", "-of", "json"])
        .arg(&to).output().unwrap();
    let v: Value = serde_json::from_slice(&probe.stdout).unwrap();
    let s = &v["streams"][0];
    assert_eq!((&s["pix_fmt"], &s["color_transfer"], &s["color_primaries"], &s["color_space"]), (&json!("yuv420p10le"), &json!("arib-std-b67"), &json!("bt2020"), &json!("bt2020nc")), "{v}");
    // Light at a place, 1 being white.
    let light = |path: &std::path::Path, x: usize, y: usize| {
        let mut d = VideoDecoder::open(path.to_str().unwrap(), 640, 360).unwrap();
        d.keep = true;
        let f = d.frame_at(FLICKS / 2).unwrap();
        assert!(f.deep);
        let b = &f.data[(y * 640 + x) * 8..];
        let b = u16::from_le_bytes([b[2], b[3]]) as i32;
        let e = (1.0 + (b & 0x3ff) as f32 / 1024.0) * ((b >> 10) as f32 - 15.0).exp2();
        e.powf(2.2)
    };
    let source = media().join("hdr.mkv");
    for x in [240, 400, 560] {
        let (a, b) = (light(&source, x, 100), light(&to, x, 100));
        assert!((a / b - 1.0).abs() < 0.06, "at {x}: {a} became {b}");
    }
    assert!((light(&to, 400, 100) - 1.0).abs() < 0.06 && light(&to, 560, 100) > 4.5, "{} {}", light(&to, 400, 100), light(&to, 560, 100));
    assert!((light(&to, 560, 288) - 1.0).abs() < 0.06, "the white square {}", light(&to, 560, 288));
}

#[test]
fn slow_motion_shows_the_moments_between_frames() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "s", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["kite.mp4"]);
    let id = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].as_str().unwrap().to_string();
    let mut p = project(&app.edit(json!({ "clip": id, "speed": 0.25 }), "speed"));
    let mut r = Renderer::new().unwrap();
    // The middle and size of the kite's red corner.
    let red = |f: &Frame| {
        let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
        for (i, c) in f.data.chunks(4).enumerate() {
            if c[0] > 190 && c[1] < 80 && c[2] < 80 {
                (x, y, n) = (x + (i % 640) as f32, y + (i / 640) as f32, n + 1.0);
            }
        }
        assert!(n > 100.0, "the corner is gone: {n}");
        (x / n, y / n, n)
    };
    for flowing in [false, true] {
        p.tracks[0].clips[0].props.flowing = flowing;
        let mut pool = FramePool::new((640, 360));
        let mut at = |t: Time| {
            let (f, e) = r.render(&p, t, (640, 360), &mut pool, FLICKS / 30).unwrap();
            assert!(e.is_empty(), "{e:?}");
            red(&f)
        };
        for i in [2i64, 40, 41, 90, 12] {
            let step = |k: i64| (i * 4 + k) * FLICKS / 30;
            let (from, half, to) = (at(step(0)), at(step(2)), at(step(4)));
            let off = (half.0 - (from.0 + to.0) / 2.0).hypot(half.1 - (from.1 + to.1) / 2.0);
            let far = (from.0 - to.0).hypot(from.1 - to.1);
            if flowing {
                assert!(off < 1.0 && off < far * 0.25 && (half.2 / from.2 - 1.0).abs() < 0.2, "frame {i}: {off} pixels off, size {} was {}", half.2, from.2);
            } else {
                assert!(off > far * 0.4, "frame {i} already moves: {off} of {far}");
            }
        }
    }
}

#[test]
fn layers_change_only_what_is_beneath_and_inside() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "l", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["green.mp4", "bars.mp4"]);
    app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let under = app.edit(json!({ "at": 0, "shape": "square", "color": [1, 0, 0, 1], "props": { "x": -0.3, "scale": 0.3 } }), "add_shape");
    let layer = app.edit(json!({ "at": 0, "props": { "effect": "invert", "effect_amount": 1.0 } }), "add_layer")["select"].clone();
    let over = app.edit(json!({ "at": 0, "shape": "square", "color": [1, 0, 0, 1], "props": { "x": 0.3, "scale": 0.3 } }), "add_shape");
    assert!(project(&under).tracks.len() < project(&over).tracks.len());
    let mut r = Renderer::new().unwrap();
    let mut pool = FramePool::new((640, 360));
    let mut draw = |s: &Value| {
        let (f, e) = r.render(&project(s), FLICKS, (640, 360), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        (f, r.bounds.clone())
    };
    let (f, b) = draw(&over);
    assert!(close(pixel(&f, 0.2, 0.5), [0, 255, 255], 6), "beneath: {:?}", pixel(&f, 0.2, 0.5));
    assert!(close(pixel(&f, 0.8, 0.5), [255, 0, 0], 6), "above: {:?}", pixel(&f, 0.8, 0.5));
    assert!(close(pixel(&f, 0.5, 0.1), [223, 63, 191], 12), "film: {:?}", pixel(&f, 0.5, 0.1));
    assert_eq!(b.len(), 3, "a layer over everything cannot be taken hold of");

    // With a mask only that part changes, and moving the clip moves the part, not the film.
    let s = app.edit(json!({ "clip": layer, "patch": { "mask": "rectangle", "mask_size": 0.3, "mask_feather": 0.0, "x": -0.3 } }), "props");
    let (f, b) = draw(&s);
    assert!(close(pixel(&f, 0.2, 0.5), [0, 255, 255], 6) && close(pixel(&f, 0.5, 0.1), [32, 192, 64], 8), "{:?}", pixel(&f, 0.5, 0.1));
    let b = b.iter().find(|b| b.id == layer.as_str().unwrap()).unwrap();
    assert!((b.x - 0.2).abs() < 1e-4 && (b.w - 0.3).abs() < 1e-4 && (b.h - 0.3).abs() < 1e-4, "{b:?}");
    // Blurred, the square's side is soft inside the mask and sharp outside it.
    let s = app.edit(json!({ "clip": layer, "patch": { "effect": "none", "blur": 1.0, "mask_size": 0.2 } }), "props");
    let (f, _) = draw(&s);
    let (inner, outer) = (pixel(&f, 0.275, 0.5), pixel(&f, 0.293, 0.5));
    assert!((60..240).contains(&inner[0]) && (60..240).contains(&outer[0]) && inner[0] > outer[0], "not soft: {inner:?} {outer:?}");
    assert!(close(pixel(&f, 0.275, 0.62), [255, 0, 0], 6) && close(pixel(&f, 0.293, 0.62), [32, 192, 64], 8));
    // It works in every export too: the same renderer, in HDR.
    let mut deep = Renderer::with(true).unwrap();
    let (_, e) = deep.render(&project(&s), FLICKS, (640, 360), &mut FramePool::new((640, 360)), 0).unwrap();
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn a_drawn_mask_keeps_what_is_inside_its_corners() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "m", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["green.mp4"]);
    let id = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    // An arrow head pointing right, with a notch on its left.
    let points = json!([[-0.8, -0.8], [0.8, 0.0], [-0.8, 0.8], [-0.2, 0.0]]);
    let s = app.edit(json!({ "clip": id, "patch": { "mask": "drawn", "mask_points": points, "mask_feather": 0.0 } }), "props");
    let mut r = Renderer::new().unwrap();
    let mut pool = FramePool::new((640, 360));
    let mut there = |s: &Value, x: f32, y: f32| {
        let f = r.render(&project(s), FLICKS, (640, 360), &mut pool, 0).unwrap().0;
        pixel(&f, x, y)[1] > 100
    };
    for (x, y, inside) in [(0.6, 0.5, true), (0.2, 0.5, false), (0.2, 0.2, true), (0.2, 0.8, true), (0.95, 0.5, false), (0.7, 0.2, false)] {
        assert_eq!(there(&s, x, y), inside, "{x} {y}");
    }
    let s = app.edit(json!({ "clip": id, "patch": { "mask_x": 0.4, "mask_size": 0.25, "mask_rotation": 180 } }), "props");
    for (x, y, inside) in [(0.6, 0.5, true), (0.86, 0.5, false), (0.2, 0.2, false), (0.85, 0.35, true)] {
        assert_eq!(there(&s, x, y), inside, "moved: {x} {y}");
    }
}

#[test]
fn a_part_of_the_film_can_be_exported() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 320, "height": 180, "fps": 30 }));
    let a = app.import(&["ramp.mp4", "tone.mp3"]);
    app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let tone = app.edit(json!({ "asset": a[1], "at": 0 }), "add_media")["select"].clone();
    app.edit(json!({ "clip": tone, "start": 2 * FLICKS }), "trim");
    let export = |name: &str, more: Value| {
        let out = app.1.join(name);
        let mut s = json!({ "path": out, "short": 180, "fps": 30, "quality": "best", "codec": "h264", "part": [FLICKS, 3 * FLICKS] });
        s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        app.call(json!({ "cmd": "export", "settings": s }));
        app.wait("exported", 1);
        out
    };
    let out = export("part.mp4", json!({}));
    assert!(ffprobe(&out, "stream=nb_read_frames", "v").contains("=60"));
    // The first picture is the one at a second, and the tone starts a second later.
    let mut d = clipcraft_engine::media::VideoDecoder::open(out.to_str().unwrap(), 320, 180).unwrap();
    let grey = d.frame_at(0).unwrap().data[4 * (320 * 90 + 160)] as f32;
    let want = (20.0 + 30.0 * 1.7 - 16.0) * 255.0 / 219.0;
    assert!((grey - want).abs() < 6.0, "{grey}, not {want}");
    for (name, more) in [("part.m4a", json!({ "codec": "sound" })), ("part.mp4", json!({}))] {
        let sound = if name == "part.mp4" { out.clone() } else { export(name, more) };
        let raw = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&sound).args(["-f", "s16le", "-ac", "1", "-ar", "48000", "-"]).output().unwrap().stdout;
        let pcm: Vec<i32> = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect();
        let first = pcm.iter().position(|v| v.abs() > 1000).unwrap() as f32 / 48000.0;
        assert!((first - 1.0).abs() < 0.05 && (pcm.len() as f32 / 48000.0 - 2.0).abs() < 0.06, "{name}: tone at {first}, {} samples", pcm.len());
    }
    // An own bit rate is kept to.
    let size = |m: f64| std::fs::metadata(export("rate.mp4", json!({ "megabits": m }))).unwrap().len();
    let small = size(0.2);
    assert!(small < 150_000, "{small}");
    let bad = json!({ "cmd": "export", "settings": { "path": app.1.join("x.mp4"), "short": 180, "fps": 30, "quality": "best", "codec": "h264", "megabits": 9000 } });
    app.call(bad);
    assert!(app.wait("export_failed", 1)[0]["error"].as_str().unwrap().contains("megabits"));
}

#[test]
fn a_project_moves_to_another_computer_in_one_file() {
    let (here, there) = (App::new(), App::new());
    here.call(json!({ "cmd": "create", "name": "Trip", "width": 1280, "height": 720, "fps": 30 }));
    let a = here.import(&["bars.mp4", "still.png"]);
    let s = here.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let cube = "LUT_3D_SIZE 2\n0 0 0\n0 0 1\n0 1 0\n0 1 1\n1 0 0\n1 0 1\n1 1 0\n1 1 1\n";
    let look = here.call(json!({ "cmd": "add_look", "name": "Swap", "text": cube }));
    let s = here.edit(json!({ "clip": s["select"], "patch": { "lut": look } }), "props");
    let file = here.1.join("Trip.clipcraft");
    here.call(json!({ "cmd": "pack", "path": file }));
    let e = here.wait("packed", 1).remove(0);
    assert!(e.get("error").is_none(), "{e}");

    there.call(json!({ "cmd": "unpack", "path": file }));
    let e = there.wait("made", 1).remove(0);
    let new = there.call(json!({ "cmd": "open", "id": e["project"] }));
    assert_eq!(new["project"]["tracks"], s["project"]["tracks"]);
    assert_ne!(new["project"]["id"], s["project"]["id"]);
    for a in project(&new).assets.values() {
        assert!(Path::new(&a.path).starts_with(&there.1), "{}", a.path);
    }
    assert!(there.call(json!({ "cmd": "looks" })).as_array().unwrap().iter().any(|l| l["id"] == look));
    let f = Renderer::new().unwrap().render(&project(&new), FLICKS, (320, 180), &mut FramePool::new((320, 180)), 0).unwrap();
    assert!(f.1.is_empty(), "{:?}", f.1);
    // A file that is something else.
    there.call(json!({ "cmd": "unpack", "path": media().join("tone.mp3") }));
    assert!(there.wait("made", 1)[0]["error"].as_str().unwrap().contains("not a ClipCraft"));
    // Closed projects, one by one; never beside an open one, whose last changes are not saved yet.
    let all = here.1.join("Again.clipcraft");
    let one = json!({ "cmd": "pack", "path": all, "project": s["project"]["id"] });
    assert!(here.raw(one.clone())["error"].as_str().unwrap().contains("close"));
    here.call(json!({ "cmd": "close" }));
    here.call(one);
    assert!(here.wait("packed", 1)[0].get("error").is_none());
    assert_eq!(std::fs::read(&all).unwrap().len(), std::fs::read(&file).unwrap().len());
    assert!(here.raw(json!({ "cmd": "pack", "path": all, "project": "../x" }))["error"].is_string());
}

#[test]
fn a_cover_an_own_curve_and_exports_of_closed_projects() {
    let app = App::new();
    let id = app.call(json!({ "cmd": "create", "name": "c", "width": 640, "height": 360, "fps": 30 }))["project"]["id"].clone();
    let a = app.import(&["bars.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    // Opacity along a curve that shoots past 1 on its way.
    app.edit(json!({ "clip": clip, "prop": "opacity", "at": 0, "value": 0.0 }), "key");
    app.edit(json!({ "clip": clip, "prop": "opacity", "at": FLICKS, "value": 1.0 }), "key");
    let own = app.edit(json!({ "clip": clip, "at": 0, "ease": { "own": [0.2, 1.0, 0.4, 1.8] } }), "ease");
    let p = project(&own);
    let c = &p.tracks[0].clips[0];
    let at = |i: i64| c.props_at(FLICKS * i / 10).opacity;
    assert!(at(0) == 0.0 && at(2) > 0.4 && at(7) == 1.0 && at(10) == 1.0, "{:?}", (0..=10).map(at).collect::<Vec<_>>());
    p.validate().unwrap();
    let bad = json!({ "cmd": "edit", "edit": { "op": "ease", "clip": clip, "at": 0, "ease": { "own": [1.4, 0.0, 0.5, 1.0] } } });
    assert!(app.raw(bad).get("error").is_some());

    let began = Instant::now();
    while app.0.player.shared.shown.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(app.call(json!({ "cmd": "scopes" }))["levels"].as_array().unwrap().len(), 3);

    app.edit(json!({ "at": 2 * FLICKS }), "cover");
    let export = |to: &Path, project: &Value| json!({ "cmd": "export", "project": project, "settings": { "path": to, "short": 180, "fps": 30, "quality": "small", "codec": "h264" } });
    let to = app.1.join("covered.mp4");
    assert!(app.raw(export(&to, &id)).get("error").is_some(), "open projects are exported as they are on screen");
    app.call(json!({ "cmd": "close" }));
    app.call(export(&to, &id));
    app.wait("exported", 1);
    let v = ffprobe(&to, "stream=codec_name,width,height:stream_disposition=attached_pic", "v");
    for x in ["codec_name=h264", "codec_name=png", "width=320", "attached_pic=1"] {
        assert!(v.contains(x), "{x} missing in {v}");
    }
    // The picture in the file is that moment; the first frame is black.
    let png = app.1.join("cover.png");
    assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(&to).args(["-map", "0:v:1", "-c", "copy", "-f", "image2pipe"]).arg(&png).status().unwrap().success());
    let light = |p: &Path| tiny_skia::Pixmap::load_png(p).unwrap().data().iter().map(|v| *v as u64).sum::<u64>();
    assert!(light(&png) > 320 * 180 * 255 * 13 / 10, "{}", light(&png));
    // Its own files can be used again, and the cover is not taken for the film.
    let again = clipcraft_engine::media::probe(to.to_str().unwrap()).unwrap();
    assert!(again.has_audio == ffprobe(&to, "stream=codec_name", "a").contains("aac") && again.width == 320 && again.duration > 2 * FLICKS, "{again:?}");
    // Made on the side, so it may come after the export.
    let began = Instant::now();
    let cover = loop {
        if let Some(c) = app.call(json!({ "cmd": "projects" }))[0]["cover"].as_str() {
            break c.to_string();
        }
        assert!(began.elapsed() < Duration::from_secs(60), "no cover was made");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(light(Path::new(&cover)) > 0);
}

fn save_sheet(name: &str, f: &Frame) {
    if let Ok(dir) = std::env::var("CC_SHEETS") {
        let size = tiny_skia::IntSize::from_wh(f.width, f.height).unwrap();
        tiny_skia::Pixmap::from_vec(f.data.clone(), size).unwrap().save_png(Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}

/// Everything `p` needs to have found out, and a renderer's pool that knows it.
fn studied(p: &Project, app: &App, size: (u32, u32)) -> FramePool {
    let studies = clipcraft_engine::study::Studies::default();
    studies.prepare(p, &app.1.join("cache"), &|| false, &|_| {}).unwrap();
    let mut pool = FramePool::new(size);
    pool.studies = studies;
    pool
}

#[test]
fn a_moving_thing_is_taken_out_of_the_picture() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "k", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["kite.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    // Shown smaller and backwards, as painting happens on the canvas.
    app.edit(json!({ "clip": clip, "patch": { "scale": 0.8, "flip_h": true, "x": 0.05 } }), "props");
    let at = FLICKS * 2;
    let (x, y, _) = kite_at(60);
    let (cx, cy) = (0.05 - (x / 640.0 - 0.5) * 0.8, (y / 360.0 - 0.5) * 0.8);
    let d = 0.05;
    let line = json!([[cx - d, cy - d], [cx + d, cy - d], [cx + d, cy], [cx - d, cy], [cx - d, cy + d], [cx + d, cy + d]]);
    app.call(json!({ "cmd": "take_out", "clip": clip, "at": at, "moves": true, "strokes": [{ "size": 0.14, "points": line }] }));
    app.edit(json!({ "clip": clip, "patch": { "scale": 1, "flip_h": false, "x": 0 } }), "props");
    let p = project(&app.call(json!({ "cmd": "state" })));
    let began = Instant::now();
    let mut pool = studied(&p, &app, (640, 360));
    println!("worked out in {:?}", began.elapsed());
    let mut r = Renderer::new().unwrap();
    let want = behind_kite();
    let mut worst = 0f64;
    for i in [0i64, 20, 60, 90, 119] {
        let (f, e) = r.render(&p, i * FLICKS / 30, (640, 360), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        save_sheet(&format!("gone {i}"), &f);
        let (x, y, s) = kite_at(i);
        let (mut off, mut n) = (0f64, 0f64);
        for v in (y - 32.0 * s).max(0.0) as usize..((y + 32.0 * s) as usize).min(360) {
            for u in (x - 32.0 * s).max(0.0) as usize..((x + 32.0 * s) as usize).min(640) {
                let j = (v * 640 + u) * 4;
                off += (0..3).map(|c| f.data[j + c].abs_diff(want.data()[j + c]) as f64).sum::<f64>() / 3.0;
                n += 1.0;
            }
        }
        worst = worst.max(off / n);
        // Elsewhere nothing changed.
        let far = if x < 320.0 { (0.9, 0.9) } else { (0.1, 0.1) };
        let j = ((far.1 * 360.0) as usize * 640 + (far.0 * 640.0) as usize) * 4;
        assert!((0..3).all(|c| f.data[j + c].abs_diff(want.data()[j + c]) < 25));
    }
    assert!(worst < 9.0, "still off by {worst}");
    // Reading it back gives the same, and other edits ask for nothing new.
    let mut q = p.clone();
    q.tracks[0].clips[0].props.brightness = 0.1;
    let files = || std::fs::read_dir(app.1.join("cache")).unwrap().map(|f| f.unwrap()).filter(|f| f.path().extension().is_some_and(|e| e == "behind"))
        .map(|f| (f.path(), f.metadata().unwrap().modified().unwrap())).collect::<std::collections::BTreeMap<_, _>>();
    let had = files();
    studied(&q, &app, (640, 360));
    assert!(!had.is_empty() && had == files());
    assert!(app.raw(json!({ "cmd": "take_out", "clip": clip, "at": at, "strokes": [{ "size": f32::NAN, "points": [[0, 0]] }] })).get("error").is_some());
}

#[test]
fn a_thing_in_a_photo_is_filled_with_what_is_around() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "k", "width": 1280, "height": 720, "fps": 30 }));
    // A sky over a field, and a black box on the horizon.
    let mut sky = tiny_skia::Pixmap::new(1280, 720).unwrap();
    for i in 0..72 {
        fill(&mut sky, 0.0, i as f32 * 10.0, 1280.0, 10.0, if i < 36 { [90 + i, 150 + i, 220] } else { [60, 160 - i, 50] });
    }
    fill(&mut sky, 560.0, 300.0, 120.0, 140.0, [5, 5, 5]);
    let file = app.1.join("photo.png");
    sky.save_png(&file).unwrap();
    app.call(json!({ "cmd": "import", "paths": [file] }));
    let id = app.wait("imported", 1)[0]["asset"].clone();
    let clip = app.edit(json!({ "asset": id, "at": 0 }), "add_media")["select"].clone();
    app.call(json!({ "cmd": "take_out", "clip": clip, "at": 0, "strokes": [{ "size": 0.25, "points": [[-0.016, -0.02], [-0.016, 0.05]] }] }));
    let p = project(&app.call(json!({ "cmd": "state" })));
    let began = Instant::now();
    let mut pool = studied(&p, &app, (1280, 720));
    println!("filled in {:?}", began.elapsed());
    let (f, _) = Renderer::new().unwrap().render(&p, FLICKS, (1280, 720), &mut pool, 0).unwrap();
    save_sheet("filled photo", &f);
    let (up, low) = (pixel(&f, 0.484, 0.44), pixel(&f, 0.484, 0.58));
    assert!(up[2] > 150 && up[2] > up[1] && low[1] > low[2] + 20 && low[1] > 70, "{up:?} {low:?}");
}

#[test]
fn a_picture_is_pinned_and_people_stand_out() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["person.mp4", "green.mp4"]);
    app.edit(json!({ "asset": a[0], "at": 0 }), "add_media");
    let sign = app.edit(json!({ "asset": a[1], "at": 0, "overlay": true }), "add_media")["select"].clone();
    app.edit(json!({ "clip": sign, "patch": { "scale": 0.4, "x": 0.2, "pin": [[-1, -1], [1, -0.4], [1, 0.4], [-1, 1]] } }), "props");
    assert!(app.raw(json!({ "cmd": "edit", "edit": { "op": "props", "clip": sign, "patch": { "pin": [[1, -1], [-1, -1], [1, 1], [-1, 1]] } } })).get("error").is_some());
    let mut p = project(&app.call(json!({ "cmd": "state" })));
    let mut pool = FramePool::new((640, 360));
    let mut r = Renderer::new().unwrap();
    let (f, _) = r.render(&p, FLICKS, (640, 360), &mut pool, 0).unwrap();
    save_sheet("pinned", &f);
    let green = |x: f32, y: f32| close(pixel(&f, x, y), GREEN, 14);
    // The left edge is full height, the right one much lower.
    assert!(green(0.505, 0.32) && green(0.505, 0.68) && green(0.89, 0.45) && !green(0.89, 0.4) && !green(0.89, 0.6), "{:?}", pixel(&f, 0.505, 0.32));
    let b = r.bounds.iter().find(|b| json!(b.id) == sign).unwrap().corners.unwrap();
    assert!((b[0][0] - 0.5).abs() < 0.01 && (b[1][1] - 0.42).abs() < 0.01, "{b:?}");

    p.tracks.truncate(1);
    p.tracks[0].clips[0].props.portrait = 1.0;
    let mut pool = studied(&p, &app, (640, 360));
    let mut plain = p.clone();
    plain.tracks[0].clips[0].props.portrait = 0.0;
    let (soft, e) = r.render(&p, FLICKS, (640, 360), &mut pool, 0).unwrap();
    assert!(e.is_empty(), "{e:?}");
    let (sharp, _) = r.render(&plain, FLICKS, (640, 360), &mut pool, 0).unwrap();
    save_sheet("portrait", &soft);
    // The face is as it was, and its colour did not run into the field beside it.
    assert!(close(pixel(&soft, 0.2, 0.42), pixel(&sharp, 0.2, 0.42), 6));
    assert!(close(pixel(&soft, 0.7, 0.42), pixel(&sharp, 0.7, 0.42), 6));
}

#[test]
fn pictures_get_round_corners_lines_shadows_and_blur_when_they_move() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["green.mp4"]);
    app.edit(json!({ "color": [1, 1, 1] }), "background");
    let id = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let mut pool = FramePool::new((640, 360));
    let mut r = Renderer::new().unwrap();
    let mut see = |name: &str, patch: Value| {
        let s = app.edit(json!({ "clip": id, "patch": patch }), "props");
        let (f, e) = r.render(&project(&s), FLICKS, (640, 360), &mut pool, 0).unwrap();
        assert!(e.is_empty(), "{e:?}");
        save_sheet(name, &f);
        f
    };
    // Half the size: from 0.25 to 0.75 both ways, 90 pixels to each side of the middle at most.
    const WHITE: [i32; 3] = [255; 3];
    let f = see("round", json!({ "scale": 0.5, "round": 1.0 }));
    assert!(close(pixel(&f, 0.26, 0.27), WHITE, 3) && close(pixel(&f, 0.26, 0.5), GREEN, 14) && close(pixel(&f, 0.5, 0.26), GREEN, 14));
    let far = ((pixel(&f, 0.25 + 0.0412 + 0.006, 0.25 + 0.0732 + 0.01)), pixel(&f, 0.25 + 0.0412 - 0.006, 0.25 + 0.0732 - 0.01));
    assert!(close(far.0, GREEN, 14) && close(far.1, WHITE, 3), "{far:?}");
    // 0.5 of 14.4 pixels.
    let f = see("outline", json!({ "round": 0.0, "outline": 0.5, "outline_color": [1, 0, 0] }));
    let across = |f: &Frame, px: f32| pixel(f, (px + 0.5) / 640.0, 0.5);
    assert!(close(across(&f, 155.0), [255, 0, 0], 3) && close(across(&f, 150.0), WHITE, 3) && close(across(&f, 162.0), GREEN, 14), "{:?}", across(&f, 155.0));
    // The line does not shine through a picture that lets light through.
    let f = see("outline half", json!({ "opacity": 0.5 }));
    assert!(close(across(&f, 320.0), GREEN.map(|v| (v + 255) / 2), 10), "{:?}", across(&f, 320.0));
    let f = see("shade", json!({ "opacity": 1.0, "outline": 0.0, "shade": 1.0 }));
    let (below, above) = (pixel(&f, 0.5, 0.765), pixel(&f, 0.5, 0.235));
    assert!(below[0] < 185 && below[0] == below[2] && above[0] > below[0] + 20 && close(pixel(&f, 0.5, 0.5), GREEN, 14), "{below:?} {above:?}");

    // 0.4 of the width in a second: 8.5 pixels a frame. Sharp edges become ramps of that length.
    app.edit(json!({ "clip": id, "patch": { "shade": 0 } }), "props");
    app.edit(json!({ "clip": id, "keys": { "x": [{ "t": 0, "v": -0.2, "ease": "steady" }, { "t": 2 * FLICKS, "v": 0.6 }] } }), "set_keys");
    let ramp = |f: &Frame| (150..620).filter(|x| { let r = across(f, *x as f32)[0]; r > 45 && r < 240 }).count();
    let sharp = see("moving", json!({ "motion_blur": 0 }));
    let soft = see("smeared", json!({ "motion_blur": 1 }));
    assert!(ramp(&sharp) <= 4 && (12..=20).contains(&ramp(&soft)), "{} {}", ramp(&sharp), ramp(&soft));
    // What stands still stays as it is, to the last bit.
    app.edit(json!({ "clip": id, "prop": "x" }), "clear_keys");
    assert!(see("still", json!({ "motion_blur": 0 })).data == see("still too", json!({ "motion_blur": 1 })).data);
}

#[test]
fn exports_can_leave_out_the_background() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 640, "height": 360, "fps": 30 }));
    let a = app.import(&["green.mp4"]);
    app.edit(json!({ "color": [1, 0, 0] }), "background");
    app.edit(json!({ "amount": 1.0 }), "backdrop");
    let id = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    app.edit(json!({ "clip": id, "patch": { "scale": 0.5, "opacity": 0.5 } }), "props");
    let see = |f: &Path| {
        let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(f).args(["-frames:v", "1", "-vf", "scale=in_color_matrix=bt709,format=rgba", "-f", "rawvideo", "-"]).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        o.stdout
    };
    let at = |d: &[u8], x: usize, y: usize, w: usize| <[u8; 4]>::try_from(&d[(y * w + x) * 4..][..4]).unwrap();
    for codec in ["picture", "clear"] {
        if codec == "clear" && app.call(json!({ "cmd": "options" }))["clear"] != true {
            continue;
        }
        let to = app.1.join(if codec == "clear" { "a.mov" } else { "a.png" });
        app.call(json!({ "cmd": "export", "settings": { "path": to, "short": 360, "fps": 30, "quality": "best", "codec": codec, "clear": true, "part": [0, FLICKS / 2] } }));
        app.wait("exported", 1);
        let d = see(&to);
        assert_eq!(at(&d, 40, 180, 640)[3], 0, "{codec}");
        let c = at(&d, 320, 180, 640);
        assert!(c[3].abs_diff(128) < 3 && close([c[0] as i32, c[1] as i32, c[2] as i32], GREEN, 16), "{codec} {c:?}");
        if codec == "clear" {
            let v = ffprobe(&to, "stream=codec_name,pix_fmt,nb_read_frames", "v:0");
            assert!(v.contains("prores") && v.contains("yuva444p") && v.contains("nb_read_frames=15"), "{v}");
            assert!(ffprobe(&to, "stream=codec_name", "a:0").contains("aac"));
        }
    }
}

#[test]
fn colours_are_improved_and_matched_and_a_draft_is_cut() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["still.png", "bars.mp4"]);
    let one = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let two = app.edit(json!({ "asset": a[1], "at": 9 * FLICKS }), "add_media")["select"].clone();
    app.edit(json!({ "clip": two, "patch": { "filter": "sepia" } }), "props");
    for like in [Value::Null, two.clone()] {
        app.call(json!({ "cmd": "colours", "clip": one, "like": like }));
        let e = app.wait("colours", 1).remove(0);
        assert!(e.get("error").is_none() && e["props"]["curves"].is_array(), "{e}");
        app.edit(json!({ "clip": one, "patch": e["props"] }), "props");
        if like != Value::Null {
            // Brown, like the other: more red than blue.
            assert!(e["props"]["curves"][1][2].as_f64() > e["props"]["curves"][3][2].as_f64(), "{e}");
        }
    }
    app.call(json!({ "cmd": "close" }));
    let paths: Vec<_> = ["person.mp4", "still.png", "kite.mp4"].iter().map(|n| media().join(n)).collect();
    let music = clipcraft_engine::music::names()[0];
    app.call(json!({ "cmd": "draft", "name": "Trip", "width": 1080, "height": 1920, "fps": 30, "paths": paths, "music": music, "length": 8 * FLICKS }));
    let e = app.wait("made", 1).remove(0);
    assert!(e.get("error").is_none(), "{e}");
    let p = project(&app.call(json!({ "cmd": "open", "id": e["project"] })));
    assert!(p.tracks[0].clips.len() >= 3 && p.tracks.last().unwrap().kind == TrackKind::Audio && p.duration() > 4 * FLICKS, "{}", seconds(p.duration()));
    app.call(json!({ "cmd": "close" }));
    app.call(json!({ "cmd": "draft", "name": "x", "width": 1080, "height": 1920, "fps": 30, "paths": paths, "length": 8 * FLICKS }));
    app.call(json!({ "cmd": "stop_packing" }));
    assert_eq!(app.wait("made", 1)[0]["cancelled"], true);
    assert!(app.raw(json!({ "cmd": "draft", "name": "x", "width": 1080, "height": 1920, "fps": 30, "paths": [], "length": FLICKS })).get("error").is_some());
}

#[test]
fn films_fill_shapes_and_wheels_and_keys_change_colours() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 1280, "height": 720, "fps": 30 }));
    let a = app.import(&["green.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let mut r = Renderer::new().unwrap();
    let mut see = |app: &App| {
        let p = project(&app.call(json!({ "cmd": "state" })));
        let mut pool = FramePool::new((640, 360));
        let (f, errors) = r.render(&p, FLICKS / 2, (640, 360), &mut pool, 0).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        f
    };
    // The film only where the shape is, and the other way round.
    let shape = app.edit(json!({ "at": 0, "shape": "circle", "color": [1, 0, 0, 1], "props": { "scale": 0.5, "blend": "inside" } }), "add_shape")["select"].clone();
    for (blend, middle, corner) in [("inside", GREEN, [0; 3]), ("outside", [0; 3], GREEN)] {
        app.edit(json!({ "clip": shape, "patch": { "blend": blend } }), "props");
        let f = see(&app);
        assert!(close(pixel(&f, 0.5, 0.5), middle, 4) && close(pixel(&f, 0.05, 0.1), corner, 4), "{blend}");
        // A picture of it is not see-through.
        let to = app.1.join("x.png");
        app.call(json!({ "cmd": "export", "settings": { "path": to, "short": 360, "fps": 30, "quality": "best", "codec": "picture" } }));
        app.wait("exported", 1);
        assert!(tiny_skia::Pixmap::load_png(&to).unwrap().data().chunks(4).all(|p| p[3] == 255));
    }
    app.edit(json!({ "clips": [shape] }), "delete");
    // Each colour goes where the wheel points; without light it gets neither lighter nor darker in sum.
    let plain = pixel(&see(&app), 0.5, 0.5);
    for (to, i) in [([0.6f32, 0.0], 0), ([-0.3, 0.52], 1), ([-0.3, -0.52], 2)] {
        app.edit(json!({ "clip": clip, "patch": { "wheels": [[to[0], to[1], 0], [to[0], to[1], 0], [to[0], to[1], 0]] } }), "props");
        let q = pixel(&see(&app), 0.5, 0.5);
        let up: Vec<i32> = (0..3).map(|k| q[k] - plain[k]).collect();
        assert!((0..3).all(|k| k == i || up[k] <= 1 && up[k] < up[i]) && up[i] > 8, "{plain:?} {q:?}");
    }
    app.edit(json!({ "clip": clip, "patch": { "wheels": [[0, 0, 0], [0, 0, 0], [0, 0, 0]] } }), "props");
    // A colour near the one that goes: half gone with a soft edge, and green unless that is taken off.
    let near = |app: &App, soft: f32, spill: f32| app.edit(json!({ "clip": clip, "patch": { "chroma": true, "chroma_color": [0.35, 0.65, 0.2], "chroma_range": 0.05, "chroma_soft": soft, "chroma_spill": spill } }), "props");
    near(&app, 0.0, 0.0);
    let hard = pixel(&see(&app), 0.5, 0.5);
    near(&app, 1.0, 0.0);
    let soft = pixel(&see(&app), 0.5, 0.5);
    near(&app, 0.0, 1.0);
    let clean = pixel(&see(&app), 0.5, 0.5);
    assert!(soft[1] < hard[1] - 10 && clean[1] < hard[1] - 10, "{hard:?} {soft:?} {clean:?}");
}

#[test]
fn gifs_repeat_and_downloads_name_their_makers() {
    let app = App::new();
    app.call(json!({ "cmd": "create", "name": "p", "width": 640, "height": 360, "fps": 30 }));
    let folder = app.1.join("data").join("media").join("0123456789abcdef0123456789abcdef");
    std::fs::create_dir_all(&folder).unwrap();
    let gif = folder.join("Ball.gif");
    // Half a second red, half a second blue, see-through on the left.
    let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=red:s=64x36:d=0.5:r=10", "-f", "lavfi", "-i", "color=blue:s=64x36:d=0.5:r=10",
        "-filter_complex", "[0][1]concat,format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='if(lt(X,32),0,255)',split[a][b];[a]palettegen=reserve_transparent=1[p];[b][p]paletteuse"]).arg(&gif).status().unwrap();
    assert!(made.success());
    std::fs::write(folder.join("credit.txt"), "\"Ball\" by Someone, CC BY 4.0\n").unwrap();
    app.call(json!({ "cmd": "import", "paths": [gif] }));
    let a = app.wait("imported", 1)[0]["asset"].clone();
    let clip = app.edit(json!({ "asset": a, "at": 0, "overlay": true }), "add_media")["select"].clone();
    let p = project(&app.call(json!({ "cmd": "state" })));
    let asset = &p.assets[a.as_str().unwrap()];
    assert!(asset.repeats && (asset.duration - FLICKS).abs() < FLICKS / 50, "{asset:?}");
    assert_eq!(asset.credit, "\"Ball\" by Someone, CC BY 4.0");
    assert!(p.clip(clip.as_str().unwrap()).unwrap().duration >= 3 * FLICKS);
    let mut r = Renderer::new().unwrap();
    let mut pool = FramePool::new((640, 360));
    for (at, red) in [(0.2, true), (0.7, false), (1.2, true), (2.7, false), (0.3, true)] {
        let (f, errors) = r.render(&p, (at * FLICKS as f64) as i64, (640, 360), &mut pool, 0).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        let (left, right) = (pixel(&f, 0.2, 0.5), pixel(&f, 0.8, 0.5));
        assert!(close(left, [0; 3], 6) && (right[0] > 200) == red && (right[2] > 200) != red, "{at}: {left:?} {right:?}");
    }
    // A sound that is not in the project can be listened to; what is not a sound says so.
    app.call(json!({ "cmd": "try_out", "file": gif }));
    assert!(app.wait("notice", 1)[0]["error"].is_string());
}

#[test]
fn a_colour_is_picked_from_the_picture_and_a_project_copied() {
    let app = App::new();
    let s = app.call(json!({ "cmd": "create", "name": "p", "width": 1280, "height": 720, "fps": 30 }));
    let id = s["project"]["id"].clone();
    let a = app.import(&["bars.mp4"]);
    let clip = app.edit(json!({ "asset": a[0], "at": 0 }), "add_media")["select"].clone();
    let pick = |x: f32, y: f32| {
        app.call(json!({ "cmd": "pick_colour", "clip": clip, "at": FLICKS, "place": [x, y] }));
        app.wait("colours", 1).remove(0)
    };
    let rgb = |e: &Value| { let c: [f32; 3] = serde_json::from_value(e["props"]["chroma_color"].clone()).unwrap_or_else(|_| panic!("{e}")); c };
    // What an even place looks like in the finished picture.
    let mut film = VideoDecoder::open(media().join("bars.mp4").to_str().unwrap(), 1280, 720).unwrap();
    let i = film.frame_at(FLICKS).unwrap();
    let seen = |x: f32, y: f32| { let k = ((y * i.height as f32) as usize * i.width as usize + (x * i.width as f32) as usize) * 4; [0, 1, 2].map(|j| i.data[k + j] as f32 / 255.0) };
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.12);
    let even = |x: f32, y: f32| [(-0.02, 0.0), (0.02, 0.0), (0.0, 0.02), (0.0, -0.02)].iter().all(|o| near(seen(x + o.0, y + o.1), seen(x, y)));
    let at: Vec<(f32, f32)> = (1..9).flat_map(|x| (1..9).map(move |y| (x as f32 / 9.0, y as f32 / 9.0))).filter(|p| even(p.0, p.1)).step_by(7).take(4).collect();
    assert!(at.len() == 4, "{at:?}");
    for (x, y) in &at {
        assert!(near(rgb(&pick(x - 0.5, y - 0.5)), seen(*x, *y)), "{x} {y}");
    }
    // The same place of the picture wherever the clip is, mirrored, small and in other colours.
    let (x, y) = at[0];
    app.edit(json!({ "clip": clip, "patch": { "flip_h": true, "scale": 0.5, "x": 0.1, "filter": "noir", "chroma": true, "chroma_color": seen(x, y) } }), "props");
    let e = pick(0.1 - (x - 0.5) / 2.0, (y - 0.5) / 2.0);
    assert!(near(rgb(&e), seen(x, y)), "{e} {:?}", seen(x, y));
    app.edit(json!({ "clip": clip, "patch": e["props"] }), "props");
    assert!(pick(0.49, 0.49)["error"].is_string());

    let copy = app.call(json!({ "cmd": "copy_project", "id": id, "name": "p (copy)" }));
    assert_ne!(copy, id);
    app.edit(json!({ "clips": [clip] }), "delete");
    app.call(json!({ "cmd": "close" }));
    let p = project(&app.call(json!({ "cmd": "open", "id": copy })));
    assert!(p.name == "p (copy)" && p.tracks[0].clips.len() == 1);
    assert!(app.raw(json!({ "cmd": "copy_project", "id": "../x", "name": "y" })).get("error").is_some());
}

#[test]
fn hardware_that_gives_up_is_replaced_without_a_trace() {
    use clipcraft_engine::hard::{Pass, Way};
    let whole = media().join("bars.mp4");
    let broken = std::env::temp_dir().join(format!("clipcraft-{}.mp4", new_id()));
    let mut b = std::fs::read(&whole).unwrap();
    // The size of a piece in the middle makes no sense.
    let mid = b.len() / 2;
    let long = b.len() / 10;
    b[mid..mid + long].fill(0xff);
    std::fs::write(&broken, b).unwrap();
    // Any other decoder stands in for a chip: it is asked by name, and may not stumble.
    let chip = |p: &Path| VideoDecoder::open(p.to_str().unwrap(), 320, 180).unwrap().harden(Way::Name("h264".into()), Pass::take().unwrap()).unwrap();
    let plain = |p: &Path| VideoDecoder::open(p.to_str().unwrap(), 320, 180).unwrap();
    for (file, lost) in [(&whole, false), (&broken, true)] {
        let (mut a, mut b) = (chip(file), plain(file));
        assert!(a.is_hard());
        let (mut n, mut other) = (0, 0);
        while let Some((t, i)) = b.step().unwrap() {
            let (u, j) = a.step().unwrap().expect("fewer frames");
            assert_eq!(t, u);
            other += (i.data != j.data) as u32;
            n += 1;
        }
        assert!(a.step().unwrap().is_none() && n > 60, "{n}");
        assert_eq!(a.is_hard(), !lost);
        // Going back to look for whole pictures may leave a few damaged ones different.
        assert!(other <= if lost { 60 } else { 0 }, "{other} of {n} differ");
        // Jumping about, as when scrubbing.
        let (mut a, mut b) = (chip(file), plain(file));
        for i in [90, 5, 70, 71, 69, 119, 0, 60] {
            let t = i * FLICKS / 30;
            let (x, y) = (a.frame_at(t).unwrap(), b.frame_at(t).unwrap());
            assert!(lost || x.data == y.data, "frame {i}");
        }
    }
    let _ = std::fs::remove_file(broken);
    // Whatever this machine has, asking for it never fails, and gives the same pictures.
    let flag = std::env::temp_dir().join(format!("clipcraft-{}.try", new_id()));
    clipcraft_engine::hard::allow(true, flag.clone());
    let p = whole.to_str().unwrap();
    // Asked for small pictures first, it must not be trusted with large ones because of that.
    clipcraft_engine::hard::decoder(p, (320, 180), false).unwrap();
    let mut soft = VideoDecoder::open(p, 1280, 720).unwrap();
    let right: Vec<_> = (0..60).map(|_| soft.step().unwrap().unwrap()).map(|(t, i)| (t, Arc::new(i))).collect();
    let hard = clipcraft_engine::hard::decoder(p, (1280, 720), false).unwrap().is_hard();
    println!("decoded by hardware here: {hard}, {:?}", clipcraft_engine::hard::works());
    // Several at once and again and again: chips fail now and then, not always.
    let off = |x: &clipcraft_engine::media::Image, y: &clipcraft_engine::media::Image| {
        x.data.iter().zip(&y.data).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f64 / x.data.len() as f64
    };
    let round = |n: usize| {
        let mut d = clipcraft_engine::hard::decoder(p, (1280, 720), false).unwrap();
        let mut wrong = vec![];
        for (i, (u, y)) in right.iter().enumerate() {
            let before = d.is_hard();
            let (t, x) = d.step().unwrap().expect("fewer frames");
            let got = [(t, Arc::new(x))];
            if !clipcraft_engine::hard::alike(&got, &right[i..=i]) {
                let x = &got[0].1;
                let (least, nearest) = right.iter().enumerate().map(|(k, r)| (off(x, &r.1), k)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                wrong.push(format!("round {n}, picture {i} (hardware before and after: {before}, {}): at {:.3}, not {:.3}; {:?}, not {:?}; off by {:.2}, least from picture {nearest} ({least:.2})",
                    d.is_hard(), seconds(t), seconds(*u), (x.width, x.height), (y.width, y.height), off(x, y)));
            }
        }
        if hard && !d.is_hard() {
            println!("round {n} went on in software");
        }
        wrong
    };
    let wrong: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..if hard { 4 } else { 1 }).map(|k| {
            let round = &round;
            s.spawn(move || (0..if hard { 10 } else { 1 }).flat_map(|n| round(k * 10 + n)).collect::<Vec<_>>())
        }).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
    assert!(!flag.exists());
}

/// Over long pauses the model once put the next words seconds early, so that captions showed
/// over silence and cutting a word cut the silence instead.
#[test]
fn words_after_a_pause_are_timed_where_they_are_said() {
    if !clipcraft_engine::speech::available() {
        assert!(std::env::var_os("CI").is_none(), "the speech model is missing");
        return eprintln!("skipped: no speech model");
    }
    let app = App::new();
    let wav = app.1.join("pauses.wav");
    let said = "The quick brown fox jumps over the lazy dog. <break time='2400ms'/> Um, today we are testing the video editor. <break time='2400ms'/> Seven green apples fell from the old tree.";
    assert!(Command::new("espeak-ng").args(["-m", "-v", "en-us", "-s", "150", "-w"]).arg(&wav).arg(said).status().unwrap().success());
    // Where sound begins again after a second of nothing: a header of 44 bytes, then mono samples.
    let bytes = std::fs::read(&wav).unwrap();
    let rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as i64;
    let (mut onsets, mut quiet) = (vec![], 0);
    for (i, s) in bytes[44..].chunks_exact(2).enumerate() {
        if i16::from_le_bytes([s[0], s[1]]).unsigned_abs() < 500 {
            quiet += 1;
            continue;
        }
        if quiet > rate {
            onsets.push(i as i64 * FLICKS / rate);
        }
        quiet = 0;
    }
    assert_eq!(onsets.len(), 2, "{onsets:?}");
    app.call(json!({ "cmd": "create", "name": "t", "width": 640, "height": 360, "fps": 30 }));
    app.call(json!({ "cmd": "import", "paths": [&wav] }));
    let a = app.wait("imported", 1).remove(0)["asset"].clone();
    let clip = app.edit(json!({ "asset": a, "at": 0 }), "add_media")["select"].clone();
    let starts_near = |found: &[Value], word: &str, onset: i64| {
        let l = found.iter().find(|l| l["text"].as_str().unwrap().to_lowercase().contains(word)).unwrap_or_else(|| panic!("{found:?}"));
        let start = l["start"].as_i64().unwrap();
        assert!((start - onset).abs() < FLICKS / 2, "{word} at {start}, not {onset}: {found:?}");
    };
    app.call(json!({ "cmd": "transcribe", "clip": clip, "language": "en" }));
    let e = app.wait("speech", 1).remove(0);
    let lines = e["lines"].as_array().unwrap_or_else(|| panic!("{e}"));
    // The model may write "Seven" as a figure, so the third sentence is found by its end.
    starts_near(lines, "tree", onsets[1]);
    // No line runs from one sentence into the next.
    for l in lines {
        let (a, b) = (l["start"].as_i64().unwrap(), l["end"].as_i64().unwrap());
        assert!(onsets.iter().all(|&o| !(a < o - FLICKS / 2 && b > o + FLICKS / 2)), "{lines:?}");
    }
    assert!(lines.iter().all(|l| l["text"].as_str().unwrap().split_whitespace().count() > 1), "{lines:?}");
    app.call(json!({ "cmd": "transcribe", "clip": clip, "language": "en", "words": true }));
    let e = app.wait("words", 1).remove(0);
    let words = e["lines"].as_array().unwrap_or_else(|| panic!("{e}"));
    for onset in onsets {
        let first = words.iter().find(|w| w["start"].as_i64().unwrap() > onset - FLICKS).unwrap();
        assert!((first["start"].as_i64().unwrap() - onset).abs() < FLICKS / 2, "{words:?}");
    }
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn files_are_read_by_a_process_that_may_fall_over() {
    assert!(clipcraft_engine::reader::is_apart(), "clipcraft-reader is not where it should be");
    let path = media().join("bars.mp4");
    let path = path.to_str().unwrap();
    let kill = |d: &VideoDecoder| assert!(Command::new("kill").args(["-9", &d.process().unwrap().to_string()]).status().unwrap().success());
    let open = || VideoDecoder::open(path, 320, 180).unwrap();
    // Also when named from where the app was started, as in a terminal.
    let near = "tests/media/bars.mp4";
    assert!(Path::new(near).exists() && clipcraft_engine::media::probe(near).unwrap().path == near);
    // Reading fails, the app does not, and other films go on.
    let (mut a, mut b) = (open(), open());
    assert_ne!(a.process(), b.process());
    let first = a.frame_at(FLICKS).unwrap();
    // The same frame is the same picture and is not sent twice.
    assert_eq!(first.id, a.frame_at(FLICKS + 5).unwrap().id);
    for i in 1..=3 {
        kill(&a);
        assert_eq!(a.frame_at(FLICKS * i).unwrap().data, b.frame_at(FLICKS * i).unwrap().data);
    }
    kill(&a);
    assert!(a.frame_at(FLICKS * 2).is_err_and(|e| e.contains("stop")) && a.step().is_err());
    assert_eq!(b.frame_at(FLICKS).unwrap().data, first.data);
    // With a graphics chip its driver is the first suspect: software goes on at the same place.
    #[cfg(target_os = "linux")]
    {
        use clipcraft_engine::hard::{Pass, Way};
        let mut a = open().harden(Way::Name("h264".into()), Pass::take().unwrap()).unwrap();
        let mut b = open();
        for i in 0..60 {
            if i == 25 {
                kill(&a);
            }
            let ((t, x), (u, y)) = (a.step().unwrap().unwrap(), b.step().unwrap().unwrap());
            assert!(t == u && x.data == y.data, "frame {i}");
            assert_eq!(a.is_hard(), i < 25);
        }
    }
    // Nothing is left behind.
    let id = b.process().unwrap();
    drop(b);
    assert!(!Command::new("kill").args(["-0", &id.to_string()]).stderr(std::process::Stdio::null()).status().unwrap().success());
}
