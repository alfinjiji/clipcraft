//! Colour looks from `.cube` files. Each becomes a table of one size, kept in a folder of the
//! app and shared by every renderer.

use crate::media::Image;
use crate::model::{new_id, valid_id};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Steps a side. The table is a strip of N squares, N by N each: red across, green down,
/// one square for each blue.
pub const N: usize = 33;
const MOST: usize = 200;
const LONGEST: usize = 8 << 20;

type Known = HashMap<String, (String, Arc<Image>)>;
static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Known) -> T) -> T {
    f(KNOWN.lock().unwrap().get_or_insert_default())
}

pub fn get(id: &str) -> Option<Arc<Image>> {
    with(|k| k.get(id).map(|l| l.1.clone()))
}

fn file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.look"))
}

/// The looks in a folder, by name.
pub fn list(dir: &Path) -> Vec<(String, String)> {
    let mut out = vec![];
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten().take(MOST * 2) {
        let path = f.path();
        let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        if !valid_id(&id) || path.extension().is_none_or(|e| e != "look") {
            continue;
        }
        let known = with(|k| k.get(&id).map(|l| l.0.clone()));
        let name = known.or_else(|| {
            let (name, table) = load(&path)?;
            with(|k| k.insert(id.clone(), (name.clone(), table)));
            Some(name)
        });
        out.extend(name.map(|n| (id, n)));
    }
    out.sort_by_key(|(id, n)| (n.to_lowercase(), id.clone()));
    out
}

fn load(path: &Path) -> Option<(String, Arc<Image>)> {
    const TABLE: usize = N * N * N * 3;
    if std::fs::metadata(path).ok()?.len() > (TABLE + 400) as u64 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let (head, table) = data.split_at_checked(data.len().checked_sub(TABLE)?)?;
    Some((String::from_utf8(head.to_vec()).ok()?, Arc::new(picture(table))))
}

fn picture(table: &[u8]) -> Image {
    let data = table.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    Image::new((N * N) as u32, N as u32, 0, data)
}

/// Reads a `.cube` file and keeps it. Answers with its id.
pub fn add(dir: &Path, name: &str, text: &str) -> Result<String, String> {
    if list(dir).len() >= MOST {
        return Err("delete a look first; there is room for 200".into());
    }
    let (title, table) = parse(text)?;
    let mut name = if title.is_empty() { name.trim() } else { &title }.to_string();
    name.retain(|c| !c.is_control());
    let name: String = name.chars().take(60).collect();
    let name = if name.is_empty() { "Look".into() } else { name };
    let id = new_id();
    let to = file(dir, &id);
    let tmp = to.with_extension("tmp");
    let data = [name.as_bytes(), &table].concat();
    std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&tmp, data))
        .and_then(|_| std::fs::rename(&tmp, &to))
        .map_err(|e| format!("cannot save the look: {e}"))?;
    with(|k| k.insert(id.clone(), (name, Arc::new(picture(&table)))));
    Ok(id)
}

/// A look as it is stored, to go with a project.
pub fn read(dir: &Path, id: &str) -> Option<Vec<u8>> {
    let path = file(dir, id);
    load(&path)?;
    std::fs::read(path).ok()
}

/// Stores a look that came with a project, unless it is there already.
pub fn keep(dir: &Path, id: &str, data: &[u8]) -> Result<(), String> {
    if !valid_id(id) {
        return Err("unknown look".into());
    }
    let to = file(dir, id);
    if to.exists() {
        return Ok(());
    }
    if list(dir).len() >= MOST {
        return Err("delete a look first; there is room for 200".into());
    }
    let tmp = to.with_extension("tmp");
    std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&tmp, data)).map_err(|e| format!("cannot save the look: {e}"))?;
    let Some((name, table)) = load(&tmp) else {
        let _ = std::fs::remove_file(&tmp);
        return Err("a look in this project is damaged".into());
    };
    std::fs::rename(&tmp, &to).map_err(|e| format!("cannot save the look: {e}"))?;
    with(|k| k.insert(id.into(), (name, table)));
    Ok(())
}

pub fn delete(dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("unknown look".into());
    }
    std::fs::remove_file(file(dir, id)).map_err(|e| format!("cannot delete the look: {e}"))?;
    with(|k| k.remove(id));
    Ok(())
}

