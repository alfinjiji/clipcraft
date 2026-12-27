//! Projects on disk. Every write goes to a temporary file, is synced, then renamed; the
//! previous version is kept as a backup and used if the main file is damaged.

use crate::model::{Asset, Project, new_id, valid_id};
use serde::Serialize;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 64 << 20;

/// One folder of projects.
pub struct Store {
    dir: PathBuf,
}

#[derive(Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub duration: i64,
    pub width: u32,
    pub height: u32,
    /// Seconds since the epoch.
    pub modified: u64,
    pub cover: Option<String>,
}

fn e(x: std::io::Error) -> String {
    format!("cannot access the project folder: {x}")
}

fn read(path: &Path) -> Result<Project, String> {
    let f = fs::File::open(path).map_err(e)?;
    let mut s = String::new();
    f.take(MAX_BYTES + 1).read_to_string(&mut s).map_err(e)?;
    if s.len() as u64 > MAX_BYTES {
        return Err("the project file is too large".into());
    }
    let p: Project = serde_json::from_str(&s).map_err(|x| format!("the project file is damaged: {x}"))?;
    p.validate()?;
    Ok(p)
}

/// Deleted projects are kept this long.
const KEEP: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);

/// The app's folders: projects, deleted projects, and templates the user saved.
pub struct Shelves {
    pub projects: Store,
    pub deleted: Store,
    pub templates: Store,
}

impl Shelves {
    pub fn new(root: &Path) -> Result<Self, String> {
        let s = Shelves {
            projects: Store::new(root, "projects")?,
            deleted: Store::new(root, "deleted")?,
            templates: Store::new(root, "templates")?,
        };
        for (id, since) in s.deleted.ages() {
            if since > KEEP {
                let _ = s.deleted.delete(&id);
            }
        }
        s.tidy(&root.join("media"));
        Ok(s)
    }
    /// On phones, chosen media is copied to `media/<id>/`. Removes copies nothing uses.
    fn tidy(&self, media: &Path) {
        let Ok(copies) = fs::read_dir(media) else { return };
        let mut text = String::new();
        for dir in [&self.projects.dir, &self.deleted.dir, &self.templates.dir] {
            for f in fs::read_dir(dir).into_iter().flatten() {
                // Unsure what is used: keep everything.
                let Ok(f) = f else { return };
                if f.path().extension().is_some_and(|x| x == "json" || x == "bak") {
                    let Ok(s) = fs::read(f.path()) else { return };
                    text.push_str(&String::from_utf8_lossy(&s));
                }
            }
        }
        for c in copies.flatten() {
            let name = c.file_name().to_string_lossy().into_owned();
            if valid_id(&name) && !text.contains(&name) {
                let _ = fs::remove_dir_all(c.path());
            }
        }
    }
}

