//! Real-time preview: an audio-driven clock and one render thread that always draws the
//! newest requested moment, so slow frames are dropped instead of queued.

use crate::audio;
use crate::media::{FramePool, Pcm, RATE, SAMPLE, Sounds};
use crate::sound::Bank;
use crate::model::*;
use crate::strain;
use crate::study::Studies;
use crate::render::{Bounds, Frame, Renderer, Screen, fit_size};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

type Session = (Arc<Project>, Bank);

/// Shared with the audio callback, which never waits: it only uses `try_lock`.
struct Clock {
    playing: AtomicBool,
    /// Next sample the device will ask for, and the first one since playback started.
    sample: AtomicI64,
    first: AtomicI64,
    session: Mutex<Option<Session>>,
    /// Device latency-corrected position, for interpolating between callbacks.
    anchor: Mutex<(i64, Instant)>,
    device: AtomicBool,
    /// Silent playback, so a microphone does not record the film.
    hush: AtomicBool,
    /// A sound being tried out on its own, and how much of it has played.
    trial: Mutex<Option<(Arc<Pcm>, usize)>>,
    trying: AtomicBool,
}

impl Clock {
    fn now(&self) -> Time {
        let (s, at) = *self.anchor.lock().unwrap();
        if !self.playing.load(SeqCst) {
            return s * SAMPLE;
        }
        let run = (at.elapsed().as_secs_f64() * RATE as f64) as i64;
        // Without fresh callbacks (device stalled) hold rather than run away.
        let run = if self.device.load(SeqCst) { run.min(RATE as i64 / 4) } else { run };
        (s + run) * SAMPLE
    }
    fn set(&self, t: Time) {
        let s = t / SAMPLE;
        self.sample.store(s, SeqCst);
        *self.anchor.lock().unwrap() = (s, Instant::now());
    }
}

#[derive(Default)]
struct Wanted {
    project: Option<Arc<Project>>,
    dirty: bool,
    quit: bool,
}

pub struct Shared {
    clock: Clock,
    wanted: Mutex<Wanted>,
    wake: Condvar,
    /// The newest picture; while playing straight into `screen`, an older one.
    pub frame: Mutex<Option<Arc<Frame>>>,
    /// The window that pictures go to directly, on phones.
    pub screen: Mutex<Option<Screen>>,
    /// Until when somebody measures the pictures in `frame`.
    pub watched: Mutex<Option<Instant>>,
    pub on_frame: Mutex<Option<Box<dyn Fn() + Send>>>,
    pub bounds: Mutex<Vec<Bounds>>,
    /// How loud the left and right got since somebody last asked, as bits of numbers.
    pub loud: [AtomicU32; 2],
    pub errors: Mutex<Vec<String>>,
    pub info: Mutex<String>,
    /// Requested preview short edge; 0 adapts to the machine.
    pub quality: AtomicU32,
    /// Show light brighter than white, with everything darker.
    pub dim: AtomicBool,
    pub short: AtomicU32,
    pub shown: AtomicU64,
    pub dropped: AtomicU64,
    pub render_us: AtomicU64,
    /// Where light copies of heavy files are, if they may be used.
    pub proxies: Mutex<Option<PathBuf>>,
}

impl Shared {
    /// What is being heard now. With `moving`, None until playback has really begun.
    pub fn heard(&self, moving: bool) -> Option<Time> {
        let c = &self.clock;
        let started = c.playing.load(SeqCst) && (!c.device.load(SeqCst) || c.sample.load(SeqCst) > c.first.load(SeqCst));
        (!moving || started).then(|| c.now())
    }
}

