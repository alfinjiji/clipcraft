//! Projects on disk. Every write goes to a temporary file, is synced, then renamed; the
//! previous version is kept as a backup and used if the main file is damaged.

use crate::model::{Project, valid_id};
use serde::Serialize;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 64 << 20;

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

impl Store {
    pub fn new(root: &Path) -> Result<Self, String> {
        let dir = root.join("projects");
        fs::create_dir_all(&dir).map_err(e)?;
        let s = Store { dir };
        s.tidy(&root.join("media"));
        Ok(s)
    }
    /// On phones, chosen media is copied to `media/<id>/`. Removes copies no project uses.
    fn tidy(&self, media: &Path) {
        let Ok(copies) = fs::read_dir(media) else { return };
        let mut text = String::new();
        for f in fs::read_dir(&self.dir).into_iter().flatten() {
            // Unsure what is used: keep everything.
            let Ok(f) = f else { return };
            if f.path().extension().is_some_and(|x| x == "json" || x == "bak") {
                let Ok(s) = fs::read(f.path()) else { return };
                text.push_str(&String::from_utf8_lossy(&s));
            }
        }
        for c in copies.flatten() {
            let name = c.file_name().to_string_lossy().into_owned();
            if valid_id(&name) && !text.contains(&name) {
                let _ = fs::remove_dir_all(c.path());
            }
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_backup_recovery_and_hostile_input() {
        let dir = std::env::temp_dir().join(format!("clipcraft-store-{}", crate::model::new_id()));
        let s = Store::new(&dir).unwrap();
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
        Store::new(&dir).unwrap();
        let left = |d: &str| dir.join("media").join(d).exists();
        assert!(left(&used) && !left(&unused) && left("holiday"));
        s.delete(&p.id).unwrap();
        assert!(s.load(&p.id).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