impl Store {
    fn new(root: &Path, name: &str) -> Result<Self, String> {
        let dir = root.join(name);
        fs::create_dir_all(&dir).map_err(e)?;
        Ok(Store { dir })
    }
    /// Projects here, and how long ago each last changed or arrived.
    fn ages(&self) -> Vec<(String, std::time::Duration)> {
        let files = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        files
            .filter(|f| f.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|f| Some((f.path().file_stem()?.to_str()?.to_string(), f.metadata().ok()?.modified().ok()?.elapsed().ok()?)))
            .collect()
    }
    /// Moves a project to another shelf and notes the time.
    pub fn hand_over(&self, id: &str, to: &Store) -> Result<(), String> {
        let (from, there) = (self.path(id, "json")?, to.path(id, "json")?);
        if let Ok(f) = fs::File::options().write(true).open(&from) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
        for ext in ["bak", "png"] {
            let _ = fs::rename(self.path(id, ext)?, to.path(id, ext)?);
        }
        let _ = fs::remove_file(self.path(id, "tmp")?);
        fs::rename(from, there).map_err(e)
    }
    fn path(&self, id: &str, ext: &str) -> Result<PathBuf, String> {
        if valid_id(id) { Ok(self.dir.join(format!("{id}.{ext}"))) } else { Err("invalid project id".into()) }
    }
    pub fn cover(&self, id: &str) -> Result<PathBuf, String> {
        self.path(id, "png")
    }
    pub fn save(&self, p: &Project) -> Result<(), String> {
        let (to, tmp) = (self.path(&p.id, "json")?, self.path(&p.id, "tmp")?);
        let mut f = fs::File::create(&tmp).map_err(e)?;
        f.write_all(&serde_json::to_vec(p).map_err(|x| x.to_string())?).map_err(e)?;
        f.sync_all().map_err(e)?;
        if to.exists() {
            let _ = fs::copy(&to, self.path(&p.id, "bak")?);
        }
        fs::rename(&tmp, &to).map_err(e)
    }
    pub fn load(&self, id: &str) -> Result<Project, String> {
        read(&self.path(id, "json")?).or_else(|first| read(&self.path(id, "bak")?).map_err(|_| first))
    }
    /// Another project just like this one, under a new name.
    pub fn copy(&self, id: &str, name: &str) -> Result<String, String> {
        let p = Project { id: new_id(), name: name.into(), ..self.load(id)? };
        p.validate()?;
        self.save(&p)?;
        let _ = fs::copy(self.cover(id)?, self.cover(&p.id)?);
        Ok(p.id)
    }
    pub fn delete(&self, id: &str) -> Result<(), String> {
        for ext in ["json", "bak", "tmp", "png"] {
            match fs::remove_file(self.path(id, ext)?) {
                Err(x) if x.kind() != std::io::ErrorKind::NotFound => return Err(e(x)),
                _ => {}
            }
        }
        Ok(())
    }
    pub fn list(&self) -> Vec<Entry> {
        let mut out: Vec<Entry> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|f| {
                let modified = f.metadata().ok()?.modified().ok()?;
                let p = self.load(f.path().file_stem()?.to_str()?).ok()?;
                let cover = self.cover(&p.id).ok().filter(|c| c.exists());
                Some(Entry {
                    duration: p.duration(),
                    modified: modified.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
                    cover: cover.map(|c| c.to_string_lossy().into_owned()),
                    id: p.id, name: p.name, width: p.width, height: p.height,
                })
            })
            .collect();
        out.sort_by_key(|x| std::cmp::Reverse(x.modified));
        out
    }
    /// Every readable project here with its picture, by name.
    pub fn all(&self) -> Vec<(Project, Option<String>)> {
        let ids = self.ages().into_iter().filter_map(|(id, _)| self.load(&id).ok());
        let cover = |p: &Project| self.cover(&p.id).ok().filter(|c| c.exists()).map(|c| c.to_string_lossy().into_owned());
        let mut out: Vec<_> = ids.map(|p| (cover(&p), p)).map(|(c, p)| (p, c)).collect();
        out.sort_by(|a, b| a.0.name.cmp(&b.0.name));
        out
    }
}

const MARK: &[u8] = b"ClipCraft project 1\n";

/// Reads exactly this many bytes, without trusting the number.
fn take(f: &mut impl Read, n: u64, most: u64) -> Result<Vec<u8>, String> {
    let bad = "this file is not a complete ClipCraft project";
    if n > most {
        return Err(bad.into());
    }
    let mut out = vec![];
    f.take(n).read_to_end(&mut out).map_err(e)?;
    if out.len() as u64 == n { Ok(out) } else { Err(bad.into()) }
}
fn number(f: &mut impl Read) -> Result<u64, String> {
    Ok(u64::from_le_bytes(take(f, 8, 8)?.try_into().unwrap()))
}