pub struct Player {
    pub shared: Arc<Shared>,
    sounds: Sounds,
    /// Runs only while playing, so an idle app does not keep the sound hardware awake.
    stream: Mutex<Option<cpal::Stream>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn output(shared: Arc<Shared>) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let config = cpal::StreamConfig { channels: 2, sample_rate: RATE, buffer_size: cpal::BufferSize::Default };
    let mut gain = 0f32;
    let bad = shared.clone();
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let c = &shared.clock;
                let playing = c.playing.load(SeqCst);
                if !playing {
                    out.fill(0.0);
                    gain = 0.0;
                    if c.trying.load(SeqCst)
                        && let Ok(mut trial) = c.trial.try_lock()
                        && let Some((pcm, at)) = trial.as_mut()
                    {
                        let rest = pcm.samples().get(*at..).unwrap_or(&[]);
                        for (o, s) in out.chunks_exact_mut(2).zip(rest) {
                            (o[0], o[1]) = (s[0] as f32 / 32768.0, s[1] as f32 / 32768.0);
                        }
                        *at += out.len() / 2;
                        if *at >= pcm.samples().len() {
                            c.trying.store(false, SeqCst);
                        }
                    }
                    return;
                }
                let first = c.sample.fetch_add(out.len() as i64 / 2, SeqCst);
                let ts = info.timestamp();
                let latency = ts.playback.duration_since(ts.callback).min(Duration::from_millis(250));
                if let Ok(mut a) = c.anchor.try_lock() {
                    *a = ((first - (latency.as_secs_f64() * RATE as f64) as i64).max(0), Instant::now());
                }
                match c.session.try_lock().as_deref() {
                    Ok(Some((p, s))) if !c.hush.load(SeqCst) => {
                        for (v, to) in audio::mix(p, s, first, out).into_iter().zip(&shared.loud) {
                            // Bits of numbers from 0 up are in the order of the numbers.
                            to.fetch_max(v.to_bits(), SeqCst);
                        }
                    }
                    _ => out.fill(0.0),
                }
                // Short ramp avoids a click when starting mid-wave.
                for f in out.chunks_mut(2) {
                    gain = (gain + 1.0 / 240.0).min(1.0);
                    f.iter_mut().for_each(|s| *s *= gain);
                }
            },
            move |_| bad.clock.device.store(false, SeqCst),
            None,
        )
        .ok()?;
    Some(stream)
}

impl Player {
    pub fn new(sounds: Sounds, studies: Studies) -> Self {
        let shared = Arc::new(Shared {
            clock: Clock {
                playing: AtomicBool::new(false),
                sample: AtomicI64::new(0),
                first: AtomicI64::new(0),
                session: Mutex::new(None),
                anchor: Mutex::new((0, Instant::now())),
                device: AtomicBool::new(false),
                hush: AtomicBool::new(false),
                trial: Mutex::new(None),
                trying: AtomicBool::new(false),
            },
            wanted: Default::default(),
            wake: Condvar::new(),
            frame: Default::default(),
            screen: Default::default(),
            watched: Default::default(),
            on_frame: Default::default(),
            bounds: Default::default(),
            loud: Default::default(),
            errors: Default::default(),
            info: Default::default(),
            quality: AtomicU32::new(0),
            dim: AtomicBool::new(false),
            short: AtomicU32::new(720),
            shown: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            render_us: AtomicU64::new(0),
            proxies: Default::default(),
        });
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("preview".into()).spawn(move || {
            let (s2, r) = (s.clone(), std::panic::AssertUnwindSafe(|| run(s, studies)));
            if std::panic::catch_unwind(r).is_err() {
                s2.errors.lock().unwrap().push("The preview stopped. Save and restart ClipCraft".into());
            }
        }).ok();
        Player { shared, sounds, stream: Default::default(), thread }
    }