/// The title and the table, resampled to `N` steps in the order of the strip.
fn parse(text: &str) -> Result<(String, Vec<u8>), String> {
    let bad = |what: &str| format!("this is not a usable .cube file: {what}");
    if text.len() > LONGEST {
        return Err(bad("it is too large"));
    }
    let three = |s: &str| -> Option<[f32; 3]> {
        let mut it = s.split_whitespace().map(|v| v.parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() < 1e4));
        let v = [it.next()??, it.next()??, it.next()??];
        it.next().is_none().then_some(v)
    };
    let (mut title, mut size, mut flat) = (String::new(), 0usize, false);
    let (mut lo, mut hi) = ([0f32; 3], [1f32; 3]);
    let mut rows: Vec<[f32; 3]> = vec![];
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            match word {
                "TITLE" => title = rest.trim().trim_matches('"').trim().into(),
                "LUT_3D_SIZE" | "LUT_1D_SIZE" => {
                    flat = word == "LUT_1D_SIZE";
                    size = rest.trim().parse().map_err(|_| bad("its size cannot be read"))?;
                    if size < 2 || size > if flat { 65_536 } else { 65 } {
                        return Err(bad("its size is not supported"));
                    }
                }
                "DOMAIN_MIN" => lo = three(rest).ok_or_else(|| bad("its range cannot be read"))?,
                "DOMAIN_MAX" => hi = three(rest).ok_or_else(|| bad("its range cannot be read"))?,
                "LUT_3D_INPUT_RANGE" | "LUT_1D_INPUT_RANGE" => {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
                    let [a, b] = v[..] else { return Err(bad("its range cannot be read")) };
                    (lo, hi) = ([a; 3], [b; 3]);
                }
                _ => {}
            }
            continue;
        }
        rows.push(three(line).ok_or_else(|| bad("a line does not hold three numbers"))?);
        if rows.len() > 65 * 65 * 65 {
            return Err(bad("it has too many lines"));
        }
    }
    if size == 0 || rows.len() != if flat { size } else { size * size * size } {
        return Err(bad("its number of lines does not match its size"));
    }
    if (0..3).any(|k| hi[k] - lo[k] < 1e-3) {
        return Err(bad("its range is empty"));
    }
    // Where a colour lies between the rows: the row below and the way to the next.
    let place = |i: usize, k: usize| {
        let x = ((i as f32 / (N - 1) as f32 - lo[k]) / (hi[k] - lo[k])).clamp(0.0, 1.0) * (size - 1) as f32;
        let a = (x as usize).min(size - 2);
        (a, x - a as f32)
    };
    let mut out = Vec::with_capacity(N * N * N * 3);
    for g in 0..N {
        for b in 0..N {
            for r in 0..N {
                let at = [place(r, 0), place(g, 1), place(b, 2)];
                for k in 0..3 {
                    let v = if flat {
                        let (a, f) = at[k];
                        rows[a][k] * (1.0 - f) + rows[a + 1][k] * f
                    } else {
                        (0..8usize)
                            .map(|c| {
                                let (mut w, mut i, mut stride) = (1.0, 0, 1);
                                for (d, (a, f)) in at.iter().enumerate() {
                                    let up = c >> d & 1;
                                    w *= if up == 1 { *f } else { 1.0 - f };
                                    i += (a + up) * stride;
                                    stride *= size;
                                }
                                rows[i][k] * w
                            })
                            .sum()
                    };
                    out.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
            }
        }
    }
    Ok((title, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(n: usize, f: impl Fn([f32; 3]) -> [f32; 3]) -> String {
        let mut s = format!("# made here\nTITLE \"Test look\"\nLUT_3D_SIZE {n}\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n\n");
        let v = |i: usize| i as f32 / (n - 1) as f32;
        for b in 0..n {
            for g in 0..n {
                for r in 0..n {
                    let c = f([v(r), v(g), v(b)]);
                    s += &format!("{:.6} {:.6} {:.6}\n", c[0], c[1], c[2]);
                }
            }
        }
        s
    }
    fn at(t: &[u8], r: usize, g: usize, b: usize) -> [u8; 3] {
        let i = (g * N * N + b * N + r) * 3;
        [t[i], t[i + 1], t[i + 2]]
    }

    #[test]
    fn tables_of_any_size_keep_their_colours() {
        for n in [2, 17, 33, 65] {
            let (title, t) = parse(&cube(n, |[r, g, b]| [b, r, 1.0 - g])).unwrap();
            assert_eq!(title, "Test look");
            for (r, g, b) in [(0, 0, 0), (32, 0, 0), (0, 32, 0), (0, 0, 32), (8, 16, 24)] {
                let want = [b, r, 32 - g].map(|v| (v as f32 / 32.0 * 255.0).round() as u8);
                assert!(at(&t, r, g, b).iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1), "{n}: {r} {g} {b}");
            }
        }
        let (_, t) = parse("LUT_1D_SIZE 3\n0 0 0\n0.8 0.5 0.2\n1 1 1").unwrap();
        assert_eq!(at(&t, 16, 16, 16), [204, 128, 51]);
    }

    #[test]
    fn broken_files_are_refused() {
        let good = cube(3, |c| c);
        let cut = &good[..good.len() - 30];
        for text in [
            "", "hello", cut, "LUT_3D_SIZE 0", "LUT_3D_SIZE 999999999999999999999", "LUT_3D_SIZE 66", "LUT_3D_SIZE -2", "LUT_1D_SIZE 1\n0 0 0",
            "LUT_1D_SIZE 2\n0 0\n1 1 1", "LUT_1D_SIZE 2\n0 0 NaN\n1 1 1", "LUT_1D_SIZE 2\n0 0 inf\n1 1 1", "LUT_1D_SIZE 2\nDOMAIN_MAX 0 0 0\n0 0 0\n1 1 1",
        ] {
            assert!(parse(text).is_err(), "{text:.40}");
        }
        let dir = std::env::temp_dir().join(format!("clipcraft-looks-{}", new_id()));
        assert!(delete(&dir, "../../etc/passwd").is_err());
        let id = add(&dir, "x", &good).unwrap();
        with(|k| k.clear());
        assert_eq!(list(&dir), [(id.clone(), "Test look".to_string())]);
        assert!(get(&id).is_some());
        std::fs::write(file(&dir, &new_id()), b"short").unwrap();
        assert_eq!(list(&dir).len(), 1);
        delete(&dir, &id).unwrap();
        assert!(get(&id).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
