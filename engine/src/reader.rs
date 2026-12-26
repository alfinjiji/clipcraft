//! Reading media files apart from the app. FFmpeg and the drivers of graphics chips are large and
//! written in C, and a file from a stranger may be made to break them. On Linux each file is read
//! by a process of its own, which may read this one file and otherwise nothing of the user's, and
//! can neither write, reach a network, nor start programs. If it falls over, the app goes on.
//! Its answers are not trusted either. Elsewhere, or if it cannot be started, reading happens here.

use crate::hard::{self, Pass, Way};
use crate::media::{self, Decoder, Image};
use crate::model::*;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

type Res<T> = Result<T, String>;

/// Decodes one video stream, scaled to fit a bound, to the frame visible at a time.
pub struct VideoDecoder {
    pub source: (u32, u32),
    /// Keeps light brighter than white. Only for HDR exports.
    pub keep: bool,
    kind: (u8, i32),
    how: How,
    #[cfg(target_os = "linux")]
    path: String,
    #[cfg(target_os = "linux")]
    bound: (u32, u32),
    /// When the last frame of `step` began.
    #[cfg(target_os = "linux")]
    at: Option<Time>,
    /// How often another process may still take over: the system may have ended one for want of memory.
    #[cfg(target_os = "linux")]
    lives: u8,
    /// Set while the graphics chip decodes.
    pass: Option<Pass>,
}

/// More often than this, it is the file.
#[cfg(target_os = "linux")]
const LIVES: u8 = 3;

enum How {
    Here(Box<Decoder>),
    #[cfg(target_os = "linux")]
    Apart(apart::Reader),
}

/// Whether files are read by a process of its own.
pub fn is_apart() -> bool {
    #[cfg(target_os = "linux")]
    return apart::program().is_some();
    #[cfg(not(target_os = "linux"))]
    false
}

static HERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// From now on everything is read by this process: for tests that want to see it fall over.
pub fn stay_here() {
    HERE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// What is known about a file.
pub fn probe(path: &str) -> Res<Asset> {
    #[cfg(target_os = "linux")]
    if let Some(r) = apart::probe(path) {
        return r;
    }
    media::probe_here(path)
}

/// Writes the sound of a file to `out` as 48 kHz stereo.
pub fn sound(path: &str, out: File) -> Res<()> {
    #[cfg(target_os = "linux")]
    let out = match apart::sound(path, out) {
        Ok(r) => return r,
        Err(out) => out,
    };
    media::sound_here(path, out)
}

/// The process that reads one file. Never returns.
pub fn serve() -> ! {
    #[cfg(target_os = "linux")]
    apart::serve();
    #[cfg(not(target_os = "linux"))]
    std::process::exit(2)
}

impl VideoDecoder {
    pub fn open(path: &str, max_w: u32, max_h: u32) -> Res<Self> {
        let bound = (max_w, max_h);
        #[cfg(target_os = "linux")]
        if let Some(r) = apart::Reader::open(path, bound, None) {
            let (how, (source, kind)) = r?;
            return Ok(VideoDecoder { source, keep: false, kind, how: How::Apart(how), path: path.into(), bound, at: None, lives: LIVES, pass: None });
        }
        let d = Decoder::open(path, bound.0, bound.1)?;
        Ok(VideoDecoder {
            source: d.source,
            keep: false,
            kind: d.kind(),
            how: How::Here(Box::new(d)),
            #[cfg(target_os = "linux")]
            path: path.into(),
            #[cfg(target_os = "linux")]
            bound,
            #[cfg(target_os = "linux")]
            at: None,
            #[cfg(target_os = "linux")]
            lives: 0,
            pass: None,
        })
    }

    /// The kind of video as `hard` counts them, and how many bits its colours have.
    pub fn kind(&self) -> (u8, i32) {
        self.kind
    }
    /// The process that reads the file, if it is not this one.
    pub fn process(&self) -> Option<u32> {
        match &self.how {
            How::Here(_) => None,
            #[cfg(target_os = "linux")]
            How::Apart(r) => Some(r.process.child.id()),
        }
    }
    pub fn is_hard(&self) -> bool {
        self.pass.is_some()
    }
    /// The same, decoded by the graphics chip.
    pub fn harden(mut self, way: Way, pass: Pass) -> Option<Self> {
        self.how = match self.how {
            How::Here(d) => How::Here(Box::new(d.harden(way)?)),
            #[cfg(target_os = "linux")]
            How::Apart(_) => How::Apart(apart::Reader::open(&self.path, self.bound, Some(way))?.ok()?.0),
        };
        self.pass = Some(pass);
        Some(self)
    }

    /// Lets go of the hardware once it is no longer used.
    fn look(&mut self) {
        let hard = match &self.how {
            How::Here(d) => d.is_hard(),
            #[cfg(target_os = "linux")]
            How::Apart(r) => r.hard,
        };
        if !hard {
            self.pass = None;
        }
    }

    /// Asks the other process. If it fell over, another goes on, and in software.
    #[cfg(target_os = "linux")]
    fn ask(&mut self, what: apart::Ask) -> Res<apart::Told> {
        let How::Apart(r) = &mut self.how else { unreachable!() };
        let mut told = r.ask(&what);
        if r.gone && self.lives > 0 && (self.pass.is_some() || !r.stuck) {
            self.lives -= 1;
            if self.pass.take().is_some() {
                hard::distrust(self.kind, self.source);
            }
            let (mut next, _) = apart::Reader::open(&self.path, self.bound, None).ok_or("the file cannot be read any more")??;
            // Decoding in order goes on where it was.
            if let (apart::Ask::Step { keep }, Some(h)) = (&what, self.at) {
                next.ask(&apart::Ask::From { t: h })?;
                told = loop {
                    match next.ask(&apart::Ask::Step { keep: *keep }) {
                        Ok(apart::Told::Step(Some((t, _)))) if t <= h => {}
                        other => break other,
                    }
                };
            } else {
                told = next.ask(&what);
            }
            self.how = How::Apart(next);
        }
        self.look();
        told
    }

    pub(crate) fn seek(&mut self, t: Time) -> Res<()> {
        match &mut self.how {
            How::Here(d) => d.seek(t),
            #[cfg(target_os = "linux")]
            How::Apart(_) => {
                self.at = None;
                self.ask(apart::Ask::From { t }).map(|_| self.at = Some(t - 1))
            }
        }
    }

    /// The frame on screen at source time `t`; clamps to the first and last frame.
    pub fn frame_at(&mut self, t: Time) -> Res<Arc<Image>> {
        let keep = self.keep;
        match &mut self.how {
            How::Here(d) => {
                d.keep = keep;
                let r = d.frame_at(t);
                self.look();
                r
            }
            #[cfg(target_os = "linux")]
            How::Apart(_) => match self.ask(apart::Ask::Frame { t, keep })? {
                apart::Told::Frame(i) => Ok(i),
                _ => Err(apart::NONSENSE.into()),
            },
        }
    }

    /// After `frame_at(t)`: when that frame began, and the one that follows it.
    pub(crate) fn around(&mut self, t: Time) -> Option<(Time, Time, Arc<Image>)> {
        match &mut self.how {
            How::Here(d) => d.around(t),
            #[cfg(target_os = "linux")]
            How::Apart(_) => match self.ask(apart::Ask::Around { t }) {
                Ok(apart::Told::Around(r)) => r,
                _ => None,
            },
        }
    }

    /// The next frame in the file, whatever was asked for before.
    pub fn step(&mut self) -> Res<Option<(Time, Image)>> {
        let keep = self.keep;
        match &mut self.how {
            How::Here(d) => {
                d.keep = keep;
                let r = d.step();
                self.look();
                r
            }
            #[cfg(target_os = "linux")]
            How::Apart(_) => match self.ask(apart::Ask::Step { keep })? {
                apart::Told::Step(r) => {
                    self.at = r.as_ref().map(|r| r.0).or(self.at);
                    Ok(r)
                }
                _ => Err(apart::NONSENSE.into()),
            },
        }
    }
}

#[cfg(target_os = "linux")]
mod apart {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::collections::VecDeque;
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use std::time::Duration;

    pub const NONSENSE: &str = "the file cannot be read: a strange answer";
    const GONE: &str = "this file cannot be read: it made the part that reads it stop";
    /// Said first. Another number belongs to another version of the app.
    const HELLO: [u8; 4] = *b"CCr1";
    /// The largest picture, which has eight bytes for each of its points.
    const MOST: usize = (media::MAX_SIDE as usize * media::MAX_SIDE as usize) * 8;
    /// Longest message of either side.
    const LONGEST: usize = 1 << 16;
    /// Pictures that both sides remember, so that they need not be sent again.
    const HELD: usize = 4;
    /// A file that takes longer than this for one picture is taken for a trap.
    const PATIENCE: Duration = Duration::from_secs(60);

    #[derive(Serialize, Deserialize)]
    enum Job {
        Video { bound: (u32, u32), way: Option<Way> },
        Probe,
        Sound,
    }

    #[derive(Serialize, Deserialize)]
    pub enum Ask {
        From { t: Time },
        Frame { t: Time, keep: bool },
        Around { t: Time },
        Step { keep: bool },
    }

    /// A picture that lies in the shared memory, or one sent before.
    #[derive(Serialize, Deserialize)]
    struct Shown {
        id: u64,
        sent: Option<(u32, u32, u32, bool)>,
    }

    #[derive(Serialize, Deserialize)]
    enum Said {
        Done,
        Opened((u32, u32), (u8, i32)),
        Known(Box<Asset>),
        Frame(Shown),
        Around(Option<(Time, Time, Shown)>),
        Step(Option<(Time, Shown)>),
    }

    #[derive(Serialize, Deserialize)]
    struct Reply {
        hard: bool,
        said: Res<Said>,
    }

    /// The same with the pictures themselves.
    pub enum Told {
        Done,
        Frame(Arc<Image>),
        Around(Option<(Time, Time, Arc<Image>)>),
        Step(Option<(Time, Image)>),
    }

    fn send(to: &mut UnixStream, what: &impl Serialize) -> std::io::Result<()> {
        let text = serde_json::to_vec(what)?;
        let mut all = (text.len() as u32).to_le_bytes().to_vec();
        all.extend(text);
        to.write_all(&all)
    }
    fn receive<T: for<'a> Deserialize<'a>>(from: &mut UnixStream) -> std::io::Result<T> {
        let mut len = [0; 4];
        from.read_exact(&mut len)?;
        let len = u32::from_le_bytes(len) as usize;
        if len > LONGEST {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        let mut text = vec![0; len];
        from.read_exact(&mut text)?;
        Ok(serde_json::from_slice(&text)?)
    }

    // ------------------------------------------------------------ the app's side

    /// The program beside the engine, if there is one that can be started.
    pub fn program() -> Option<PathBuf> {
        if HERE.load(std::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        static FOUND: Mutex<Option<Option<PathBuf>>> = Mutex::new(None);
        FOUND.lock().unwrap().get_or_insert_with(|| {
            let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
            // Safety: asks which file this very function was loaded from.
            let ok = unsafe { libc::dladdr(program as *const () as *const _, &mut info) } != 0 && !info.dli_fname.is_null();
            let own = ok.then(|| unsafe { std::ffi::CStr::from_ptr(info.dli_fname) }).and_then(|n| n.to_str().ok()).map(PathBuf::from);
            // A program only knows the name it was called by.
            let own = own.filter(|p| p.is_absolute() && p.exists()).or_else(|| std::env::current_exe().ok())?;
            let dir = own.parent()?;
            let found = [dir, dir.parent()?].map(|d| d.join("clipcraft-reader")).into_iter().find(|p| p.is_file())?;
            // It has to work at all before anything is left to it.
            start(&found, Stdio::null()).ok().map(|_| found)
        }).clone()
    }

    pub struct Process {
        pub child: Child,
        talk: UnixStream,
    }
    impl Drop for Process {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn start(program: &Path, out: Stdio) -> std::io::Result<Process> {
        let (talk, theirs) = UnixStream::pair()?;
        let mut c = Command::new(program);
        // Of the surroundings it learns only where libraries and drivers are.
        c.env_clear().envs(std::env::vars_os().filter(|(k, _)| {
            ["LD_LIBRARY_PATH", "LIBVA_DRIVER_NAME", "LIBVA_DRIVERS_PATH"].iter().any(|n| k == n)
        }));
        let child = c.current_dir("/").stdin(OwnedFd::from(theirs)).stdout(out).stderr(Stdio::null()).spawn()?;
        drop(c); // Its end of the line must not stay open here.
        let mut p = Process { child, talk };
        p.talk.set_read_timeout(Some(PATIENCE))?;
        let mut hello = [0; 4];
        p.talk.read_exact(&mut hello)?;
        if hello != HELLO { Err(std::io::ErrorKind::InvalidData.into()) } else { Ok(p) }
    }

    /// Starts reading a file. None if that has to be done here.
    fn begin(path: &str, job: Job, out: Stdio) -> Option<Res<(Process, Res<Said>)>> {
        let mut p = start(&program()?, out).ok()?;
        if matches!(job, Job::Sound) {
            // Hours of sound take their time.
            let _ = p.talk.set_read_timeout(None);
        }
        // It starts in another folder.
        let whole = std::path::absolute(path).ok().and_then(|p| p.into_os_string().into_string().ok());
        let r = send(&mut p.talk, &(whole.as_deref().unwrap_or(path), &job)).and_then(|_| receive::<Reply>(&mut p.talk));
        Some(r.map(|r| (p, r.said)).map_err(|_| GONE.into()))
    }

    pub fn probe(path: &str) -> Option<Res<Asset>> {
        let r = begin(path, Job::Probe, Stdio::null())?.and_then(|(_, said)| match said? {
            Said::Known(a) => {
                let side = |v: u32| v <= media::MAX_SIDE;
                if !side(a.width) || !side(a.height) || !(0..=MAX_TIME).contains(&a.duration) {
                    return Err(NONSENSE.into());
                }
                // Whatever it says, this is the file that was meant.
                Ok(Asset { id: new_id(), path: path.into(), name: media::name_of(path), ..*a })
            }
            _ => Err(NONSENSE.into()),
        });
        Some(r)
    }

    /// Gives the file back if this has to be done here.
    pub fn sound(path: &str, out: File) -> Result<Res<()>, File> {
        let Ok(theirs) = out.try_clone() else { return Err(out) };
        match begin(path, Job::Sound, theirs.into()) {
            Some(r) => Ok(r.and_then(|(_, said)| match said? {
                Said::Done => Ok(()),
                _ => Err(NONSENSE.into()),
            })),
            None => Err(out),
        }
    }

    pub struct Reader {
        pub process: Process,
        memory: memmap2::MmapRaw,
        held: VecDeque<(u64, Arc<Image>)>,
        pub hard: bool,
        /// It stopped, by itself or because it made no sense.
        pub gone: bool,
        /// It took far too long, as it would again.
        pub stuck: bool,
    }

    type Size = ((u32, u32), (u8, i32));

    /// Memory that both processes see. The other one cannot make it smaller under our feet.
    fn shared() -> std::io::Result<File> {
        // Safety: a new file without a name; the result is checked.
        let f = unsafe { libc::memfd_create(c"clipcraft".as_ptr(), libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING) };
        if f < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let f = unsafe { File::from_raw_fd(f) };
        f.set_len(MOST as u64)?;
        let seals = libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_SEAL;
        if unsafe { libc::fcntl(f.as_raw_fd(), libc::F_ADD_SEALS, seals) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(f)
    }

    impl Reader {
        /// None if files have to be read here.
        pub fn open(path: &str, bound: (u32, u32), way: Option<Way>) -> Option<Res<(Reader, Size)>> {
            program()?;
            let f = shared().ok()?;
            let memory = memmap2::MmapRaw::map_raw(&f).ok()?;
            let hard = way.is_some();
            Some(begin(path, Job::Video { bound, way }, f.into())?.and_then(|(process, said)| match said? {
                Said::Opened(s, kind) if s.0 > 0 && s.1 > 0 && s.0 <= media::MAX_SIDE && s.1 <= media::MAX_SIDE => {
                    Ok((Reader { process, memory, held: VecDeque::new(), hard, gone: false, stuck: false }, (s, kind)))
                }
                _ => Err(NONSENSE.into()),
            }))
        }

        fn copy(&self, sent: (u32, u32, u32, bool)) -> Res<Image> {
            let (width, height, quarter_turns, deep) = sent;
            if width == 0 || height == 0 || width > media::MAX_SIDE || height > media::MAX_SIDE || quarter_turns > 3 {
                return Err(NONSENSE.into());
            }
            let len = width as usize * height as usize * if deep { 8 } else { 4 };
            let mut data: Vec<u8> = Vec::with_capacity(len);
            // Safety: `len` is at most `MOST`, the size of the memory, which cannot shrink. Any bytes are fine.
            unsafe {
                std::ptr::copy_nonoverlapping(self.memory.as_ptr(), data.as_mut_ptr(), len);
                data.set_len(len);
            }
            Ok(Image::made(width, height, quarter_turns, deep, data))
        }

        fn picture(&mut self, s: Shown) -> Res<Arc<Image>> {
            let Some(sent) = s.sent else {
                return self.held.iter().find(|h| h.0 == s.id).map(|h| h.1.clone()).ok_or(NONSENSE.into());
            };
            let img = Arc::new(self.copy(sent)?);
            self.held.push_back((s.id, img.clone()));
            if self.held.len() > HELD {
                self.held.pop_front();
            }
            Ok(img)
        }

        pub fn ask(&mut self, what: &Ask) -> Res<Told> {
            if self.gone {
                return Err(GONE.into());
            }
            let talk = &mut self.process.talk;
            let r = match send(talk, what).and_then(|_| receive::<Reply>(talk)) {
                Ok(r) => r,
                Err(e) => {
                    self.gone = true;
                    self.stuck = matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut);
                    let _ = self.process.child.kill();
                    return Err(GONE.into());
                }
            };
            self.hard &= r.hard;
            Ok(match r.said? {
                Said::Done => Told::Done,
                Said::Frame(s) => Told::Frame(self.picture(s)?),
                Said::Around(None) => Told::Around(None),
                Said::Around(Some((from, to, s))) => Told::Around(Some((from, to, self.picture(s)?))),
                Said::Step(None) => Told::Step(None),
                Said::Step(Some((t, s))) => Told::Step(Some((t, self.copy(s.sent.ok_or(NONSENSE)?)?))),
                _ => return Err(NONSENSE.into()),
            })
        }
    }

    // ------------------------------------------------------------ the other side

    struct Shower {
        memory: memmap2::MmapRaw,
        held: VecDeque<u64>,
    }
    impl Shower {
        fn put(&mut self, i: &Image) -> Shown {
            let len = i.data.len().min(MOST);
            // Safety: the memory is `MOST` long, and the app reads it only after the answer.
            unsafe { std::ptr::copy_nonoverlapping(i.data.as_ptr(), self.memory.as_mut_ptr(), len) };
            Shown { id: i.id, sent: Some((i.width, i.height, i.quarter_turns, i.deep)) }
        }
        fn show(&mut self, i: &Image) -> Shown {
            if self.held.contains(&i.id) {
                return Shown { id: i.id, sent: None };
            }
            self.held.push_back(i.id);
            if self.held.len() > HELD {
                self.held.pop_front();
            }
            self.put(i)
        }
    }

    pub fn serve() -> ! {
        ffmpeg_next::log::set_level(ffmpeg_next::log::Level::Quiet);
        // Safety: the app gives its end of the line as the input and what to fill as the output.
        let (mut talk, out) = unsafe { (UnixStream::from_raw_fd(0), File::from_raw_fd(1)) };
        let run = || -> std::io::Result<()> {
            // Nothing else the app had open is any business of this process.
            unsafe { libc::syscall(libc::SYS_close_range, 3, u32::MAX, 0) };
            talk.write_all(&HELLO)?;
            let (path, job): (String, Job) = receive(&mut talk)?;
            super::cage::enter(&path, matches!(job, Job::Video { way: Some(_), .. }));
            match job {
                Job::Probe => send(&mut talk, &Reply { hard: false, said: media::probe_here(&path).map(|a| Said::Known(Box::new(a))) }),
                Job::Sound => send(&mut talk, &Reply { hard: false, said: media::sound_here(&path, out).map(|_| Said::Done) }),
                Job::Video { bound, way } => {
                    let opened = Decoder::open(&path, bound.0, bound.1).and_then(|d| match way {
                        Some(w) => d.harden(w).ok_or("the graphics chip cannot decode this".into()),
                        None => Ok(d),
                    });
                    let mut d = match opened {
                        Ok(d) => d,
                        Err(e) => return send(&mut talk, &Reply { hard: false, said: Err(e) }),
                    };
                    let mut shower = Shower { memory: memmap2::MmapRaw::map_raw(&out)?, held: VecDeque::new() };
                    send(&mut talk, &Reply { hard: d.is_hard(), said: Ok(Said::Opened(d.source, d.kind())) })?;
                    loop {
                        let said = match receive(&mut talk)? {
                            Ask::From { t } => d.seek(t).map(|_| Said::Done),
                            Ask::Frame { t, keep } => {
                                d.keep = keep;
                                d.frame_at(t).map(|i| Said::Frame(shower.show(&i)))
                            }
                            Ask::Around { t } => Ok(Said::Around(d.around(t).map(|(a, b, i)| (a, b, shower.show(&i))))),
                            Ask::Step { keep } => {
                                d.keep = keep;
                                d.step().map(|s| Said::Step(s.map(|(t, i)| (t, shower.put(&i)))))
                            }
                        };
                        send(&mut talk, &Reply { hard: d.is_hard(), said })?;
                    }
                }
            }
        };
        let _ = run();
        // Without the last wishes of libraries, which may not work in here.
        unsafe { libc::_exit(0) }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn long_or_senseless_messages_are_refused() {
            let (mut a, mut b) = UnixStream::pair().unwrap();
            a.write_all(&u32::MAX.to_le_bytes()).unwrap();
            assert!(receive::<Reply>(&mut b).is_err());
            let (mut a, mut b) = UnixStream::pair().unwrap();
            a.write_all(&[3, 0, 0, 0, b'{', b'}', b'x']).unwrap();
            assert!(receive::<Reply>(&mut b).is_err());
            let (mut a, mut b) = UnixStream::pair().unwrap();
            send(&mut a, &Reply { hard: true, said: Err("no".into()) }).unwrap();
            let r: Reply = receive(&mut b).unwrap();
            assert!(r.hard && r.said.is_err_and(|e| e == "no"));
        }
    }
}

/// What the reading process may still do. Everything here is taken away for good.
#[cfg(target_os = "linux")]
pub mod cage {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    /// From `linux/landlock.h`.
    mod landlock {
        pub const READ: u64 = 1 << 2 | 1 << 3;
        pub const WRITE: u64 = 1 << 1;
        /// Everything the first version knows: running, writing, reading, making and removing.
        pub const ALL: u64 = (1 << 13) - 1;
        #[repr(C)]
        pub struct Ruleset {
            pub fs: u64,
        }
        #[repr(C, packed)]
        pub struct Beneath {
            pub allowed: u64,
            pub parent: i32,
        }
    }

    /// Keeps only what reading `path` needs, and what the graphics chip needs if it is used.
    pub fn enter(path: &str, chip: bool) {
        // Safety: these calls only take rights away from this process, with valid arguments.
        unsafe {
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
            let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
            libc::setrlimit(libc::RLIMIT_CORE, &none);
        }
        files(path, chip);
        calls(chip);
    }

    /// Older systems do not know these rules; there the second fence has to do.
    fn files(path: &str, chip: bool) {
        use landlock::*;
        unsafe {
            let set = libc::syscall(libc::SYS_landlock_create_ruleset, &Ruleset { fs: ALL }, size_of::<Ruleset>(), 0) as i32;
            if set < 0 {
                return;
            }
            let allow = |p: &Path, rights: u64| {
                let Ok(name) = CString::new(p.as_os_str().as_bytes()) else { return };
                let f = libc::open(name.as_ptr(), libc::O_PATH | libc::O_CLOEXEC);
                if f < 0 {
                    return;
                }
                // Listing means nothing for a file, and is refused.
                let rights = if p.is_dir() { rights } else { rights & !(1 << 3) };
                libc::syscall(libc::SYS_landlock_add_rule, set, 1, &Beneath { allowed: rights, parent: f }, 0);
                libc::close(f);
            };
            allow(Path::new(path), READ);
            for p in ["/usr/lib", "/usr/lib64", "/lib", "/lib64", "/usr/share", "/etc/ld.so.cache", "/proc/meminfo", "/proc/cpuinfo"] {
                allow(Path::new(p), READ);
            }
            if chip {
                for p in ["/sys/dev", "/sys/devices", "/sys/bus/pci", "/sys/class/drm", "/proc/driver", "/proc/devices", "/proc/modules", "/etc/libva.conf", "/etc/drirc"] {
                    allow(Path::new(p), READ);
                }
                allow(Path::new("/dev/dri"), READ | WRITE);
                for f in std::fs::read_dir("/dev").into_iter().flatten().flatten() {
                    if f.file_name().as_bytes().starts_with(b"nvidia") {
                        allow(&f.path(), READ | WRITE);
                    }
                }
            }
            libc::syscall(libc::SYS_landlock_restrict_self, set, 0);
            libc::close(set);
        }
    }

    /// Forbids system calls that reading a file never needs.
    #[cfg(target_arch = "x86_64")]
    fn calls(chip: bool) {
        use libc::*;
        const LOAD: u16 = (BPF_LD | BPF_W | BPF_ABS) as u16;
        const SAME: u16 = (BPF_JMP | BPF_JEQ | BPF_K) as u16;
        const ANY: u16 = (BPF_JMP | BPF_JSET | BPF_K) as u16;
        const END: u16 = (BPF_RET | BPF_K) as u16;
        let op = |code: u16, k: u32, jt: u8, jf: u8| sock_filter { code, jt, jf, k };
        let no = |e: i32| op(END, SECCOMP_RET_ERRNO | e as u32, 0, 0);
        let yes = op(END, SECCOMP_RET_ALLOW, 0, 0);
        let argument = |n: u32| op(LOAD, 16 + n * 8, 0, 0);
        let never = [
            SYS_socket, SYS_connect, SYS_bind, SYS_listen, SYS_accept, SYS_accept4,
            SYS_execve, SYS_execveat, SYS_fork, SYS_vfork, SYS_ptrace, SYS_process_vm_readv, SYS_process_vm_writev,
            SYS_kill, SYS_tkill, SYS_rt_sigqueueinfo, SYS_rt_tgsigqueueinfo, SYS_pidfd_open, SYS_pidfd_send_signal, SYS_pidfd_getfd,
            SYS_mount, SYS_umount2, SYS_move_mount, SYS_open_tree, SYS_fsopen, SYS_mount_setattr, SYS_pivot_root, SYS_chroot,
            SYS_unshare, SYS_setns, SYS_bpf, SYS_perf_event_open, SYS_userfaultfd, SYS_io_uring_setup, SYS_keyctl, SYS_add_key, SYS_request_key,
            SYS_open_by_handle_at, SYS_name_to_handle_at, SYS_init_module, SYS_finit_module, SYS_delete_module, SYS_kexec_load, SYS_reboot,
            SYS_unlink, SYS_unlinkat, SYS_rename, SYS_renameat, SYS_renameat2, SYS_mkdir, SYS_mkdirat, SYS_rmdir, SYS_link, SYS_linkat,
            SYS_symlink, SYS_symlinkat, SYS_truncate, SYS_creat, SYS_chmod, SYS_fchmodat, SYS_chown, SYS_lchown, SYS_fchownat,
            SYS_setxattr, SYS_lsetxattr, SYS_removexattr, SYS_utimensat, SYS_mknod, SYS_mknodat,
        ];
        let mut f = vec![
            // Only calls of this kind of processor, and not its odd 32-bit ones.
            op(LOAD, 4, 0, 0),
            op(SAME, 0xc000_003e, 1, 0),
            op(END, SECCOMP_RET_KILL_PROCESS, 0, 0),
            op(LOAD, 0, 0, 0),
            op((BPF_JMP | BPF_JGE | BPF_K) as u16, 0x4000_0000, 0, 1),
            no(EPERM),
        ];
        for n in never {
            f.extend([op(SAME, n as u32, 0, 1), no(EPERM)]);
        }
        // Threads yes, processes no. The newer call hides what it is asked for; without it the older is used.
        f.extend([op(SAME, SYS_clone3 as u32, 0, 1), no(ENOSYS)]);
        f.extend([op(SAME, SYS_clone as u32, 0, 4), argument(0), op(ANY, CLONE_THREAD as u32, 0, 1), yes, no(EPERM)]);
        // Signals only to itself, as when it gives up.
        let own = unsafe { getpid() } as u32;
        f.extend([op(SAME, SYS_tgkill as u32, 0, 4), argument(0), op(SAME, own, 0, 1), yes, no(EPERM)]);
        if !chip {
            // Files only to be read, also where the first fence is not known.
            let writes = (O_WRONLY | O_RDWR | O_CREAT | O_TRUNC | O_APPEND) as u32;
            for (n, a) in [(SYS_open, 1), (SYS_openat, 2)] {
                f.extend([op(SAME, n as u32, 0, 4), argument(a), op(ANY, writes, 0, 1), no(EACCES), yes]);
            }
            f.extend([op(SAME, SYS_openat2 as u32, 0, 1), no(ENOSYS)]);
        }
        f.push(yes);
        let program = sock_fprog { len: f.len() as u16, filter: f.as_mut_ptr() };
        // Safety: the program outlives the call, which copies it.
        unsafe { prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program as *const sock_fprog) };
    }
    #[cfg(not(target_arch = "x86_64"))]
    fn calls(_: bool) {}

    #[cfg(test)]
    mod tests {
        use std::fs;
        use std::io::ErrorKind::PermissionDenied;

        /// Both fences hold for the thread that puts them up, so a thread can stand in for a process.
        #[test]
        fn nothing_but_the_file_can_be_reached() {
            let dir = std::env::temp_dir().join(format!("clipcraft-cage-{}", crate::model::new_id()));
            fs::create_dir(&dir).unwrap();
            let (film, diary) = (dir.join("film"), dir.join("diary"));
            fs::write(&film, "film").unwrap();
            fs::write(&diary, "secret").unwrap();
            for chip in [false, true] {
                for fences in ["both", "files", "calls"] {
                    let (dir, film, diary) = (dir.clone(), film.clone(), diary.clone());
                    std::thread::spawn(move || {
                        let refused = |r: std::io::Result<()>| assert!(r.as_ref().is_err_and(|e| e.kind() == PermissionDenied), "{chip} {fences} {r:?}");
                        let path = film.to_str().unwrap();
                        match fences {
                            "both" => super::enter(path, chip),
                            "files" => {
                                unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) };
                                super::files(path, chip);
                            }
                            _ => {
                                unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) };
                                super::calls(chip);
                            }
                        }
                        assert_eq!(fs::read(&film).unwrap(), b"film");
                        if fences != "calls" {
                            refused(fs::read(&diary).map(|_| ()));
                            refused(fs::read_dir(&dir).map(|_| ()));
                            refused(fs::read("/etc/passwd").map(|_| ()));
                            refused(fs::read("/proc/self/environ").map(|_| ()));
                        }
                        if fences != "calls" || !chip {
                            refused(fs::write(dir.join("new"), "x"));
                            refused(fs::write(&film, "x"));
                        }
                        refused(fs::remove_file(&film));
                        refused(fs::rename(&film, dir.join("other")));
                        refused(std::process::Command::new("/bin/true").status().map(|_| ()));
                        if fences != "files" {
                            refused(std::net::TcpStream::connect("127.0.0.1:9").map(|_| ()));
                            refused(std::net::UdpSocket::bind("127.0.0.1:0").map(|_| ()));
                            refused(std::os::unix::net::UnixStream::connect("/run/x").map(|_| ()));
                            let r = unsafe { libc::kill(libc::getppid(), 0) };
                            refused(if r < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
                            // It may still work with several threads.
                            assert_eq!(std::thread::spawn(|| 7).join().unwrap(), 7);
                        }
                    }).join().unwrap();
                }
            }
            assert_eq!(fs::read(&film).unwrap(), b"film");
            fs::remove_dir_all(dir).unwrap();
        }
    }
}