    pub fn set_project(&self, p: Option<Arc<Project>>) {
        *self.shared.clock.session.lock().unwrap() = p.clone().map(|p| (p, self.sounds.snapshot()));
        let mut w = self.shared.wanted.lock().unwrap();
        w.project = p;
        w.dirty = true;
        self.shared.wake.notify_one();
    }
    pub fn has_audio_device(&self) -> bool {
        self.shared.clock.device.load(SeqCst)
    }
    pub fn playing(&self) -> bool {
        self.shared.clock.playing.load(SeqCst)
    }
    pub fn position(&self) -> Time {
        self.shared.clock.now()
    }
    pub fn play(&self) {
        let end = self.shared.wanted.lock().unwrap().project.as_ref().map_or(0, |p| p.duration());
        if end == 0 {
            return;
        }
        self.shared.clock.trying.store(false, SeqCst);
        let at = self.position();
        self.shared.clock.set(if at >= end - FLICKS / 60 { 0 } else { at });
        self.shared.dropped.store(0, SeqCst);
        self.shared.shown.store(0, SeqCst);
        self.start_sound();
        self.shared.clock.first.store(self.shared.clock.sample.load(SeqCst), SeqCst);
        self.shared.clock.playing.store(true, SeqCst);
        self.refresh();
    }
    pub fn pause(&self) {
        let at = self.position();
        self.shared.clock.playing.store(false, SeqCst);
        self.shared.clock.set(at);
        if let Some(s) = &*self.stream.lock().unwrap() {
            let _ = s.pause(); // Some devices cannot; they go on playing silence.
        }
        self.refresh();
    }
    /// Reopens the output if it was lost, for example when headphones were unplugged.
    fn start_sound(&self) {
        let device = &self.shared.clock.device;
        let mut stream = self.stream.lock().unwrap();
        if !device.load(SeqCst) {
            *stream = None;
            *stream = output(self.shared.clone());
        }
        device.store(stream.as_ref().is_some_and(|s| s.play().is_ok()), SeqCst);
        // Started late: count from now, not from when play was pressed.
        self.shared.clock.set(self.shared.clock.sample.load(SeqCst) * SAMPLE);
    }
    /// Plays a sound by itself, from its beginning.
    pub fn try_out(&self, pcm: Arc<Pcm>) -> Result<(), String> {
        self.pause();
        *self.shared.clock.trial.lock().unwrap() = Some((pcm, 0));
        self.shared.clock.trying.store(true, SeqCst);
        self.start_sound();
        if self.has_audio_device() { Ok(()) } else { self.stop_trial(); Err("no speaker was found".into()) }
    }
    pub fn stop_trial(&self) {
        self.shared.clock.trying.store(false, SeqCst);
        self.trying();
    }
    /// Whether a sound is being tried out. Lets the sound hardware rest once it ended.
    pub fn trying(&self) -> bool {
        let c = &self.shared.clock;
        let on = c.trying.load(SeqCst);
        if !on && !self.playing() && c.trial.lock().unwrap().take().is_some()
            && let Some(s) = &*self.stream.lock().unwrap()
        {
            let _ = s.pause();
        }
        on
    }
    pub fn hush(&self, on: bool) {
        self.shared.clock.hush.store(on, SeqCst);
    }
    pub fn seek(&self, t: Time) {
        self.shared.clock.set(t.clamp(0, MAX_TIME));
        self.refresh();
    }
    pub fn refresh(&self) {
        self.shared.wanted.lock().unwrap().dirty = true;
        self.shared.wake.notify_one();
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        *self.stream.lock().unwrap() = None;
        self.shared.wanted.lock().unwrap().quit = true;
        self.shared.wake.notify_one();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Sizes of the preview. Under strain the first ones are left out.
const TIERS: [u32; 4] = [720, 540, 360, 240];

/// Whether the next larger size would do, too, if every point of it took as long as now. `load` is
/// the part of a frame's time that one takes.
fn roomy(tier: usize, load: f64) -> bool {
    tier > 0 && load * (TIERS[tier - 1] as f64 / TIERS[tier] as f64).powi(2) < 0.7
}

/// Puts the painted picture into the window, if there is one of this size that works.
fn straight(s: &Shared, renderer: &mut Renderer, size: (u32, u32)) -> bool {
    let mut screen = s.screen.lock().unwrap();
    let Some(to) = screen.as_mut().filter(|w| w.size == size && !w.failed) else { return false };
    if !crate::hard::on() {
        to.rest();
        return false;
    }
    let r = crate::hard::trying(|| renderer.show(to));
    if let Err(e) = r {
        #[cfg(target_os = "android")]
        crate::android::log(&e);
        #[cfg(not(target_os = "android"))]
        eprintln!("{e}");
        to.give_up();
    }
    !to.failed
}

fn run(s: Arc<Shared>, studies: Studies) {
    let mut renderer = match Renderer::new() {
        Ok(r) => r,
        Err(e) => {
            s.errors.lock().unwrap().push(e);
            return;
        }
    };
    *s.info.lock().unwrap() = renderer.adapter.clone();
    #[cfg(target_os = "android")]
    crate::android::log(&renderer.adapter);
    let mut pool = FramePool::new((1280, 720));
    pool.studies = studies;
    let mut tier = if renderer.software { 2 } else { 0 };
    let mut dim = false;
    let mut slow = 0i32;
    let mut tight = false;
    let mut last: Option<i64> = None;
    loop {
        let (p, forced) = {
            let mut w = s.wanted.lock().unwrap();
            while !w.quit && !w.dirty && !s.clock.playing.load(SeqCst) {
                w = s.wake.wait(w).unwrap();
            }
            if w.quit {
                return;
            }
            (w.project.clone(), std::mem::take(&mut w.dirty))
        };
        let Some(p) = p else {
            last = None;
            continue;
        };
        let frame = p.frame();
        let end = p.duration();
        let mut playing = s.clock.playing.load(SeqCst);
        let mut t = s.clock.now();
        if playing && t >= end {
            s.clock.playing.store(false, SeqCst);
            s.clock.set(end);
            playing = false;
        }
        if !playing {
            t = t.min((end - frame).max(0));
        }
        let index = t.div_euclid(frame);
        if playing && !forced && last.is_some_and(|l| l == index) {
            let wait = seconds((index + 1) * frame - t).clamp(0.0005, 0.05);
            let w = s.wanted.lock().unwrap();
            if !w.dirty && !w.quit {
                drop(s.wake.wait_timeout(w, Duration::from_secs_f64(wait)));
            }
            continue;
        }
        if playing && let Some(l) = last.filter(|l| index > l + 1 && index < l + 60) {
            s.dropped.fetch_add((index - l - 1) as u64, SeqCst);
        }
        last = Some(index);

        if s.dim.load(SeqCst) != dim {
            dim = !dim;
            match if dim { Renderer::dim() } else { Renderer::new() } {
                Ok(r) => renderer = r,
                Err(e) => {
                    s.errors.lock().unwrap().push(e);
                    dim = !dim;
                    s.dim.store(dim, SeqCst);
                }
            }
            // Frames that were read before had this light taken away.
            let studies = pool.studies.clone();
            pool = FramePool::new((1280, 720));
            (pool.studies, pool.keep) = (studies, dim);
        }

        let quality = s.quality.load(SeqCst);
        let strain = strain::level();
        if strain::memory() > 1 && !std::mem::replace(&mut tight, true) {
            pool.forget();
            renderer.forget();
        }
        tight &= strain::memory() > 0;
        let short = if quality == 0 { TIERS[tier.max(strain as usize)] } else { quality };
        let size = fit_size(&p, short.min(p.width.min(p.height)));
        s.short.store(short, SeqCst);
        pool.set_bound(size);
        // Light copies know no bright light either.
        pool.proxies = s.proxies.lock().unwrap().clone().filter(|_| !dim);
        let began = Instant::now();
        let mut direct = false;
        match renderer.paint(&p, index * frame, size, &mut pool, if playing { frame } else { 0 }).and_then(|errors| {
            let direct = straight(&s, &mut renderer, size);
            let watched = s.watched.lock().unwrap().is_some_and(|w| w > Instant::now());
            // A copy is only made when somebody needs one: covers, charts and other systems.
            let f = if direct && playing && !watched { None } else { Some(renderer.read()?) };
            Ok((f, direct, errors))
        }) {
            Ok((f, straight, errors)) => {
                if let Some(f) = f {
                    *s.frame.lock().unwrap() = Some(Arc::new(f));
                }
                direct = straight;
                *s.bounds.lock().unwrap() = renderer.bounds.clone();
                *s.errors.lock().unwrap() = errors;
            }
            Err(e) => *s.errors.lock().unwrap() = vec![e],
        }
        let took = began.elapsed();
        s.render_us.store(took.as_micros() as u64, SeqCst);
        s.shown.fetch_add(1, SeqCst);
        if !direct && let Some(f) = s.on_frame.lock().unwrap().as_ref() {
            f();
        }
        // Step quality down after sustained overload; only ever upwards when clearly idle.
        if playing && quality == 0 {
            let load = took.as_secs_f64() / seconds(frame);
            slow = if load > 0.9 { slow.max(0) + 1 } else if roomy(tier, load) { slow.min(0) - 1 } else { 0 };
            if slow > 8 && tier + 1 < TIERS.len() {
                tier += 1;
                slow = 0;
            } else if slow < -150 {
                tier -= 1;
                slow = 0;
            }
        }
    }
}
