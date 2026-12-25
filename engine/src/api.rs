//! The boundary with the interface: JSON commands in, JSON results out.

use crate::edit::{Edit, Editor};
use crate::export::{self, Progress, Settings};
use crate::media::{self, Sounds};
use crate::model::*;
use crate::player::Player;
use crate::record::{Recorder, Recording};
use crate::store::Store;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Command {
    Projects,
    Create { name: String, width: u32, height: u32, fps: u32 },
    Open { id: String },
    Close,
    DeleteProject { id: String },
    State,
    Edit { edit: Edit, #[serde(default)] group: String },
    Undo,
    Redo,
    Import { paths: Vec<String> },
    Relink { asset: String, path: String },
    Play,
    Pause,
    Seek { t: Time },
    Quality { short: u32 },
    Poll,
    Export { settings: Settings },
    CancelExport,
    Options,
    FindBeats { clip: String },
    /// Starts the microphone and, if there is something to play, playback.
    Record { silent: bool },
    StopRecording { #[serde(default)] discard: bool },
}

type Events = Arc<Mutex<Vec<Value>>>;

pub struct Engine {
    inner: Mutex<Inner>,
    pub player: Player,
    sounds: Sounds,
    events: Events,
    cache: PathBuf,
    store: Arc<Store>,
    saver: Sender<Save>,
    data: PathBuf,
    recorder: Recorder,
    /// Wakes the thread that prepares sound.
    prepare: Sender<()>,
    preparing: AtomicBool,
}

enum Save {
    Project(Arc<Project>),
    Flush(Sender<()>),
}

#[derive(Default)]
struct Inner {
    editor: Option<Editor>,
    export: Option<Arc<Progress>>,
}

impl Engine {
    pub fn new(data: PathBuf, cache: PathBuf) -> Result<Arc<Self>, String> {
        ffmpeg_next::init().map_err(|e| e.to_string())?;
        ffmpeg_next::log::set_level(ffmpeg_next::log::Level::Fatal);
        std::fs::create_dir_all(&cache).map_err(|e| format!("cannot create the cache folder: {e}"))?;
        let store = Arc::new(Store::new(&data)?);
        let sounds = Sounds::default();
        let events: Events = Default::default();
        let (saver, rx) = channel::<Save>();
        let (st, ev) = (store.clone(), events.clone());
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let (mut latest, mut acks) = (None, vec![]);
                let mut next = Some(first);
                // Coalesce bursts; a flush ends the wait at once.
                while let Some(m) = next {
                    match m {
                        Save::Project(p) => {
                            // Switching project must not drop the previous one's last edit.
                            if let Some(old) = latest.replace(p.clone())
                                && old.id != p.id
                            {
                                write(&st, &ev, &old);
                            }
                        }
                        Save::Flush(a) => acks.push(a),
                    }
                    next = if acks.is_empty() {
                        rx.recv_timeout(std::time::Duration::from_millis(400)).ok()
                    } else {
                        rx.try_recv().ok()
                    };
                }
                if let Some(p) = latest {
                    write(&st, &ev, &p);
                }
                acks.into_iter().for_each(|a| { let _ = a.send(()); });
            }
        });
        let (prepare, work) = channel();
        let engine = Arc::new(Engine {
            inner: Default::default(),
            player: Player::new(sounds.clone()),
            sounds, events, cache, store, saver, data, prepare,
            recorder: Default::default(),
            preparing: Default::default(),
        });
        let me = Arc::downgrade(&engine);
        std::thread::spawn(move || {
            while work.recv().is_ok() {
                while work.try_recv().is_ok() {}
                let Some(me) = me.upgrade() else { return };
                me.prepare_sound();
            }
        });
        Ok(engine)
    }

    fn prepare_sound(&self) {
        let open = || self.inner.lock().unwrap().editor.as_ref().map(|e| e.project.clone());
        let Some(p) = open() else { return };
        self.preparing.store(true, SeqCst);
        // An edit meanwhile sends a new wake-up, so stopping early loses nothing.
        let r = self.sounds.prepare(&p, &self.cache, &|| open().is_none_or(|n| !Arc::ptr_eq(&n, &p)));
        self.preparing.store(false, SeqCst);
        match r {
            Ok(true) => {
                if let Some(ed) = self.inner.lock().unwrap().editor.as_ref() {
                    self.player.set_project(Some(ed.project.clone()));
                }
            }
            Ok(false) => {}
            Err(e) => self.event(json!({ "type": "notice", "error": e })),
        }
    }

    pub fn call(self: &Arc<Self>, text: &str) -> String {
        let r = serde_json::from_str::<Command>(text)
            .map_err(|e| format!("invalid command: {e}"))
            .and_then(|c| self.run(c));
        match r {
            Ok(v) => json!({ "ok": v }),
            Err(e) => json!({ "error": e }),
        }
        .to_string()
    }

    fn changed(&self, ed: &Editor) {
        self.player.set_project(Some(ed.project.clone()));
        let _ = self.saver.send(Save::Project(ed.project.clone()));
        let _ = self.prepare.send(());
    }

    /// Blocks until everything edited so far is on disk.
    pub fn flush(&self) {
        let (tx, rx) = channel();
        if self.saver.send(Save::Flush(tx)).is_ok() {
            let _ = rx.recv();
        }
    }

    fn state(ed: &Editor, select: Option<String>) -> Value {
        json!({
            "project": *ed.project, "duration": ed.project.duration(), "frame": ed.project.frame(),
            "undo": ed.can_undo(), "redo": ed.can_redo(), "select": select,
        })
    }

    fn run(self: &Arc<Self>, c: Command) -> Result<Value, String> {
        let mut inner = self.inner.lock().unwrap();
        let none = "no project is open";
        Ok(match c {
            Command::Projects => {
                drop(inner);
                self.flush();
                json!(self.store.list())
            }
            Command::Create { name, width, height, fps } => {
                let p = Project::new(&name, width, height, fps);
                p.validate()?;
                self.store.save(&p)?;
                let ed = Editor::new(p);
                self.player.seek(0);
                self.changed(&ed);
                let v = Self::state(&ed, None);
                inner.editor = Some(ed);
                v
            }
            Command::Open { id } => {
                let ed = Editor::new(self.store.load(&id)?);
                self.player.seek(0);
                self.player.set_project(Some(ed.project.clone()));
                for a in ed.project.assets.values() {
                    self.analyse(a.clone());
                }
                let v = Self::state(&ed, None);
                inner.editor = Some(ed);
                v
            }
            Command::Close => {
                self.player.pause();
                self.player.hush(false);
                drop(self.recorder.lock().unwrap().take());
                if let Some(ed) = inner.editor.take() {
                    self.save_cover(&ed.project);
                }
                self.player.set_project(None);
                drop(inner);
                self.flush();
                Value::Null
            }
            Command::DeleteProject { id } => {
                if inner.editor.as_ref().is_some_and(|e| e.project.id == id) {
                    return Err("close the project first".into());
                }
                self.store.delete(&id)?;
                Value::Null
            }
            Command::State => Self::state(inner.editor.as_ref().ok_or(none)?, None),
            Command::Edit { edit, group } => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                let select = ed.apply(edit, &group)?;
                self.changed(ed);
                Self::state(ed, select)
            }
            Command::Undo | Command::Redo => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                if matches!(c, Command::Undo) { ed.undo() } else { ed.redo() };
                self.changed(ed);
                Self::state(ed, None)
            }
            Command::Import { paths } => {
                let id = inner.editor.as_ref().ok_or(none)?.project.id.clone();
                let me = self.clone();
                std::thread::spawn(move || me.import(paths, id));
                Value::Null
            }
            Command::Relink { asset, path } => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                let old = ed.project.assets.get(&asset).ok_or("unknown media")?.clone();
                let mut new = media::probe(&path)?;
                if new.kind != old.kind || new.duration + FLICKS / 10 < old.duration {
                    return Err("that file is a different type or too short to replace the original".into());
                }
                new.id = old.id;
                new.duration = old.duration;
                self.sounds.forget(&new.id);
                for x in ["pcm", "png", "peaks", "clean.pcm"] {
                    let _ = std::fs::remove_file(self.cache.join(format!("{}.{x}", new.id)));
                }
                ed.add_asset(new.clone());
                self.changed(ed);
                self.analyse(new);
                Self::state(ed, None)
            }
            Command::Play => {
                self.player.play();
                Value::Null
            }
            Command::Pause => {
                self.player.pause();
                Value::Null
            }
            Command::Seek { t } => {
                self.player.seek(t);
                Value::Null
            }
            Command::Quality { short } => {
                if short != 0 && !(120..=2160).contains(&short) {
                    return Err("unsupported preview quality".into());
                }
                self.player.shared.quality.store(short, SeqCst);
                self.player.refresh();
                Value::Null
            }
            Command::Poll => {
                let s = &self.player.shared;
                json!({
                    "t": self.player.position(), "playing": self.player.playing(),
                    "events": std::mem::take(&mut *self.events.lock().unwrap()),
                    "bounds": *s.bounds.lock().unwrap(), "errors": *s.errors.lock().unwrap(),
                    "short": s.short.load(SeqCst), "shown": s.shown.load(SeqCst),
                    "dropped": s.dropped.load(SeqCst), "render_us": s.render_us.load(SeqCst),
                    "preparing": self.preparing.load(SeqCst),
                    "recording": self.recorder.lock().unwrap().as_ref().map(Recording::status),
                    "export": inner.export.as_ref().map(|p| json!([p.done.load(SeqCst), p.total.load(SeqCst)])),
                })
            }
            Command::Export { settings } => {
                if inner.export.is_some() {
                    return Err("an export is already running".into());
                }
                let p = inner.editor.as_ref().ok_or(none)?.project.clone();
                self.player.pause();
                let progress = Arc::new(Progress::default());
                inner.export = Some(progress.clone());
                let me = self.clone();
                std::thread::spawn(move || {
                    // Sound is decoded in the background after import; make sure it is complete.
                    let r = p
                        .assets
                        .values()
                        .filter(|a| a.has_audio && std::path::Path::new(&a.path).is_file())
                        .try_for_each(|a| me.load_audio(a))
                        .and_then(|_| me.sounds.prepare(&p, &me.cache, &|| progress.cancel.load(SeqCst)))
                        .and_then(|_| export::export(p, &me.sounds, &settings, progress));
                    me.inner.lock().unwrap().export = None;
                    me.event(match r {
                        Ok(encoder) => json!({ "type": "exported", "path": settings.path, "encoder": encoder }),
                        Err(e) => json!({ "type": "export_failed", "cancelled": e == export::CANCELLED, "error": e }),
                    });
                });
                Value::Null
            }
            Command::CancelExport => {
                if let Some(p) = &inner.export {
                    p.cancel.store(true, SeqCst);
                }
                Value::Null
            }
            Command::FindBeats { clip } => {
                let ed = inner.editor.as_ref().ok_or(none)?;
                let c = ed.project.clip(&clip).ok_or("that clip no longer exists")?;
                let bank = self.sounds.snapshot();
                let (pcm, _) = bank.source(c).ok_or("the sound is still being read; try again in a moment")?;
                let (me, pcm) = (self.clone(), pcm.clone());
                std::thread::spawn(move || {
                    let beats = crate::sound::beats(&pcm);
                    me.event(json!({ "type": "beats", "clip": clip, "beats": beats }));
                });
                Value::Null
            }
            Command::Record { silent } => {
                let mut slot = self.recorder.lock().unwrap();
                if slot.is_some() || inner.export.is_some() {
                    return Err("finish what is running first".into());
                }
                let film = inner.editor.as_ref().ok_or(none)?.project.duration() > 0;
                self.player.pause();
                // `media` is where unused files are cleared out; see Store::tidy.
                let dir = self.data.join("media").join(new_id());
                std::fs::create_dir_all(&dir).map_err(|e| format!("cannot save a recording: {e}"))?;
                let r = Recording::start(dir.join("Voice.wav"), self.player.shared.clone(), film);
                match r {
                    Ok(r) => *slot = Some(r),
                    Err(e) => {
                        let _ = std::fs::remove_dir_all(dir);
                        return Err(e);
                    }
                }
                if film {
                    self.player.hush(silent);
                    self.player.play();
                }
                Value::Null
            }
            Command::StopRecording { discard } => {
                let r = self.recorder.lock().unwrap().take().ok_or("nothing is being recorded")?;
                self.player.pause();
                self.player.hush(false);
                let path = r.path.clone();
                let result = r.stop();
                let ed = inner.editor.as_mut().ok_or(none)?;
                let made = result.and_then(|at| {
                    if discard {
                        return Ok(None);
                    }
                    let mut a = media::probe(&path.to_string_lossy())?;
                    let n = ed.project.assets.values().filter(|a| a.name.starts_with("Voice ")).count();
                    a.name = format!("Voice {}", n + 1);
                    ed.add_asset(a.clone());
                    let select = ed.apply(Edit::AddMedia { asset: a.id.clone(), at, overlay: false }, "")?;
                    self.changed(ed);
                    self.analyse(a);
                    Ok(Some(Self::state(ed, select)))
                });
                if !matches!(made, Ok(Some(_))) {
                    let _ = path.parent().map(std::fs::remove_dir_all);
                }
                made?.unwrap_or_else(|| Self::state(ed, None))
            }
            Command::Options => json!({
                "filters": FILTERS, "effects": EFFECTS, "transitions": TRANSITIONS, "blends": BLENDS,
                "masks": MASKS, "anims": ANIMS, "shapes": SHAPES, "fonts": crate::raster::font_families(),
                "gpu": *self.player.shared.info.lock().unwrap(), "audio": self.player.has_audio_device(),
            }),
        })
    }

    fn event(&self, v: Value) {
        self.events.lock().unwrap().push(v);
    }

    fn import(self: Arc<Self>, paths: Vec<String>, project: String) {
        for path in paths {
            let r = media::probe(&path);
            let mut inner = self.inner.lock().unwrap();
            // The user may have closed or switched project meanwhile.
            let Some(ed) = inner.editor.as_mut().filter(|e| e.project.id == project) else { return };
            match r {
                Ok(a) => {
                    if let Some(old) = ed.project.assets.values().find(|o| o.path == a.path) {
                        self.event(json!({ "type": "imported", "asset": old.id }));
                        continue;
                    }
                    ed.add_asset(a.clone());
                    self.changed(ed);
                    self.event(json!({ "type": "imported", "asset": a.id }));
                    self.analyse(a);
                }
                Err(e) => self.event(json!({
                    "type": "import_failed", "error": e,
                    "name": std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy()),
                })),
            }
        }
    }

    fn load_audio(&self, a: &Asset) -> Result<(), String> {
        static ONE: Mutex<()> = Mutex::new(());
        // One at a time: decoding is disk-heavy and two jobs must not share a temp file.
        let _turn = ONE.lock().unwrap();
        media::cache_audio(a, &self.cache)?;
        let pcm = Arc::new(media::Pcm::load(&media::pcm_path(&self.cache, &a.id))?);
        self.sounds.insert(&a.id, pcm);
        Ok(())
    }

    /// Prepares thumbnails, sound and waveform in the background.
    fn analyse(self: &Arc<Self>, a: Asset) {
        let me = self.clone();
        std::thread::spawn(move || {
            if !std::path::Path::new(&a.path).is_file() {
                return me.event(json!({ "type": "missing", "asset": a.id }));
            }
            if a.kind != AssetKind::Audio
                && let Ok(s) = media::thumbnails(&a, &me.cache)
            {
                me.event(json!({ "type": "thumbs", "asset": a.id, "path": s.path, "tiles": s.tiles }));
            }
            if a.has_audio {
                match me.load_audio(&a) {
                    Ok(()) => {
                        let peaks = media::peaks(&me.sounds.snapshot().pcm[&a.id]);
                        let path = me.cache.join(format!("{}.peaks", a.id));
                        if std::fs::write(&path, peaks).is_ok() {
                            me.event(json!({ "type": "peaks", "asset": a.id, "path": path, "rate": media::PEAKS_PER_SECOND }));
                        }
                        if let Some(ed) = me.inner.lock().unwrap().editor.as_ref() {
                            me.player.set_project(Some(ed.project.clone()));
                        }
                        let _ = me.prepare.send(());
                    }
                    Err(e) => me.event(json!({ "type": "import_failed", "name": a.name, "error": e })),
                }
            }
        });
    }

    /// Uses the last preview frame as the project picture.
    fn save_cover(&self, p: &Project) {
        let Some(f) = self.player.shared.frame.lock().unwrap().clone() else { return };
        if p.duration() == 0 {
            return;
        }
        let k = 480.0 / f.width.max(f.height) as f32;
        let (w, h) = ((f.width as f32 * k).max(1.0) as u32, (f.height as f32 * k).max(1.0) as u32);
        let (Some(src), Some(mut out), Ok(path)) = (
            tiny_skia::PixmapRef::from_bytes(&f.data, f.width, f.height),
            tiny_skia::Pixmap::new(w, h),
            self.store.cover(&p.id),
        ) else { return };
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        out.draw_pixmap(0, 0, src, &paint, tiny_skia::Transform::from_scale(k, k), None);
        if let Ok(png) = out.encode_png() {
            let _ = std::fs::write(path, png);
        }
    }
}

fn write(store: &Store, events: &Events, p: &Project) {
    events.lock().unwrap().push(match store.save(p) {
        Ok(()) => json!({ "type": "saved" }),
        Err(e) => json!({ "type": "save_failed", "error": e }),
    });
}
