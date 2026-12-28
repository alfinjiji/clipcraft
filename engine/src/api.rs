//! The boundary with the interface: JSON commands in, JSON results out.

use crate::edit::{Edit, Editor};
use crate::export::{self, Progress, Settings};
use crate::media::{self, Sounds};
use crate::model::*;
use crate::player::Player;
use crate::record::{Recorder, Recording};
use crate::store::Shelves;
use crate::study::{self, Studies};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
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
    /// Moves a project to the recently deleted ones.
    DeleteProject { id: String },
    /// Makes a second project of one; answers with its id.
    CopyProject { id: String, name: String },
    Deleted,
    Restore { id: String },
    /// Deletes a recently deleted project for good.
    Erase { id: String },
    Templates,
    /// Makes a project from a template; answers with a `made` event.
    UseTemplate { id: String, name: String, paths: Vec<String> },
    SaveTemplate { name: String },
    DeleteTemplate { id: String },
    Settings { #[serde(default)] quality: Option<u32>, #[serde(default)] proxies: Option<bool>, #[serde(default)] hard: Option<bool>, #[serde(default)] keys: Option<BTreeMap<String, String>>, #[serde(default)] language: Option<String> },
    /// What the system says about heat, 0 to 2, and whether it wants memory back.
    Strain { #[serde(default)] heat: Option<u8>, #[serde(default)] memory: bool },
    Storage,
    ClearCache,
    State,
    /// `have` is the `rev` of the state the interface has: then only what is new comes back.
    Edit { edit: Edit, #[serde(default)] group: String, #[serde(default)] have: Option<u64> },
    Undo { #[serde(default)] have: Option<u64> },
    /// Edits the clips in a combined clip, until `GoBack`.
    GoInside { clip: String },
    GoBack,
    Redo { #[serde(default)] have: Option<u64> },
    Import { paths: Vec<String> },
    Relink { asset: String, path: String },
    Play,
    Pause,
    Seek { t: Time },
    Poll,
    /// Makes a file of the open project, or of another one while none is open.
    Export { settings: Settings, #[serde(default)] project: Option<String> },
    /// The colours of the picture on screen; see `scopes`.
    Scopes,
    /// Shows light brighter than white, as HDR exports keep it, by making everything darker.
    Dim { on: bool },
    CancelExport,
    Options,
    /// Looks from files, for the whole app.
    Looks,
    AddLook { name: String, text: String },
    DeleteLook { id: String },
    FindBeats { clip: String },
    /// Looks for people in a clip; answers with a `subject` event.
    FindSubject { clip: String },
    /// Makes a clip move with what is beneath it at `at`; answers with a `keys` event.
    FollowObject { clip: String, at: Time, #[serde(default)] resize: bool, #[serde(default)] turn: bool },
    /// Lowers a sound while others play; answers with a `keys` event.
    MakeWay { clip: String },
    /// Looks for stretches without speech; answers with a `found` event.
    FindPauses { clip: String, least: Time },
    /// Looks for the starts of new shots; answers with a `found` event.
    FindScenes { clip: String },
    /// Works out volumes that make a clip, or all on its track, equally loud.
    MatchLevel { clip: String, #[serde(default)] all: bool },
    /// Finds out by their sound how several videos of one moment lie to each other; answers
    /// with an `aligned` event that has everything the `cameras` edit wants.
    LineUp { clips: Vec<String> },
    /// Works out better colours for a clip, or those of another; answers with a `colours` event
    /// that has settings for a `props` edit.
    Colours { clip: String, #[serde(default)] like: Option<String> },
    /// Removes the colour that is seen at a place of the canvas, from its middle, at `at`; answers
    /// with a `colours` event, too.
    PickColour { clip: String, at: Time, place: [f32; 2] },
    /// Takes something out of a clip's picture. Lines are painted on the canvas at `at`: places
    /// from its middle, and widths, in canvases. Added to what was painted before with `more`.
    TakeOut { clip: String, at: Time, strokes: Vec<Stroke>, #[serde(default)] moves: bool, #[serde(default)] more: bool },
    /// Makes a project of the best moments of some files, to a tune from a file or one composed
    /// here; answers with a `made` event.
    Draft { name: String, width: u32, height: u32, fps: u32, paths: Vec<String>, #[serde(default)] tune: Option<String>, #[serde(default)] music: Option<String>, length: Time },
    StopFinding,
    /// Makes a small PNG of a picture's file, for a sticker: all of it, or only the person in it.
    /// Answers with a `cutout` event.
    CutOut { path: String, to: PathBuf, person: bool },
    /// Plays a sound file of the project or any other, a sound effect or music, on its own.
    TryOut { #[serde(default)] file: Option<PathBuf>, #[serde(default)] asset: Option<String>, #[serde(default)] sound: Option<String>, #[serde(default)] music: Option<String> },
    StopTrial,
    AddSound { sound: String, at: Time },
    /// Composes music of this length; answers with a `ready` event.
    AddMusic { music: String, length: Time, at: Time },
    /// Writes captions for one clip, or for everything; answers with a `speech` event.
    /// With `words`, answers with a `words` event instead: each word by itself.
    Transcribe { #[serde(default)] clip: Option<String>, #[serde(default)] language: Option<String>, #[serde(default)] words: bool },
    /// Writes a project and its files into one; answers with a `packed` event. Takes the open
    /// project, or while none is open the one with this id.
    Pack { path: PathBuf, #[serde(default)] project: Option<String> },
    /// Makes a project from such a file; answers with a `made` event.
    Unpack { path: PathBuf },
    StopPacking,
    StopTranscribing,
    /// Records the screen into a file. `pushed`: the desktop gives the pictures.
    RecordScreen { pushed: bool, sound: bool },
    /// The finished file comes as an event.
    StopScreen { discard: bool },
    /// Translates text clips. Their new texts come as an event.
    Translate { clips: Vec<String>, to: String },
    /// Keeps the file for one more spoken language; answers with a `language` event.
    AddLanguage { path: String },
    RemoveLanguage { language: String },
    /// Starts the microphone and, if there is something to play, playback.
    /// `again` is the sound clip it is another take of.
    Record { silent: bool, #[serde(default)] again: Option<String> },
    StopRecording { #[serde(default)] discard: bool },
}

type Events = Arc<Mutex<Vec<Value>>>;

pub struct Engine {
    inner: Mutex<Inner>,
    pub player: Player,
    sounds: Sounds,
    events: Events,
    cache: PathBuf,
    shelves: Arc<Shelves>,
    studies: Studies,
    study: Sender<()>,
    /// How far the current study of the pictures is, 0..1.
    studying: Mutex<Option<f32>>,
    /// Wakes the thread that makes light copies.
    lighten: Sender<()>,
    saver: Sender<Save>,
    data: PathBuf,
    recorder: Recorder,
    /// Wakes the thread that prepares sound.
    prepare: Sender<()>,
    preparing: AtomicBool,
    /// Held by work that `quit` waits for.
    working: Arc<()>,
    /// How often a cover was chosen for each project. Held while one is written.
    covers: Mutex<BTreeMap<String, u64>>,
}

enum Save {
    Project(Arc<Project>),
    Flush(Sender<()>),
}

#[derive(Default)]
struct Inner {
    editor: Option<Editor>,
    /// The project as the interface was last told, and the number of that.
    told: Option<Arc<Project>>,
    rev: u64,
    export: Option<Arc<Progress>>,
    prefs: Prefs,
    /// What is being tried out.
    trial: Option<String>,
    /// Music that is being composed to be tried out.
    wanted: Option<String>,
    transcript: Option<Arc<Transcript>>,
    /// The clip that the running recording is another take of.
    again: Option<String>,
    /// The recording of the screen.
    screen: Option<crate::screen::Capture>,
    /// The project file being written or read: how to end it, and how far it is.
    packing: Option<(Arc<AtomicBool>, f32)>,
    /// Ends the search for keyframes that is running.
    finding: Option<Arc<AtomicBool>>,
}

/// What the user chose in the settings; kept in `settings.json`.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    /// Preview short edge, 0 to adapt.
    quality: u32,
    proxies: bool,
    /// Let the graphics chip decode videos.
    hard: bool,
    /// Keys chosen for actions of the interface, and the language it speaks; empty is the system's.
    keys: BTreeMap<String, String>,
    language: String,
}
impl Default for Prefs {
    fn default() -> Self {
        Prefs { quality: 0, proxies: true, hard: true, keys: BTreeMap::new(), language: String::new() }
    }
}

#[derive(Default)]
struct Transcript {
    stop: Arc<AtomicBool>,
    progress: Mutex<f32>,
}

impl Engine {
    pub fn new(data: PathBuf, cache: PathBuf) -> Result<Arc<Self>, String> {
        ffmpeg_next::init().map_err(|e| e.to_string())?;
        ffmpeg_next::log::set_level(ffmpeg_next::log::Level::Fatal);
        std::fs::create_dir_all(&cache).map_err(|e| format!("cannot create the cache folder: {e}"))?;
        let shelves = Arc::new(Shelves::new(&data)?);
        // Read once now, so that drawing never waits for a file.
        crate::lut::list(&data.join("looks"));
        let mut prefs: Prefs = std::fs::read(data.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if crate::hard::allow(prefs.hard, data.join("hard.try")) && prefs.hard {
            // The app ended while the graphics chip was being tried: do without it from now on.
            prefs.hard = false;
            let _ = std::fs::write(data.join("settings.json"), json!(prefs).to_string());
        }
        let sounds = Sounds::default();
        let studies = Studies::default();
        let events: Events = Default::default();
        let (saver, rx) = channel::<Save>();
        let (st, ev) = (shelves.clone(), events.clone());
        std::thread::spawn(move || {
            let mut tidied = std::time::Instant::now();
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
                if tidied.elapsed().as_secs() >= 15 {
                    hand_back();
                    tidied = std::time::Instant::now();
                }
            }
        });
        let (prepare, work) = channel();
        let (study, look) = channel();
        let (lighten, heavy) = channel();
        let engine = Arc::new(Engine {
            inner: Default::default(),
            player: Player::new(sounds.clone(), studies.clone()),
            covers: Mutex::default(), sounds, events, cache, shelves, studies, saver, data, prepare, study, lighten,
            studying: Default::default(),
            recorder: Default::default(),
            preparing: Default::default(),
            working: Default::default(),
        });
        engine.set_prefs(&mut engine.inner.lock().unwrap(), prefs);
        type Job = (std::sync::mpsc::Receiver<()>, fn(&Engine));
        let jobs: [Job; 3] = [(work, Engine::prepare_sound), (look, Engine::study_pictures), (heavy, Engine::make_light)];
        for (wake, job) in jobs {
            let me = Arc::downgrade(&engine);
            in_background(move || {
                while wake.recv().is_ok() {
                    while wake.try_recv().is_ok() {}
                    let Some(me) = me.upgrade() else { return };
                    job(&me);
                }
            });
        }
        Ok(engine)
    }

    fn set_prefs(&self, inner: &mut Inner, p: Prefs) {
        self.player.shared.quality.store(p.quality, SeqCst);
        *self.player.shared.proxies.lock().unwrap() = p.proxies.then(|| self.cache.clone());
        inner.prefs = p;
        self.player.refresh();
        let _ = self.lighten.send(());
    }

    fn open_project(&self) -> Option<Arc<Project>> {
        self.inner.lock().unwrap().editor.as_ref().map(|e| e.project.clone())
    }

    /// Finds people and measures camera motion for the clips that need it.
    fn study_pictures(&self) {
        let Some(p) = self.open_project() else { return };
        let wanted = study::wanted(&p);
        // Work under way stays useful through edits that ask for the same.
        let moved_on = || self.open_project().is_none_or(|n| study::wanted(&n) != wanted);
        let r = self.studies.prepare(&p, &self.cache, &moved_on, &|x| *self.studying.lock().unwrap() = Some(x));
        *self.studying.lock().unwrap() = None;
        match r {
            Ok(true) => self.player.refresh(),
            Ok(false) => {}
            Err(e) => self.event(json!({ "type": "notice", "error": e })),
        }
    }

    fn make_light(&self) {
        let busy = |id: &str| {
            let i = self.inner.lock().unwrap();
            !i.prefs.proxies || crate::strain::hot() || i.export.is_some() || i.editor.as_ref().is_none_or(|e| e.project.id != id)
        };
        let Some(p) = self.open_project() else { return };
        for a in p.assets.values().filter(|a| crate::proxy::wanted(a) && Path::new(&a.path).is_file()) {
            // A file that cannot be copied is simply shown as it is.
            match crate::proxy::make(a, &self.cache, &|| busy(&p.id)) {
                Ok(true) => self.player.refresh(),
                Ok(false) => return,
                Err(_) => {}
            }
        }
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
        let _ = self.saver.send(Save::Project(ed.whole()));
        let _ = self.prepare.send(());
        let _ = self.study.send(());
    }

    /// Blocks until everything edited so far is on disk.
    pub fn flush(&self) {
        let (tx, rx) = channel();
        if self.saver.send(Save::Flush(tx)).is_ok() {
            let _ = rx.recv();
        }
    }

    /// Ends long work, waiting a moment so that it can clean up, and saves. For when the app closes.
    pub fn quit(&self) {
        self.player.pause();
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(e) = &inner.export {
                e.cancel.store(true, SeqCst);
            }
            if let Some((halt, _)) = &inner.packing {
                halt.store(true, SeqCst);
            }
            if let Some(t) = inner.transcript.take() {
                t.stop.store(true, SeqCst);
            }
            if let Some(f) = &inner.finding {
                f.store(true, SeqCst);
            }
        }
        let begin = std::time::Instant::now();
        while Arc::strong_count(&self.working) > 1 && begin.elapsed().as_secs() < 3 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        self.flush();
    }

    fn state(ed: &Editor, select: Option<String>) -> Value {
        json!({
            "project": *ed.project, "duration": ed.project.duration(), "frame": ed.project.frame(),
            "undo": ed.can_undo(), "redo": ed.can_redo(), "select": select, "inside": ed.is_inside(),
        })
    }

    /// Like `state`, but once the interface has the last one of these, clips that are as they were
    /// are only named, and media that is as it was is left out. Films can have thousands of clips.
    fn news(inner: &mut Inner, select: Option<String>, have: Option<u64>) -> Result<Value, String> {
        let ed = inner.editor.as_ref().ok_or("no project is open")?;
        let now = &ed.project;
        let old = inner.told.take().filter(|p| have == Some(inner.rev) && p.id == now.id);
        let mut v = match &old {
            None => Self::state(ed, select),
            Some(old) => {
                let known: HashMap<&str, &Clip> =
                    old.tracks.iter().flat_map(|t| &t.clips).map(|c| (c.id.as_str(), c)).collect();
                let same = old.assets == now.assets;
                let bare = Project {
                    version: now.version,
                    id: now.id.clone(),
                    name: now.name.clone(),
                    width: now.width,
                    height: now.height,
                    fps_num: now.fps_num,
                    fps_den: now.fps_den,
                    background: now.background,
                    backdrop: now.backdrop,
                    assets: if same { BTreeMap::new() } else { now.assets.clone() },
                    tracks: now.tracks.iter().map(|t| Track { clips: vec![], id: t.id.clone(), ..*t }).collect(),
                    script: now.script.clone(),
                    markers: now.markers.clone(),
                    cover: now.cover,
                };
                let mut p = json!(bare);
                for (t, to) in now.tracks.iter().zip(p["tracks"].as_array_mut().into_iter().flatten()) {
                    to["clips"] = t.clips.iter().map(|c| {
                        if known.get(c.id.as_str()).is_some_and(|k| *k == c) { json!(c.id) } else { json!(c) }
                    }).collect();
                }
                if same {
                    p["assets"] = Value::Null;
                }
                json!({
                    "project": p, "duration": now.duration(), "frame": now.frame(),
                    "undo": ed.can_undo(), "redo": ed.can_redo(), "select": select, "inside": ed.is_inside(),
                })
            }
        };
        inner.told = Some(now.clone());
        inner.rev += 1;
        v["rev"] = json!(inner.rev);
        Ok(v)
    }

    fn run(self: &Arc<Self>, c: Command) -> Result<Value, String> {
        let mut inner = self.inner.lock().unwrap();
        let none = "no project is open";
        Ok(match c {
            Command::Projects => {
                drop(inner);
                self.flush();
                json!(self.shelves.projects.list())
            }
            Command::Create { name, width, height, fps } => {
                let p = Project::new(&name, width, height, fps);
                p.validate()?;
                self.shelves.projects.save(&p)?;
                let ed = Editor::new(p);
                self.player.seek(0);
                self.changed(&ed);
                let v = Self::state(&ed, None);
                inner.editor = Some(ed);
                v
            }
            Command::Open { id } => {
                let ed = Editor::new(self.shelves.projects.load(&id)?);
                self.player.seek(0);
                self.player.set_project(Some(ed.project.clone()));
                for a in ed.project.assets.values() {
                    self.analyse(a.clone());
                }
                let v = Self::state(&ed, None);
                inner.editor = Some(ed);
                let _ = self.study.send(());
                let _ = self.lighten.send(());
                v
            }
            Command::Close => {
                self.player.pause();
                self.player.stop_trial();
                self.player.hush(false);
                if let Some(t) = inner.transcript.take() {
                    t.stop.store(true, SeqCst);
                }
                if let Some(f) = inner.finding.take() {
                    f.store(true, SeqCst);
                }
                drop(self.recorder.lock().unwrap().take());
                // Inside a combined clip, the picture is not that of the film.
                if let Some(ed) = inner.editor.take().filter(|e| e.project.cover.is_none() && !e.is_inside()) {
                    self.save_cover(&ed.project, self.shelves.projects.cover(&ed.project.id));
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
                self.shelves.projects.hand_over(&id, &self.shelves.deleted)?;
                Value::Null
            }
            Command::CopyProject { id, name } => json!(self.shelves.projects.copy(&id, &name)?),
            Command::Deleted => json!(self.shelves.deleted.list()),
            Command::Restore { id } => {
                self.shelves.deleted.hand_over(&id, &self.shelves.projects)?;
                Value::Null
            }
            Command::Erase { id } => {
                self.shelves.deleted.delete(&id)?;
                Value::Null
            }
            Command::Templates => {
                let own = self.shelves.templates.all().into_iter().map(|(p, cover)| (p, cover, true));
                let all = own.chain(crate::template::built_in().into_iter().map(|p| (p, None, false)));
                all.map(|(p, cover, own)| json!({
                    "id": p.id, "name": p.name, "width": p.width, "height": p.height, "duration": p.duration(),
                    "places": crate::template::slots(&p).len(), "cover": cover, "own": own,
                })).collect()
            }
            Command::UseTemplate { id, name, paths } => {
                if paths.len() > 200 {
                    return Err("choose fewer files".into());
                }
                let built_in = crate::template::built_in().into_iter().find(|p| p.id == id);
                let t = built_in.map_or_else(|| self.shelves.templates.load(&id), Ok)?;
                let me = self.clone();
                in_background(move || {
                    let files: Result<Vec<Asset>, String> = paths.iter().map(|p| media::probe(p)).collect();
                    let made = files.and_then(|f| crate::template::fill(&t, &f, &name)).and_then(|p| me.shelves.projects.save(&p).map(|_| p.id));
                    me.event(match made {
                        Ok(id) => json!({ "type": "made", "project": id }),
                        Err(e) => json!({ "type": "made", "error": e }),
                    });
                });
                Value::Null
            }
            Command::SaveTemplate { name } => {
                let mut p = (*inner.editor.as_ref().ok_or(none)?.whole()).clone();
                p.id = new_id();
                p.name = name.trim().into();
                p.script.clear();
                if p.every_clip().any(|c| matches!(c.0.content, Content::Film { .. })) {
                    return Err("take combined clips apart before saving a template".into());
                }
                p.tracks.iter_mut().flat_map(|t| &mut t.clips).for_each(|c| c.angles.clear());
                p.validate()?;
                if p.name.is_empty() || crate::template::slots(&p).is_empty() {
                    return Err("a template needs a name and at least one video or photo".into());
                }
                self.shelves.templates.save(&p)?;
                self.save_cover(&p, self.shelves.templates.cover(&p.id));
                Value::Null
            }
            Command::DeleteTemplate { id } => {
                self.shelves.templates.delete(&id)?;
                Value::Null
            }
            Command::Settings { quality, proxies, hard, keys, language } => {
                let mut p = inner.prefs.clone();
                p.quality = quality.unwrap_or(p.quality);
                p.proxies = proxies.unwrap_or(p.proxies);
                p.hard = hard.unwrap_or(p.hard);
                let more = keys.is_some() || language.is_some();
                p.keys = keys.unwrap_or(p.keys);
                p.language = language.unwrap_or(p.language);
                if p.keys.len() > 100 || p.keys.iter().any(|(k, v)| k.len() > 40 || v.len() > 60) || p.language.len() > 12 {
                    return Err("invalid settings".into());
                }
                if p.quality != 0 && !(120..=2160).contains(&p.quality) {
                    return Err("unsupported preview quality".into());
                }
                if more || quality.is_some() || proxies.is_some() || hard.is_some() {
                    std::fs::write(self.data.join("settings.json"), json!(p).to_string()).map_err(|e| format!("cannot save the settings: {e}"))?;
                    self.set_prefs(&mut inner, p.clone());
                    if let Some(on) = hard {
                        crate::hard::choose(on);
                    }
                }
                let mut v = json!(p);
                v["hard_works"] = json!(crate::hard::works());
                v
            }
            Command::Strain { heat, memory } => {
                if let Some(h) = heat {
                    crate::strain::heat(h);
                    let _ = self.lighten.send(());
                }
                if memory {
                    crate::strain::give_back();
                }
                self.player.refresh();
                Value::Null
            }
            Command::Storage => json!({ "cache": size(&self.cache), "media": size(&self.data.join("media")) }),
            Command::ClearCache => {
                if inner.editor.is_some() || inner.export.is_some() {
                    return Err("close the project first".into());
                }
                self.sounds.clear();
                self.studies.clear();
                for f in std::fs::read_dir(&self.cache).into_iter().flatten().flatten() {
                    // Only what the engine made: the folder also holds other caches.
                    if f.file_name().to_str().and_then(|n| n.split('.').next()).is_some_and(valid_id) {
                        let _ = std::fs::remove_file(f.path());
                    }
                }
                Value::Null
            }
            Command::State => Self::state(inner.editor.as_ref().ok_or(none)?, None),
            Command::Edit { edit, group, have } => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                let covers = matches!(edit, Edit::Cover { at: Some(_) });
                let select = ed.apply(edit, &group)?;
                self.changed(ed);
                if covers {
                    let (me, p) = (self.clone(), ed.project.clone());
                    let count = |n: &mut u64| { *n += 1; *n };
                    let turn = count(self.covers.lock().unwrap().entry(p.id.clone()).or_default());
                    in_background(move || {
                        let made = export::still(&p, &me.studies, p.cover.unwrap_or(0), 270, false);
                        let covers = me.covers.lock().unwrap();
                        // Another moment may have been chosen since, and been quicker.
                        if let (Ok((png, _)), Ok(to), true) = (made, me.shelves.projects.cover(&p.id), covers.get(&p.id) == Some(&turn)) {
                            replace(&to, &png);
                        }
                    });
                }
                Self::news(&mut inner, select, have)?
            }
            Command::GoInside { .. } | Command::GoBack => {
                if inner.transcript.is_some() || inner.finding.is_some() || self.recorder.lock().unwrap().is_some() {
                    return Err("wait until the work on this film is finished".into());
                }
                let ed = inner.editor.as_mut().ok_or(none)?;
                self.player.pause();
                let select = if let Command::GoInside { clip } = &c { ed.enter(clip).map(|_| None)? } else { ed.leave() };
                self.changed(ed);
                Self::state(ed, select)
            }
            Command::Undo { have } | Command::Redo { have } => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                if matches!(c, Command::Undo { .. }) { ed.undo() } else { ed.redo() };
                self.changed(ed);
                Self::news(&mut inner, None, have)?
            }
            Command::Import { paths } => {
                let id = inner.editor.as_ref().ok_or(none)?.project.id.clone();
                let me = self.clone();
                in_background(move || me.import(paths, id));
                Value::Null
            }
            Command::Relink { asset, path } => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                let old = ed.project.assets.get(&asset).ok_or("unknown media")?.clone();
                let mut new = media::probe(&path)?;
                if new.kind != old.kind || (old.repeats && !new.repeats) || new.duration + FLICKS / 10 < old.duration {
                    return Err("that file is a different type or too short to replace the original".into());
                }
                new.id = old.id;
                (new.duration, new.repeats, new.credit) = (old.duration, old.repeats, old.credit);
                self.sounds.forget(&new.id);
                self.studies.forget(&new.id);
                for f in std::fs::read_dir(&self.cache).into_iter().flatten().flatten() {
                    if f.file_name().to_string_lossy().starts_with(&format!("{}.", new.id)) {
                        let _ = std::fs::remove_file(f.path());
                    }
                }
                ed.add_asset(new.clone());
                self.changed(ed);
                self.analyse(new);
                let _ = self.lighten.send(());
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
            Command::Poll => {
                let s = &self.player.shared;
                if !self.player.trying() {
                    inner.trial = None;
                }
                json!({
                    "trial": inner.trial, "studying": *self.studying.lock().unwrap(),
                    "transcribing": inner.transcript.as_ref().map(|t| *t.progress.lock().unwrap()),
                    "t": self.player.position(), "playing": self.player.playing(),
                    "events": std::mem::take(&mut *self.events.lock().unwrap()),
                    "bounds": *s.bounds.lock().unwrap(), "errors": *s.errors.lock().unwrap(),
                    "loud": s.loud.each_ref().map(|v| f32::from_bits(v.swap(0, SeqCst))),
                    "short": s.short.load(SeqCst), "shown": s.shown.load(SeqCst),
                    "dropped": s.dropped.load(SeqCst), "render_us": s.render_us.load(SeqCst),
                    "packing": inner.packing.as_ref().map(|p| p.1),
                    "preparing": self.preparing.load(SeqCst),
                    "recording": self.recorder.lock().unwrap().as_ref().map(Recording::status),
                    "screen": inner.screen.as_ref().map(|s| s.status()),
                    "export": inner.export.as_ref().map(|p| json!([p.done.load(SeqCst), p.total.load(SeqCst)])),
                })
            }
            Command::Dim { on } => {
                self.player.shared.dim.store(on, SeqCst);
                self.player.refresh();
                Value::Null
            }
            Command::Scopes => {
                *self.player.shared.watched.lock().unwrap() = Some(std::time::Instant::now() + std::time::Duration::from_secs(1));
                let f = self.player.shared.frame.lock().unwrap().clone();
                f.map_or(Value::Null, |f| json!(crate::scopes::measure(&f.data, f.width, f.height)))
            }
            Command::Export { settings, project } => {
                if inner.export.is_some() {
                    return Err("an export is already running".into());
                }
                let p = match project {
                    Some(_) if inner.editor.is_some() => return Err("close the project first".into()),
                    Some(id) => Arc::new(self.shelves.projects.load(&id)?),
                    None => inner.editor.as_ref().ok_or(none)?.whole(),
                };
                self.player.pause();
                let progress = Arc::new(Progress::default());
                inner.export = Some(progress.clone());
                let me = self.clone();
                let here = self.working.clone();
                in_background(move || {
                    let _here = here;
                    // Sound is decoded in the background after import; make sure it is complete.
                    let r = p
                        .assets
                        .values()
                        .filter(|a| a.has_audio && std::path::Path::new(&a.path).is_file())
                        .try_for_each(|a| me.load_audio(a))
                        .and_then(|_| me.sounds.prepare(&p, &me.cache, &|| progress.cancel.load(SeqCst)))
                        .and_then(|_| {
                            me.studies.prepare(&p, &me.cache, &|| progress.cancel.load(SeqCst), &|x| *me.studying.lock().unwrap() = Some(x))
                        })
                        .and_then(|_| export::export(p, &me.sounds, &me.studies, &settings, progress));
                    *me.studying.lock().unwrap() = None;
                    me.inner.lock().unwrap().export = None;
                    let _ = me.lighten.send(());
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
            Command::Looks => {
                let all = crate::lut::list(&self.data.join("looks"));
                json!(all.into_iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>())
            }
            Command::AddLook { name, text } => {
                drop(inner);
                json!(crate::lut::add(&self.data.join("looks"), &name, &text)?)
            }
            Command::DeleteLook { id } => {
                crate::lut::delete(&self.data.join("looks"), &id)?;
                Value::Null
            }
            Command::FindBeats { clip } => {
                let ed = inner.editor.as_ref().ok_or(none)?;
                let c = ed.project.clip(&clip).ok_or("that clip no longer exists")?;
                let bank = self.sounds.snapshot();
                let (pcm, _) = bank.source(c).ok_or("the sound is still being read; try again in a moment")?;
                let (me, pcm) = (self.clone(), pcm.clone());
                in_background(move || {
                    let beats = crate::sound::beats(&pcm);
                    me.event(json!({ "type": "beats", "clip": clip, "beats": beats }));
                });
                Value::Null
            }
            Command::FindSubject { clip } => {
                let ed = inner.editor.as_ref().ok_or(none)?;
                // A project of just this clip, asking for its people.
                let mut p = (*ed.project).clone();
                for t in &mut p.tracks {
                    t.clips.retain(|c| c.id == clip);
                    t.clips.iter_mut().for_each(|c| (c.props.cutout, c.props.stabilise) = (true, 0.0));
                }
                let c = p.clip(&clip).ok_or("that clip no longer exists")?.clone();
                let me = self.clone();
                in_background(move || {
                    let own = Studies::default();
                    let gone = || me.open_project().is_none_or(|n| n.id != p.id);
                    let r = own.prepare(&p, &me.cache, &gone, &|x| *me.studying.lock().unwrap() = Some(x));
                    *me.studying.lock().unwrap() = None;
                    match r {
                        _ if gone() => {}
                        Ok(_) => me.event(json!({ "type": "subject", "clip": clip, "points": own.subject(&p, &c) })),
                        Err(e) => me.event(json!({ "type": "subject", "clip": clip, "error": e })),
                    }
                });
                Value::Null
            }
            Command::FollowObject { .. } | Command::MakeWay { .. } => {
                if inner.finding.is_some() {
                    return Err("wait for the current search to finish".into());
                }
                let p = inner.editor.as_ref().ok_or(none)?.project.clone();
                let id = match &c {
                    Command::FollowObject { clip, .. } | Command::MakeWay { clip } => clip.clone(),
                    _ => unreachable!(),
                };
                let target = p.clip(&id).ok_or("that clip no longer exists")?.clone();
                if let Command::FollowObject { at, .. } = &c
                    && (*at < target.start || *at >= target.end() || crate::follow::beneath(&p, &target, *at, &self.studies).is_none())
                {
                    return Err("put it over the thing to follow in a video first, and the playhead where both can be seen".into());
                }
                let halt = Arc::new(AtomicBool::new(false));
                inner.finding = Some(halt.clone());
                let me = self.clone();
                in_background(move || {
                    let gone = || halt.load(SeqCst) || me.open_project().is_none_or(|n| n.id != p.id);
                    let r = match c {
                        Command::FollowObject { at, resize, turn, .. } => {
                            let r = crate::follow::keys(&p, &target, at, resize, turn, &me.studies, &gone, &|x| *me.studying.lock().unwrap() = Some(x));
                            *me.studying.lock().unwrap() = None;
                            r
                        }
                        _ => p
                            .assets
                            .values()
                            .filter(|a| a.has_audio && Path::new(&a.path).is_file())
                            .try_for_each(|a| me.load_audio(a))
                            .and_then(|_| crate::voice::make_way(&p, &me.sounds.snapshot(), &target, &gone).ok_or("nothing else is heard while this plays".into()))
                            .map(|k| vec![("volume", k)]),
                    };
                    let stopped = gone();
                    let mut inner = me.inner.lock().unwrap();
                    inner.finding.take_if(|f| Arc::ptr_eq(f, &halt));
                    drop(inner);
                    me.event(match r {
                        _ if stopped => json!({ "type": "keys", "clip": id }),
                        Ok(k) => json!({ "type": "keys", "clip": id, "keys": k.into_iter().collect::<std::collections::BTreeMap<_, _>>() }),
                        Err(e) => json!({ "type": "keys", "clip": id, "error": e }),
                    });
                });
                Value::Null
            }
            Command::FindPauses { .. } | Command::FindScenes { .. } | Command::MatchLevel { .. } => {
                if inner.finding.is_some() {
                    return Err("wait for the current search to finish".into());
                }
                let p = inner.editor.as_ref().ok_or(none)?.project.clone();
                let (Command::FindPauses { clip: id, .. } | Command::FindScenes { clip: id } | Command::MatchLevel { clip: id, .. }) = &c else { unreachable!() };
                let id = id.clone();
                let (ti, ci) = p.find(&id).ok_or("that clip no longer exists")?;
                let target = p.tracks[ti].clips[ci].clone();
                let asset = match &target.content {
                    Content::Media { asset, frozen: false, .. } => p.assets.get(asset).cloned(),
                    _ => None,
                };
                let asset = asset.filter(|a| if matches!(c, Command::FindScenes { .. }) { a.kind == AssetKind::Video } else { a.has_audio });
                let asset = asset.ok_or("there is nothing to look for in this clip")?;
                let halt = Arc::new(AtomicBool::new(false));
                inner.finding = Some(halt.clone());
                let me = self.clone();
                in_background(move || {
                    let gone = || halt.load(SeqCst) || me.open_project().is_none_or(|n| n.id != p.id);
                    let sound = |clips: &[Clip]| {
                        let used = |a: &&Asset| clips.iter().any(|c| matches!(&c.content, Content::Media { asset, .. } if *asset == a.id));
                        p.assets.values().filter(|a| a.has_audio && Path::new(&a.path).is_file()).filter(used).try_for_each(|a| me.load_audio(a))
                    };
                    let r = match c {
                        Command::FindPauses { least, .. } => sound(std::slice::from_ref(&target)).map(|_| {
                            json!({ "spans": crate::find::pauses(&p, &me.sounds.snapshot(), &target, least.clamp(FLICKS / 5, 60 * FLICKS), &gone) })
                        }),
                        Command::MatchLevel { all, .. } => {
                            let clips = if all { &p.tracks[ti].clips[..] } else { std::slice::from_ref(&target) };
                            sound(clips).map(|_| {
                                let bank = me.sounds.snapshot();
                                let own = |c: &Clip| !c.keys.contains_key("volume") && c.props.volume > 0.0;
                                let list = clips.iter().filter(|c| own(c)).filter_map(|c| Some((c.id.clone(), crate::find::level(&p, &bank, c, &gone)?)));
                                json!({ "volumes": list.collect::<std::collections::BTreeMap<_, _>>() })
                            })
                        }
                        _ => {
                            let r = crate::find::scenes(&p, &target, &asset, &gone, &|x| *me.studying.lock().unwrap() = Some(x));
                            *me.studying.lock().unwrap() = None;
                            r.map(|t| json!({ "times": t }))
                        }
                    };
                    let stopped = gone();
                    let mut inner = me.inner.lock().unwrap();
                    inner.finding.take_if(|f| Arc::ptr_eq(f, &halt));
                    // Moments found in a clip are wrong once it has been moved or cut.
                    let same = inner.editor.as_ref().is_some_and(|e| e.project.clip(&id) == Some(&target));
                    drop(inner);
                    let mut e = match r {
                        _ if stopped => json!({}),
                        Ok(_) if !same => json!({ "error": "the clip was changed meanwhile; try again" }),
                        Ok(v) => v,
                        Err(e) => json!({ "error": e }),
                    };
                    (e["type"], e["clip"]) = (json!("found"), json!(id));
                    me.event(e);
                });
                Value::Null
            }
            Command::LineUp { clips } => {
                if inner.finding.is_some() {
                    return Err("wait for the current search to finish".into());
                }
                let p = inner.editor.as_ref().ok_or(none)?.project.clone();
                let mut list = vec![];
                for id in clips.iter().take(ANGLES + 1) {
                    let (ti, _) = p.find(id).ok_or("that clip no longer exists")?;
                    let c = p.clip(id).ok_or("that clip no longer exists")?;
                    let a = match &c.content {
                        Content::Media { asset, frozen: false, .. } => p.assets.get(asset).filter(|a| a.kind == AssetKind::Video && a.has_audio),
                        _ => None,
                    };
                    let a = a.filter(|_| p.tracks[ti].kind != TrackKind::Audio).ok_or("choose only videos with sound")?.clone();
                    if !Path::new(&a.path).is_file() {
                        return Err(format!("\"{}\" is missing", a.name));
                    }
                    if list.iter().any(|(_, _, b): &(usize, Clip, Asset)| b.id == a.id) {
                        return Err("choose each video only once".into());
                    }
                    list.push((ti, c.clone(), a));
                }
                if !(2..=ANGLES).contains(&list.len()) {
                    return Err(format!("choose 2 to {ANGLES} videos of the same moment"));
                }
                // The one on the main track stays; the others become its cameras.
                list.sort_by_key(|(ti, c, _)| (*ti, c.start));
                let halt = Arc::new(AtomicBool::new(false));
                inner.finding = Some(halt.clone());
                let me = self.clone();
                in_background(move || {
                    let gone = || halt.load(SeqCst) || me.open_project().is_none_or(|n| n.id != p.id);
                    let work = || -> Result<Vec<Angle>, String> {
                        list.iter().try_for_each(|(_, _, a)| if gone() { Ok(()) } else { me.load_audio(a) })?;
                        let bank = me.sounds.snapshot();
                        let sound = |a: &Asset| bank.pcm.get(&a.id).cloned().ok_or_else(|| format!("\"{}\" cannot be heard", a.name));
                        let first = sound(&list[0].2)?;
                        let mut out = vec![Angle { asset: list[0].2.id.clone(), shift: 0 }];
                        for (_, _, a) in &list[1..] {
                            let shift = crate::align::shift(first.samples(), sound(a)?.samples(), &gone);
                            if gone() {
                                return Ok(vec![]);
                            }
                            let shift = shift.ok_or_else(|| format!("\"{}\" and \"{}\" did not hear the same", list[0].2.name, a.name))?;
                            out.push(Angle { asset: a.id.clone(), shift });
                        }
                        Ok(out)
                    };
                    let r = work();
                    let stopped = gone();
                    let mut inner = me.inner.lock().unwrap();
                    inner.finding.take_if(|f| Arc::ptr_eq(f, &halt));
                    drop(inner);
                    let ids: Vec<&String> = list.iter().map(|l| &l.1.id).collect();
                    me.event(match r {
                        _ if stopped => json!({ "type": "aligned" }),
                        Ok(angles) => json!({ "type": "aligned", "clip": ids[0], "angles": angles, "remove": ids[1..] }),
                        Err(e) => json!({ "type": "aligned", "error": e }),
                    });
                });
                Value::Null
            }
            Command::Colours { .. } | Command::PickColour { .. } => {
                if inner.finding.is_some() {
                    return Err("wait for the current search to finish".into());
                }
                let p = inner.editor.as_ref().ok_or(none)?.project.clone();
                let (clip, like, spot) = match c {
                    Command::Colours { clip, like } => (clip, like, None),
                    Command::PickColour { clip, at, place } => (clip, None, Some((at, place))),
                    _ => unreachable!(),
                };
                let target = p.clip(&clip).ok_or("that clip no longer exists")?.clone();
                let other = like.map(|id| p.clip(&id).cloned().ok_or("that clip no longer exists")).transpose()?;
                let halt = Arc::new(AtomicBool::new(false));
                inner.finding = Some(halt.clone());
                let me = self.clone();
                in_background(move || {
                    let r = match spot {
                        Some((at, place)) => crate::tone::pick(&p, &target, at, place, &me.studies).map(|c| json!({ "chroma": true, "chroma_color": c })),
                        None => crate::tone::settings(&p, &target, other.as_ref(), &me.studies),
                    };
                    let gone = halt.load(SeqCst) || me.open_project().is_none_or(|n| n.id != p.id);
                    me.inner.lock().unwrap().finding.take_if(|f| Arc::ptr_eq(f, &halt));
                    me.event(match r {
                        _ if gone => json!({ "type": "colours", "clip": clip }),
                        Ok(v) => json!({ "type": "colours", "clip": clip, "props": v }),
                        Err(e) => json!({ "type": "colours", "clip": clip, "error": e }),
                    });
                });
                Value::Null
            }
            Command::TakeOut { clip, at, strokes, moves, more } => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                let p = ed.project.clone();
                let c = p.clip(&clip).ok_or("that clip no longer exists")?;
                if !matches!(c.content, Content::Media { .. }) {
                    return Err("choose a video or photo".into());
                }
                let k = crate::follow::picture_scale(&p, c, at, &self.studies).ok_or("choose a video or photo")?;
                let mut erase = if more { c.props.erase.clone() } else { vec![] };
                for s in strokes {
                    let points = crate::follow::into_picture(&p, c, at, &s.points, &self.studies).ok_or("choose a video or photo")?;
                    let points: Vec<[f32; 2]> = points.into_iter().map(|p| p.map(|v| v.clamp(-1.2, 1.2))).collect();
                    erase.push(Stroke { size: (s.size * k).clamp(0.002, 1.0), points });
                }
                let shown = match &c.content {
                    Content::Media { asset, .. } => p.assets.get(asset).map_or(0, |a| c.shown_time(at, p.frame(), a)),
                    _ => 0,
                };
                // Lines painted later belong to the moment the first ones were painted at.
                let first = if more && !c.props.erase.is_empty() { c.props.erase_at } else { shown };
                let patch = json!({ "erase": erase, "erase_at": first, "erase_moves": moves });
                let select = ed.apply(Edit::Props { clip, patch }, "")?;
                self.changed(ed);
                Self::state(ed, select)
            }
            Command::Draft { name, width, height, fps, paths, tune, music, length } => {
                if inner.packing.is_some() || inner.editor.is_some() {
                    return Err("close the project first".into());
                }
                if paths.is_empty() || paths.len() > crate::draft::FILES {
                    return Err(format!("choose 1 to {} videos or photos", crate::draft::FILES));
                }
                if music.as_ref().is_some_and(|m| !crate::music::names().contains(&m.as_str())) {
                    return Err("unknown music".into());
                }
                let p = Project::new(&name, width, height, fps);
                p.validate()?;
                let halt = Arc::new(AtomicBool::new(false));
                inner.packing = Some((halt.clone(), 0.0));
                let me = self.clone();
                let here = self.working.clone();
                in_background(move || {
                    let _here = here;
                    let r = me.draft(p, &paths, tune, music, length.clamp(5 * FLICKS, 600 * FLICKS), &halt);
                    me.inner.lock().unwrap().packing = None;
                    me.event(match r {
                        Ok(id) => json!({ "type": "made", "project": id }),
                        Err(e) => json!({ "type": "made", "cancelled": e == export::CANCELLED, "error": e }),
                    });
                });
                Value::Null
            }
            Command::CutOut { path, to, person } => {
                let me = self.clone();
                let here = self.working.clone();
                in_background(move || {
                    let _here = here;
                    let r = crate::study::cut_out(&path, person).and_then(|png| std::fs::write(&to, png).map_err(|e| format!("cannot write the sticker: {e}")));
                    me.event(match r {
                        Ok(()) => json!({ "type": "cutout", "path": to }),
                        Err(e) => json!({ "type": "cutout", "path": to, "error": e }),
                    });
                });
                Value::Null
            }
            Command::StopFinding => {
                if let Some(f) = &inner.finding {
                    f.store(true, SeqCst);
                }
                Value::Null
            }
            Command::TryOut { file: Some(f), .. } => {
                if self.recorder.lock().unwrap().is_some() || inner.export.is_some() {
                    return Err("finish what is running first".into());
                }
                self.player.stop_trial();
                let name = f.to_string_lossy().into_owned();
                inner.wanted = Some(name.clone());
                let me = self.clone();
                in_background(move || {
                    let r = me.read_once(&name);
                    let mut inner = me.inner.lock().unwrap();
                    let busy = inner.editor.is_none() || inner.export.is_some() || me.recorder.lock().unwrap().is_some();
                    if inner.wanted.as_ref() != Some(&name) || busy {
                        return;
                    }
                    inner.wanted = None;
                    match r.and_then(|pcm| me.player.try_out(Arc::new(pcm))) {
                        Ok(()) => inner.trial = Some(name),
                        Err(e) => me.event(json!({ "type": "notice", "error": e })),
                    }
                });
                Value::Null
            }
            Command::TryOut { music: Some(m), .. } => {
                if self.recorder.lock().unwrap().is_some() || inner.export.is_some() {
                    return Err("finish what is running first".into());
                }
                if !crate::music::names().contains(&m.as_str()) {
                    return Err("unknown music".into());
                }
                self.player.stop_trial();
                inner.wanted = Some(m.clone());
                let me = self.clone();
                in_background(move || {
                    let pcm = Arc::new(media::Pcm::made(crate::music::make(&m, 24.0)));
                    let mut inner = me.inner.lock().unwrap();
                    // Something else may have been chosen since.
                    let busy = inner.editor.is_none() || inner.export.is_some() || me.recorder.lock().unwrap().is_some();
                    if inner.wanted.as_ref() != Some(&m) || busy {
                        return;
                    }
                    inner.wanted = None;
                    match me.player.try_out(pcm) {
                        Ok(()) => inner.trial = Some(m),
                        Err(e) => me.event(json!({ "type": "notice", "error": e })),
                    }
                });
                Value::Null
            }
            Command::TryOut { asset, sound, .. } => {
                inner.wanted = None;
                if self.recorder.lock().unwrap().is_some() || inner.export.is_some() {
                    return Err("finish what is running first".into());
                }
                let pcm = match (&asset, &sound) {
                    (Some(a), _) => self.sounds.snapshot().pcm.get(a).cloned().ok_or("the sound is still being read; try again in a moment")?,
                    (_, Some(s)) => Arc::new(media::Pcm::made(crate::fx::make(s))),
                    _ => return Err("nothing to play".into()),
                };
                if pcm.samples().is_empty() {
                    return Err("nothing to play".into());
                }
                self.player.try_out(pcm)?;
                inner.trial = asset.or(sound);
                Value::Null
            }
            Command::StopTrial => {
                inner.wanted = None;
                self.player.stop_trial();
                Value::Null
            }
            Command::AddSound { sound, at } => {
                let ed = inner.editor.as_mut().ok_or(none)?;
                if !crate::fx::SOUNDS.contains(&sound.as_str()) {
                    return Err("unknown sound effect".into());
                }
                let name = format!("{}{}", sound[..1].to_uppercase(), &sound[1..]);
                let file = format!("{name} effect.wav");
                let old = ed.project.assets.values().find(|a| Path::new(&a.path).file_name().is_some_and(|f| *f == *file) && Path::new(&a.path).is_file()).cloned();
                let a = match old {
                    Some(a) => a,
                    None => {
                        let samples = crate::fx::make(&sound);
                        let dir = self.data.join("media").join(new_id());
                        let path = dir.join(file);
                        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, crate::fx::wav(&samples))).map_err(|e| format!("cannot save the sound: {e}"))?;
                        let mut a = media::probe(&path.to_string_lossy())?;
                        a.name = name;
                        ed.add_asset(a.clone());
                        self.analyse(a.clone());
                        a
                    }
                };
                let select = ed.apply(Edit::AddMedia { asset: a.id, at, overlay: false, sound: false }, "")?;
                self.changed(ed);
                Self::state(ed, select)
            }
            Command::AddMusic { music, length, at } => {
                let id = inner.editor.as_ref().ok_or(none)?.project.id.clone();
                if !crate::music::names().contains(&music.as_str()) {
                    return Err("unknown music".into());
                }
                let me = self.clone();
                in_background(move || {
                    let name = format!("{}{}", music[..1].to_uppercase(), &music[1..]);
                    let samples = crate::music::make(&music, seconds(length).clamp(5.0, 600.0) as f32);
                    let dir = me.data.join("media").join(new_id());
                    let path = dir.join(format!("{name}.wav"));
                    let saved = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, crate::fx::wav(&samples)));
                    let made = saved.map_err(|e| format!("cannot save the music: {e}")).and_then(|_| media::probe(&path.to_string_lossy()));
                    let mut inner = me.inner.lock().unwrap();
                    let ed = inner.editor.as_mut().filter(|e| e.project.id == id);
                    match (made, ed) {
                        (Ok(mut a), Some(ed)) => {
                            a.name = name;
                            ed.add_asset(a.clone());
                            me.changed(ed);
                            drop(inner);
                            me.event(json!({ "type": "ready", "asset": a.id, "at": at }));
                            me.analyse(a);
                        }
                        (r, _) => {
                            drop(inner);
                            let _ = std::fs::remove_dir_all(&dir);
                            if let Err(e) = r {
                                me.event(json!({ "type": "ready", "error": e }));
                            }
                        }
                    }
                });
                Value::Null
            }
            Command::Transcribe { clip, language, words } => {
                if inner.transcript.is_some() {
                    return Err("captions are already being written".into());
                }
                let mut p = (*inner.editor.as_ref().ok_or(none)?.project).clone();
                if let Some(id) = &clip {
                    p.clip(id).ok_or("that clip no longer exists")?;
                    for t in &mut p.tracks {
                        t.muted = false;
                        t.clips.retain(|c| c.id == *id);
                        t.clips.iter_mut().for_each(|c| c.transition = None);
                    }
                }
                let from = p.tracks.iter().flat_map(|t| &t.clips).filter(|c| matches!(c.content, Content::Media { .. } | Content::Film { .. })).map(|c| c.start).min().unwrap_or(0);
                let job = Arc::new(Transcript::default());
                inner.transcript = Some(job.clone());
                let me = self.clone();
                let here = self.working.clone();
                in_background(move || {
                    let _here = here;
                    let used = |a: &&Asset| p.every_clip().any(|c| matches!(&c.0.content, Content::Media { asset, .. } if *asset == a.id));
                    let heard = job.clone();
                    let r = p
                        .assets
                        .values()
                        .filter(|a| a.has_audio && Path::new(&a.path).is_file())
                        .filter(used)
                        .try_for_each(|a| me.load_audio(a))
                        .and_then(|_| {
                            let sound = crate::speech::hear(&p, &me.sounds.snapshot(), from, &job.stop);
                            crate::speech::listen(&sound, language.as_deref(), words, &me.data.join("speech"), job.stop.clone(), Arc::new(move |x| *heard.progress.lock().unwrap() = x))
                        });
                    let mut inner = me.inner.lock().unwrap();
                    // Closed or cancelled meanwhile: nobody is waiting.
                    if inner.transcript.take_if(|t| Arc::ptr_eq(t, &job)).is_none() || job.stop.load(SeqCst) {
                        return;
                    }
                    me.event(match r {
                        Ok(mut lines) => {
                            lines.iter_mut().for_each(|l| (l.start, l.end) = (l.start + from, l.end + from));
                            json!({ "type": if words { "words" } else { "speech" }, "clip": clip, "lines": lines })
                        }
                        Err(e) => json!({ "type": "speech", "error": e }),
                    });
                });
                Value::Null
            }
            Command::Translate { clips, to } => {
                if inner.transcript.is_some() {
                    return Err("captions are already being written".into());
                }
                let p = inner.editor.as_ref().ok_or(none)?.project.clone();
                let file = crate::speech::extra(&self.data.join("speech"), crate::speech::TRANSLATION).ok_or("add the translation file first")?;
                let mut lines = vec![];
                for id in clips {
                    let c = p.clip(&id).ok_or("that clip no longer exists")?;
                    let Content::Text(style) = &c.content else { return Err("only text can be translated".into()) };
                    lines.push((c.start, c.end(), style.marked().0, id));
                }
                lines.sort_by_key(|l| l.0);
                let job = Arc::new(Transcript::default());
                inner.transcript = Some(job.clone());
                let me = self.clone();
                let here = self.working.clone();
                in_background(move || {
                    let _here = here;
                    let texts: Vec<_> = lines.iter().map(|l| (l.0, l.1, l.2.as_str())).collect();
                    let r = crate::translate::captions(&file, &texts, &to, &job.stop, &|x| *job.progress.lock().unwrap() = x);
                    let mut inner = me.inner.lock().unwrap();
                    if inner.transcript.take_if(|t| Arc::ptr_eq(t, &job)).is_none() || job.stop.load(SeqCst) {
                        return;
                    }
                    me.event(match r {
                        Ok(new) => {
                            let lines: Vec<_> = lines.iter().zip(new).map(|(l, text)| json!({ "clip": l.3, "text": text })).collect();
                            json!({ "type": "translated", "lines": lines })
                        }
                        Err(e) => json!({ "type": "translated", "error": e }),
                    });
                });
                Value::Null
            }
            Command::AddLanguage { path } => {
                let me = self.clone();
                in_background(move || {
                    let r = crate::speech::add(&me.data.join("speech"), Path::new(&path));
                    // On a phone the chosen file is a copy made for this.
                    if Path::new(&path).starts_with(me.data.join("media")) {
                        let _ = std::fs::remove_file(&path);
                    }
                    me.event(match r {
                        Ok(l) => json!({ "type": "language", "added": l }),
                        Err(e) => json!({ "type": "language", "error": e }),
                    });
                });
                Value::Null
            }
            Command::RemoveLanguage { language } => {
                if inner.transcript.is_some() {
                    return Err("wait until the captions are written".into());
                }
                crate::speech::remove(&self.data.join("speech"), &language)?;
                Value::Null
            }
            Command::Pack { .. } | Command::Unpack { .. } => {
                if inner.packing.is_some() {
                    return Err("wait until the other project file is finished".into());
                }
                let open = match &c {
                    Command::Pack { project: Some(_), .. } if inner.editor.is_some() => return Err("close the project first".into()),
                    Command::Pack { project: Some(id), .. } => Some(Arc::new(self.shelves.projects.load(id)?)),
                    Command::Pack { .. } => Some(inner.editor.as_ref().ok_or(none)?.whole()),
                    _ => None,
                };
                let halt = Arc::new(AtomicBool::new(false));
                inner.packing = Some((halt.clone(), 0.0));
                let me = self.clone();
                let here = self.working.clone();
                in_background(move || {
                    let _here = here;
                    let stop = || halt.load(SeqCst);
                    let progress = |x: f32| {
                        if let Some(p) = &mut me.inner.lock().unwrap().packing {
                            p.1 = x;
                        }
                    };
                    let looks = me.data.join("looks");
                    let event = match c {
                        Command::Pack { path, .. } => match crate::store::pack(&open.unwrap(), &looks, &path, &stop, &progress) {
                            Ok(()) => json!({ "type": "packed", "path": path }),
                            Err(e) => json!({ "type": "packed", "cancelled": e == export::CANCELLED, "error": e }),
                        },
                        Command::Unpack { path } => {
                            let r = crate::store::unpack(&path, &me.data.join("media"), &looks, &stop, &progress)
                                .and_then(|p| me.shelves.projects.save(&p).map(|_| p.id));
                            // On a phone the chosen file is a copy made for this.
                            if path.starts_with(me.data.join("media")) {
                                let _ = std::fs::remove_file(&path);
                            }
                            match r {
                                Ok(id) => json!({ "type": "made", "project": id }),
                                Err(e) => json!({ "type": "made", "cancelled": e == export::CANCELLED, "error": e }),
                            }
                        }
                        _ => unreachable!(),
                    };
                    me.inner.lock().unwrap().packing = None;
                    me.event(event);
                });
                Value::Null
            }
            Command::StopPacking => {
                if let Some(p) = &inner.packing {
                    p.0.store(true, SeqCst);
                }
                Value::Null
            }
            Command::StopTranscribing => {
                // The model ends its current step first, unseen; see `listen`.
                if let Some(t) = inner.transcript.take() {
                    t.stop.store(true, SeqCst);
                }
                Value::Null
            }
            Command::Record { silent, again } => {
                let mut slot = self.recorder.lock().unwrap();
                if slot.is_some() || inner.export.is_some() {
                    return Err("finish what is running first".into());
                }
                let p = &inner.editor.as_ref().ok_or(none)?.project;
                let film = p.duration() > 0;
                let from = match &again {
                    Some(id) => Some(p.clip(id).ok_or("that clip no longer exists")?.start),
                    None => None,
                };
                self.player.pause();
                if let Some(t) = from {
                    self.player.seek(t);
                }
                // `media` is where unused files are cleared out; see Store::tidy.
                let dir = self.data.join("media").join(new_id());
                std::fs::create_dir_all(&dir).map_err(|e| format!("cannot save a recording: {e}"))?;
                let r = Recording::start(dir.join("Voice.wav"), self.player.shared.clone(), film);
                match r {
                    Ok(r) => (*slot, inner.again) = (Some(r), again),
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
            Command::RecordScreen { pushed, sound } => {
                if inner.screen.is_some() || inner.export.is_some() || self.recorder.lock().unwrap().is_some() {
                    return Err("finish what is running first".into());
                }
                self.player.pause();
                let dir = self.data.join("media").join(new_id());
                std::fs::create_dir_all(&dir).map_err(|e| format!("cannot save a recording: {e}"))?;
                inner.screen = Some(crate::screen::Capture::start(&dir, pushed, sound, self.player.shared.clone()).inspect_err(|_| drop(std::fs::remove_dir_all(&dir)))?);
                Value::Null
            }
            Command::StopScreen { discard } => {
                let r = inner.screen.take().ok_or("the screen is not being recorded")?;
                let me = self.clone();
                in_background(move || {
                    let dir = r.path.parent().map(Path::to_path_buf);
                    let done = r.stop();
                    if let Some(dir) = dir.filter(|_| discard || done.is_err()) {
                        let _ = std::fs::remove_dir_all(dir);
                    }
                    me.event(match done {
                        _ if discard => json!({ "type": "screen" }),
                        Ok(path) => json!({ "type": "screen", "path": path }),
                        Err(e) => json!({ "type": "screen", "error": e }),
                    });
                });
                Value::Null
            }
            Command::StopRecording { discard } => {
                let r = self.recorder.lock().unwrap().take().ok_or("nothing is being recorded")?;
                self.player.pause();
                self.player.hush(false);
                let path = r.path.clone();
                let result = r.stop();
                let again = inner.again.take();
                let ed = inner.editor.as_mut().ok_or(none)?;
                let made = result.and_then(|at| {
                    if discard {
                        return Ok(None);
                    }
                    let mut a = media::probe(&path.to_string_lossy())?;
                    let n = ed.project.assets.values().filter(|a| a.name.starts_with("Voice ")).count();
                    a.name = format!("Voice {}", n + 1);
                    ed.add_asset(a.clone());
                    // If the first was deleted meanwhile, this one stands alone.
                    let edit = match again.filter(|id| ed.project.clip(id).is_some()) {
                        Some(clip) => Edit::AddTake { clip, asset: a.id.clone(), at },
                        None => Edit::AddMedia { asset: a.id.clone(), at, overlay: false, sound: false },
                    };
                    let select = ed.apply(edit, "")?;
                    self.changed(ed);
                    self.analyse(a);
                    Ok(Some(Self::state(ed, select)))
                });
                if !matches!(made, Ok(Some(_))) {
                    let _ = path.parent().map(std::fs::remove_dir_all);
                }
                made?.unwrap_or_else(|| Self::state(ed, None))
            }
            Command::Options => {
                let (speech, more) = crate::speech::languages(&self.data.join("speech"));
                json!({
                    "filters": FILTERS, "effects": EFFECTS, "transitions": TRANSITIONS, "blends": BLENDS,
                    "masks": MASKS, "anims": ANIMS, "shapes": SHAPES, "moving": MOVING, "erase": crate::erase::fills(),  "loops": LOOPS, "voices": VOICES, "keeps": if crate::split::available() { KEEPS } else { &[] }, "music": crate::music::names(), "reveals": REVEALS, "sounds": crate::fx::SOUNDS,
                    "speech": speech, "more_speech": more, "translations": crate::translate::LANGUAGES,
                    "files": crate::speech::EXTRA.iter().map(|e| json!({
                        "name": e.name, "file": e.file, "languages": e.languages, "size": e.size,
                        "added": crate::speech::extra(&self.data.join("speech"), e.name).is_some(),
                    })).collect::<Vec<_>>(), "fonts": crate::raster::font_families(),
                    "gpu": *self.player.shared.info.lock().unwrap(), "audio": self.player.has_audio_device(), "hdr": export::hdr(), "clear": export::clear(), "screen": crate::screen::available(),
                })
            }
        })
    }

    fn draft(&self, p: Project, paths: &[String], tune: Option<String>, music: Option<String>, length: Time, halt: &AtomicBool) -> Result<String, String> {
        let stop = || halt.load(SeqCst);
        let check = || if stop() { Err(export::CANCELLED.to_string()) } else { Ok(()) };
        let progress = |x: f32| {
            if let Some(p) = &mut self.inner.lock().unwrap().packing {
                p.1 = x;
            }
        };
        let tune = match (tune, music) {
            (Some(path), _) => Some((media::probe(&path)?, None)),
            (_, Some(name)) => {
                let title = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
                let samples = crate::music::make(&name, (seconds(length) + 2.0) as f32);
                let dir = self.data.join("media").join(new_id());
                let path = dir.join(format!("{title}.wav"));
                std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, crate::fx::wav(&samples))).map_err(|e| format!("cannot save the music: {e}"))?;
                Some((Asset { name: title, ..media::probe(&path.to_string_lossy())? }, Some(media::Pcm::made(samples))))
            }
            _ => None,
        };
        let tune = match tune {
            Some((a, _)) if !a.has_audio => return Err(format!("\"{}\" has no sound", a.name)),
            Some((a, pcm)) => {
                let pcm = match pcm {
                    Some(p) => p,
                    None => {
                        media::cache_audio(&a, &self.cache)?;
                        media::Pcm::load(&media::pcm_path(&self.cache, &a.id))?
                    }
                };
                Some(crate::draft::Tune { beats: crate::sound::beats(&pcm), asset: Asset { kind: AssetKind::Audio, ..a } })
            }
            None => None,
        };
        let mut files = vec![];
        for (i, path) in paths.iter().enumerate() {
            check()?;
            let part = |x: f32| progress((i as f32 + x) / paths.len() as f32);
            let a = media::probe(path)?;
            let moments = if a.kind == AssetKind::Video { crate::draft::study(&a, &stop, &part)? } else { vec![] };
            files.push((a, moments));
        }
        check()?;
        let p = crate::draft::cut(p, &files, tune, length)?;
        self.shelves.projects.save(&p)?;
        Ok(p.id)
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
                Ok(mut a) => {
                    a.credit = self.credit(&a.path);
                    if let Some(old) = ed.project.assets.values().find(|o| o.path == a.path) {
                        self.event(json!({ "type": "imported", "asset": old.id }));
                        continue;
                    }
                    ed.add_asset(a.clone());
                    self.changed(ed);
                    self.event(json!({ "type": "imported", "asset": a.id }));
                    self.analyse(a);
                    let _ = self.lighten.send(());
                }
                Err(e) => self.event(json!({
                    "type": "import_failed", "error": e,
                    "name": std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy()),
                })),
            }
        }
    }

    /// Whom to name for a file: the app writes that beside what it downloads.
    fn credit(&self, path: &str) -> String {
        use std::io::Read;
        let dir = Path::new(path).parent();
        let Some(dir) = dir.filter(|d| d.parent() == Some(&self.data.join("media"))) else { return String::new() };
        let mut text = vec![];
        let _ = std::fs::File::open(dir.join("credit.txt")).and_then(|f| f.take(600).read_to_end(&mut text));
        String::from_utf8_lossy(&text).chars().filter(|c| !c.is_control()).take(500).collect()
    }

    /// The sound of a file that is only listened to. Nothing of it is kept.
    fn read_once(&self, path: &str) -> Result<media::Pcm, String> {
        let old = |f: &std::fs::DirEntry| f.file_name().to_string_lossy().starts_with("trial-");
        for f in std::fs::read_dir(&self.cache).into_iter().flatten().flatten().filter(old) {
            // Windows keeps one that is still in use; it goes next time.
            let _ = std::fs::remove_file(f.path());
        }
        let to = self.cache.join(format!("trial-{}.pcm", new_id()));
        let out = std::fs::File::create(&to).map_err(|e| format!("cannot write the cache: {e}"))?;
        crate::reader::sound(path, out)?;
        let pcm = media::Pcm::load(&to)?;
        if pcm.samples().is_empty() {
            return Err("nothing to play".into());
        }
        Ok(pcm)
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
        in_background(move || {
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
    fn save_cover(&self, p: &Project, to: Result<PathBuf, String>) {
        let Some(f) = self.player.shared.frame.lock().unwrap().clone() else { return };
        // While dimmed, the picture is not what the project looks like.
        if p.duration() == 0 || self.player.shared.dim.load(SeqCst) {
            return;
        }
        let k = 480.0 / f.width.max(f.height) as f32;
        let (w, h) = ((f.width as f32 * k).max(1.0) as u32, (f.height as f32 * k).max(1.0) as u32);
        let (Some(src), Some(mut out), Ok(path)) = (
            tiny_skia::PixmapRef::from_bytes(&f.data, f.width, f.height),
            tiny_skia::Pixmap::new(w, h),
            to,
        ) else { return };
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        out.draw_pixmap(0, 0, src, &paint, tiny_skia::Transform::from_scale(k, k), None);
        if let Ok(png) = out.encode_png() {
            let _one = self.covers.lock().unwrap();
            replace(&path, &png);
        }
    }
}

/// Writes a picture that may be looked at meanwhile: the old one or the new one is there, never half of it.
fn replace(to: &Path, png: &[u8]) {
    let new = to.with_extension("new");
    if std::fs::write(&new, png).and_then(|_| std::fs::rename(&new, to)).is_err() {
        let _ = std::fs::remove_file(new);
    }
}

/// Runs slow work on a thread that makes way for the interface. On Android a new thread, and
/// those it starts, would otherwise be as urgent as the interface that asked for the work.
fn in_background(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        // SAFETY: plain numbers; on Linux and Android 0 means the calling thread. Failing is harmless.
        #[cfg(any(target_os = "linux", target_os = "android"))]
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, 0, 5)
        };
        work()
    });
}

/// Bytes in a folder.
fn size(dir: &Path) -> u64 {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    files.map(|f| match f.metadata() {
        Ok(m) if m.is_dir() => size(&f.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }).sum()
}

fn write(shelves: &Shelves, events: &Events, p: &Project) {
    events.lock().unwrap().push(match shelves.projects.save(p) {
        Ok(()) => json!({ "type": "saved" }),
        Err(e) => json!({ "type": "save_failed", "error": e }),
    });
}

/// Gives memory that is no longer used back to the system. The allocator of most Linux systems
/// keeps what other threads freed, which adds up to hundreds of megabytes of old frames.
fn hand_back() {
    // SAFETY: takes no pointers and may be called from any thread.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}