/// Writes a project with all its files into one: a mark, then each part after its length.
/// The parts are the project, its looks as `[id, name]`, and for each a table; then the files.
pub fn pack(p: &Project, looks: &Path, to: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Result<(), String> {
    let gone = |a: &Asset| format!("\"{}\" is missing. Relink or remove it first", a.name);
    let mut sizes = vec![];
    for a in p.assets.values() {
        sizes.push(fs::metadata(&a.path).ok().filter(|m| m.is_file()).ok_or_else(|| gone(a))?.len());
    }
    let total = sizes.iter().sum::<u64>().max(1);
    let tmp = to.with_extension("part");
    let write = || -> Result<(), String> {
        let mut f = std::io::BufWriter::new(fs::File::create(&tmp).map_err(|x| format!("cannot write to that folder: {x}"))?);
        let full = |x: std::io::Error| format!("cannot write the file (is the disk full?): {x}");
        let part = |f: &mut dyn Write, d: &[u8]| f.write_all(&(d.len() as u64).to_le_bytes()).and_then(|_| f.write_all(d)).map_err(full);
        f.write_all(MARK).map_err(full)?;
        part(&mut f, &serde_json::to_vec(p).map_err(|x| x.to_string())?)?;
        let mut used: Vec<&String> = p.every_clip().map(|c| &c.0.props.lut).filter(|l| valid_id(l)).collect();
        used.sort_unstable();
        used.dedup();
        let found: Vec<(&String, Vec<u8>)> = used.into_iter().filter_map(|l| Some((l, crate::lut::read(looks, l)?))).collect();
        part(&mut f, &serde_json::to_vec(&found.iter().map(|l| l.0).collect::<Vec<_>>()).map_err(|x| x.to_string())?)?;
        for (_, d) in &found {
            part(&mut f, d)?;
        }
        let mut done = 0u64;
        let mut chunk = vec![0; 1 << 20];
        for (a, size) in p.assets.values().zip(&sizes) {
            f.write_all(&size.to_le_bytes()).map_err(full)?;
            let mut from = fs::File::open(&a.path).map_err(|_| gone(a))?.take(*size);
            let mut left = *size;
            while left > 0 {
                if stop() {
                    return Err(crate::export::CANCELLED.into());
                }
                let n = from.read(&mut chunk).map_err(e)?;
                if n == 0 {
                    return Err(format!("\"{}\" changed while it was read", a.name));
                }
                f.write_all(&chunk[..n]).map_err(full)?;
                (left, done) = (left - n as u64, done + n as u64);
                progress(done as f32 / total as f32);
            }
        }
        let f = f.into_inner().map_err(|x| full(x.into_error()))?;
        f.sync_all().map_err(full)?;
        fs::rename(&tmp, to).map_err(full)
    };
    let r = write();
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

/// Unpacks what `pack` made. Its files go into folders of their own in `media`.
pub fn unpack(from: &Path, media: &Path, looks: &Path, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Result<Project, String> {
    let mut made = vec![];
    let mut read = || -> Result<Project, String> {
        let f = fs::File::open(from).map_err(e)?;
        let total = f.metadata().map_err(e)?.len();
        let mut f = std::io::BufReader::new(f);
        if take(&mut f, MARK.len() as u64, 64)? != MARK {
            return Err("this is not a ClipCraft project file".into());
        }
        let n = number(&mut f)?;
        let mut p: Project = serde_json::from_slice(&take(&mut f, n, MAX_BYTES)?).map_err(|x| format!("the project file is damaged: {x}"))?;
        p.validate()?;
        // Media ids become file names in the cache.
        if p.assets.iter().any(|(id, a)| !valid_id(id) || a.id != *id || !(0..=crate::model::MAX_TIME).contains(&a.duration)) {
            return Err("the project file is damaged: invalid media".into());
        }
        p.id = new_id();
        let n = number(&mut f)?;
        let ids: Vec<String> = serde_json::from_slice(&take(&mut f, n, 1 << 20)?).map_err(|x| format!("the project file is damaged: {x}"))?;
        for id in ids {
            let n = number(&mut f)?;
            let table = take(&mut f, n, 1 << 20)?;
            crate::lut::keep(looks, &id, &table)?;
        }
        let mut done = 0u64;
        let mut chunk = vec![0; 1 << 20];
        for a in p.assets.values_mut() {
            let size = number(&mut f)?;
            if size > total {
                return Err("this file is not a complete ClipCraft project".into());
            }
            let dir = media.join(new_id());
            fs::create_dir_all(&dir).map_err(e)?;
            made.push(dir.clone());
            // Only the ending of the old name is kept, and only if it is an ordinary one.
            let end = Path::new(&a.path).extension().and_then(|x| x.to_str()).filter(|x| x.len() <= 5 && x.bytes().all(|b| b.is_ascii_alphanumeric()));
            let to = dir.join(format!("Media.{}", end.unwrap_or("bin")));
            let mut out = fs::File::create(&to).map_err(e)?;
            let mut left = size;
            while left > 0 {
                if stop() {
                    return Err(crate::export::CANCELLED.into());
                }
                let want = left.min(chunk.len() as u64) as usize;
                let n = f.read(&mut chunk[..want]).map_err(e)?;
                if n == 0 {
                    return Err("this file is not a complete ClipCraft project".into());
                }
                out.write_all(&chunk[..n]).map_err(|x| format!("cannot unpack the project (is the disk full?): {x}"))?;
                (left, done) = (left - n as u64, done + n as u64);
                progress(done as f32 / total as f32);
            }
            a.path = to.to_string_lossy().into_owned();
        }
        Ok(p)
    };
    let r = read();
    if r.is_err() {
        for d in made {
            let _ = fs::remove_dir_all(d);
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_backup_recovery_and_hostile_input() {
        let dir = std::env::temp_dir().join(format!("clipcraft-store-{}", crate::model::new_id()));
        let shelves = Shelves::new(&dir).unwrap();
        let s = &shelves.projects;
        let mut p = Project::new("one", 1920, 1080, 30);
        s.save(&p).unwrap();
        p.name = "two".into();
        s.save(&p).unwrap();
        assert_eq!(s.load(&p.id).unwrap(), p);
        fs::write(s.path(&p.id, "json").unwrap(), b"{\"version\":1,").unwrap();
        assert_eq!(s.load(&p.id).unwrap().name, "one");
        assert_eq!(s.list().len(), 1);
        for bad in ["../../etc/passwd", "", "a/b", "0123"] {
            assert!(s.load(bad).is_err() && s.delete(bad).is_err());
        }
        let mut q = Project::new("q", 1920, 1080, 30);
        q.width = 1 << 30;
        s.save(&q).unwrap();
        assert!(s.load(&q.id).is_err());
        // Copies of media go only once no project mentions them.
        let (used, unused) = (crate::model::new_id(), crate::model::new_id());
        for d in [&used, &unused, &"holiday".to_string()] {
            fs::create_dir_all(dir.join("media").join(d)).unwrap();
        }
        p.name = format!("/media/{used}/a.mp4");
        s.save(&p).unwrap();
        Shelves::new(&dir).unwrap();
        let left = |d: &str| dir.join("media").join(d).exists();
        assert!(left(&used) && !left(&unused) && left("holiday"));
        // Deleted projects come back whole, keep their media, and go after a month.
        let gone = &shelves.deleted;
        s.hand_over(&p.id, gone).unwrap();
        assert!(s.load(&p.id).is_err() && gone.list().len() == 1);
        Shelves::new(&dir).unwrap();
        assert!(left(&used));
        gone.hand_over(&p.id, s).unwrap();
        assert_eq!(s.load(&p.id).unwrap(), p);
        s.hand_over(&p.id, gone).unwrap();
        let old = std::time::SystemTime::now() - KEEP - std::time::Duration::from_secs(60);
        fs::File::options().write(true).open(gone.path(&p.id, "json").unwrap()).unwrap().set_modified(old).unwrap();
        Shelves::new(&dir).unwrap();
        assert!(gone.list().is_empty() && !left(&used));
        assert!(s.hand_over("../x", gone).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_project_travels_in_one_file() {
        let dir = std::env::temp_dir().join(format!("clipcraft-pack-{}", new_id()));
        let (media, looks) = (dir.join("media"), dir.join("looks"));
        fs::create_dir_all(&dir).unwrap();
        let bytes: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let file = dir.join("my clip.mp4");
        fs::write(&file, &bytes).unwrap();
        let mut p = Project::new("Trip", 1280, 720, 30);
        let id = new_id();
        let a = Asset {
            id: id.clone(), path: file.to_string_lossy().into(), name: "my clip.mp4".into(), kind: crate::model::AssetKind::Video,
            duration: 100, width: 10, height: 10, has_audio: false, repeats: false, credit: String::new(),
        };
        p.assets.insert(id.clone(), a);
        let one = dir.join("Trip.clipcraft");
        pack(&p, &looks, &one, &|| false, &|_| {}).unwrap();
        let back = unpack(&one, &media, &looks, &|| false, &|_| {}).unwrap();
        let path = Path::new(&back.assets[&id].path);
        assert!(back.id != p.id && back.name == "Trip" && path.starts_with(&media) && fs::read(path).unwrap() == bytes);

        // Cut short, changed or made up: refused, and nothing is left behind.
        let whole = fs::read(&one).unwrap();
        let clean = dir.join("clean");
        for (i, bad) in [&whole[..whole.len() - 1], &whole[..40], &whole[..3], &[]].into_iter().enumerate() {
            fs::write(&one, bad).unwrap();
            assert!(unpack(&one, &clean, &looks, &|| false, &|_| {}).is_err(), "case {i}");
        }
        let mut huge = whole.clone();
        huge[MARK.len()..MARK.len() + 8].fill(0xff);
        fs::write(&one, huge).unwrap();
        assert!(unpack(&one, &clean, &looks, &|| false, &|_| {}).is_err());
        // An id that would lead out of the cache folder.
        let mut sly = p.clone();
        let mut a = sly.assets.remove(&id).unwrap();
        a.id = "../../x".into();
        sly.assets.insert(a.id.clone(), a);
        pack(&sly, &looks, &one, &|| false, &|_| {}).unwrap();
        assert!(unpack(&one, &clean, &looks, &|| false, &|_| {}).unwrap_err().contains("media"));
        fs::write(&one, &whole).unwrap();
        assert!(unpack(&one, &clean, &looks, &|| true, &|_| {}).is_err());
        assert!(!clean.exists() || fs::read_dir(&clean).unwrap().count() == 0);
        fs::remove_file(&file).unwrap();
        assert!(pack(&p, &looks, &one, &|| false, &|_| {}).unwrap_err().contains("missing"));
        assert_eq!(fs::read(&one).unwrap(), whole);
        fs::remove_dir_all(dir).unwrap();
    }
}
