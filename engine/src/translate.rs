//! Translates captions on this device. The model, SMaLL-100, knows a hundred languages and is a
//! file that the user adds once; `models/translate.py` makes it. It is read where it lies, so
//! the system can let go of parts of it when memory gets short.

use crate::export::CANCELLED;
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

const WIDE: usize = 1024;
const HEADS: usize = 16;
const HEAD: usize = WIDE / HEADS;
const INNER: usize = 4 * WIDE;
const LAYERS: [usize; 2] = [12, 3];
const END: usize = 2;
const UNKNOWN: usize = 3;
/// Longest text translated in one go, in parts of words.
const LONGEST: usize = 160;
/// Translations followed at the same time.
const BEAMS: usize = 2;
const MAGIC: &[u8] = b"ClipCraft translation 1\n";

/// Where a table lies in the file: a step for every row, then numbers of 8 bits.
#[derive(Clone)]
struct Table {
    rows: usize,
    columns: usize,
    at: usize,
}
struct Layer {
    table: Table,
    /// Added to the result; none for the table of words.
    bias: usize,
}
/// Evens numbers out: factors, then what is added.
#[derive(Clone, Copy)]
struct Norm(usize);
struct Look {
    norm: Norm,
    /// Question, key, value, result.
    parts: [Layer; 4],
}
struct Block {
    itself: Look,
    /// Only where the translation is made: looks at the original.
    original: Option<Look>,
    norm: Norm,
    wide: [Layer; 2],
}
struct Side {
    blocks: Vec<Block>,
    norm: Norm,
}

pub struct Translator {
    file: memmap2::Mmap,
    words: Vec<Range<usize>>,
    ids: HashMap<Vec<u8>, (usize, f32)>,
    languages: Vec<String>,
    table: Table,
    sides: [Side; 2],
}

/// Reads the file from the front.
struct Reader<'a>(&'a [u8], usize);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.1.checked_add(n)?;
        let part = self.0.get(self.1..end)?;
        self.1 = end;
        Some(part)
    }
    fn number(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }
    fn even(&mut self) {
        self.1 = self.1.next_multiple_of(4);
    }
    fn floats(&mut self, n: usize) -> Option<usize> {
        let at = self.1;
        self.take(4 * n).map(|_| at)
    }
    fn table(&mut self, rows: usize, columns: usize) -> Option<Table> {
        let at = self.1;
        self.take(rows.checked_mul(columns + 4)?)?;
        self.even();
        Some(Table { rows, columns, at })
    }
    fn layer(&mut self, rows: usize, columns: usize) -> Option<Layer> {
        Some(Layer { table: self.table(rows, columns)?, bias: self.floats(rows)? })
    }
    fn norm(&mut self) -> Option<Norm> {
        self.floats(2 * WIDE).map(Norm)
    }
    fn look(&mut self) -> Option<Look> {
        let norm = self.norm()?;
        Some(Look { norm, parts: [self.layer(WIDE, WIDE)?, self.layer(WIDE, WIDE)?, self.layer(WIDE, WIDE)?, self.layer(WIDE, WIDE)?] })
    }
    fn side(&mut self, which: usize) -> Option<Side> {
        let mut blocks = vec![];
        for _ in 0..LAYERS[which] {
            blocks.push(Block {
                itself: self.look()?,
                original: if which == 1 { Some(self.look()?) } else { None },
                norm: self.norm()?,
                wide: [self.layer(INNER, WIDE)?, self.layer(WIDE, INNER)?],
            });
        }
        Some(Side { blocks, norm: self.norm()? })
    }
}

#[inline(always)]
fn sum(a: &[i16], b: &[i8]) -> i32 {
    a.iter().zip(b).map(|(a, b)| *a as i32 * *b as i32).sum()
}

fn dot(a: &[i16], b: &[i8]) -> i32 {
    #[cfg(target_arch = "x86_64")]
    {
        #[target_feature(enable = "avx2")]
        fn wide(a: &[i16], b: &[i8]) -> i32 {
            sum(a, b)
        }
        if is_x86_feature_detected!("avx2") {
            // SAFETY: just found to be there.
            return unsafe { wide(a, b) };
        }
    }
    sum(a, b)
}

fn threads() -> usize {
    // One less than there are, so that the interface stays quick.
    std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 4)
}

/// What the translation has seen so far, for one layer.
#[derive(Clone, Default)]
struct Seen {
    keys: Vec<f32>,
    values: Vec<f32>,
}

impl Translator {
    pub fn open(path: &Path) -> Result<Translator, String> {
        let file = std::fs::File::open(path).map_err(|e| format!("cannot open the translation file: {e}"))?;
        // SAFETY: the file was checked, belongs to the app and is only ever replaced by rename.
        let file = unsafe { memmap2::Mmap::map(&file) }.map_err(|e| format!("cannot open the translation file: {e}"))?;
        Self::read(file).ok_or("the translation file is damaged; add it again".into())
    }

    fn read(file: memmap2::Mmap) -> Option<Translator> {
        let mut r = Reader(&file, 0);
        if r.take(MAGIC.len())? != MAGIC {
            return None;
        }
        let (count, spoken) = (r.number()?, r.number()?);
        if !(4..=200_000).contains(&count) || !(1..=200).contains(&spoken) {
            return None;
        }
        let (mut words, mut ids) = (vec![], HashMap::with_capacity(count));
        for id in 0..count {
            let score = f32::from_le_bytes(r.take(4)?.try_into().ok()?);
            let n = r.take(1)?[0] as usize;
            words.push(r.1..r.1 + n);
            let text = r.take(n)?;
            if score > -1e8 && n > 0 {
                ids.insert(text.to_vec(), (id, score));
            }
        }
        let mut languages = vec![];
        for _ in 0..spoken {
            let n = r.take(1)?[0] as usize;
            languages.push(std::str::from_utf8(r.take(n)?).ok()?.to_string());
        }
        r.even();
        // Eight rows after the languages are not used for anything.
        let table = r.table(count + spoken + 8, WIDE)?;
        let sides = [r.side(0)?, r.side(1)?];
        if r.1 != file.len() {
            return None;
        }
        Some(Translator { words, ids, languages, table, sides, file })
    }

    fn floats(&self, at: usize, n: usize) -> &[f32] {
        // Everything was found to lie in the file, at multiples of four.
        bytemuck::cast_slice(&self.file[at..at + 4 * n])
    }

    fn row(&self, t: &Table, i: usize) -> (f32, &[i8]) {
        let step = self.floats(t.at, t.rows)[i];
        let at = t.at + 4 * t.rows + i * t.columns;
        (step, bytemuck::cast_slice(&self.file[at..at + t.columns]))
    }

    /// Every row of `x` times every row of the table.
    fn times(&self, t: &Table, bias: Option<usize>, x: &[f32]) -> Vec<f32> {
        let count = x.len() / t.columns;
        // Eleven bits and the table's eight, 4096 times, stay within 32.
        let mut small = vec![0i16; x.len()];
        let steps: Vec<f32> = x
            .chunks_exact(t.columns)
            .zip(small.chunks_exact_mut(t.columns))
            .map(|(x, small)| {
                let step = x.iter().fold(0f32, |a, v| a.max(v.abs())) / 2047.0;
                if step > 0.0 {
                    x.iter().zip(small).for_each(|(x, s)| *s = (x / step).round() as i16);
                }
                step
            })
            .collect();
        let bias = bias.map(|at| self.floats(at, t.rows));
        let some = |rows: Range<usize>| -> Vec<f32> {
            let mut out = Vec::with_capacity(rows.len() * count);
            for i in rows {
                let (step, row) = self.row(t, i);
                let add = bias.map_or(0.0, |b| b[i]);
                out.extend(small.chunks_exact(t.columns).zip(&steps).map(|(x, s)| dot(x, row) as f32 * step * s + add));
            }
            out
        };
        let many = if t.rows * t.columns * count < 2_000_000 { 1 } else { threads() };
        let each = t.rows.div_ceil(many);
        let parts: Vec<Vec<f32>> = std::thread::scope(|s| {
            let others: Vec<_> = (1..many).map(|k| (k * each).min(t.rows)..((k + 1) * each).min(t.rows)).map(|r| s.spawn(|| some(r))).collect();
            let mut all = vec![some(0..each.min(t.rows))];
            all.extend(others.into_iter().map(|t| t.join().unwrap_or_default()));
            all
        });
        // By row of the table so far; wanted by row of `x`.
        let mut out = vec![0f32; count * t.rows];
        for (r, v) in parts.iter().flat_map(|p| p.chunks_exact(count)).enumerate() {
            v.iter().enumerate().for_each(|(i, v)| out[i * t.rows + r] = *v);
        }
        out
    }

    fn layer(&self, l: &Layer, x: &[f32]) -> Vec<f32> {
        self.times(&l.table, Some(l.bias), x)
    }

    fn even(&self, n: Norm, x: &[f32]) -> Vec<f32> {
        let (factor, add) = self.floats(n.0, 2 * WIDE).split_at(WIDE);
        x.chunks_exact(WIDE)
            .flat_map(|x| {
                let mean = x.iter().sum::<f32>() / WIDE as f32;
                let spread = (x.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / WIDE as f32 + 1e-5).sqrt();
                x.iter().zip(factor.iter().zip(add)).map(move |(v, (f, a))| (v - mean) / spread * f + a)
            })
            .collect()
    }

    /// Each row of `x` gathers what it needs from all that was seen.
    fn gather(&self, look: &Look, x: &[f32], seen: &Seen) -> Vec<f32> {
        let ask = self.layer(&look.parts[0], x);
        let mut out = vec![0f32; ask.len()];
        let many = seen.keys.len() / WIDE;
        let mut weight = vec![0f32; many];
        for (ask, out) in ask.chunks_exact(WIDE).zip(out.chunks_exact_mut(WIDE)) {
            for h in 0..HEADS {
                let part = h * HEAD..(h + 1) * HEAD;
                for (w, k) in weight.iter_mut().zip(seen.keys.chunks_exact(WIDE)) {
                    *w = ask[part.clone()].iter().zip(&k[part.clone()]).map(|(a, b)| a * b).sum::<f32>() / (HEAD as f32).sqrt();
                }
                let most = weight.iter().fold(f32::MIN, |a, v| a.max(*v));
                weight.iter_mut().for_each(|w| *w = (*w - most).exp());
                let sum: f32 = weight.iter().sum();
                for (w, v) in weight.iter().zip(seen.values.chunks_exact(WIDE)) {
                    out[part.clone()].iter_mut().zip(&v[part.clone()]).for_each(|(o, v)| *o += v * w / sum);
                }
            }
        }
        self.layer(&look.parts[3], &out)
    }

    fn see(&self, look: &Look, x: &[f32], seen: &mut Seen) {
        seen.keys.extend(self.layer(&look.parts[1], x));
        seen.values.extend(self.layer(&look.parts[2], x));
    }

    /// The numbers that stand for a part of a word at a place.
    fn enter(&self, id: usize, place: usize, x: &mut Vec<f32>) {
        let (step, row) = self.row(&self.table, id);
        let half = WIDE / 2;
        x.extend(row.iter().enumerate().map(|(i, v)| {
            let a = (place + 2) as f32 * (-(10_000f32.ln()) / (half - 1) as f32 * (i % half) as f32).exp();
            *v as f32 * step * (WIDE as f32).sqrt() + if i < half { a.sin() } else { a.cos() }
        }));
    }

    fn widen(&self, b: &Block, x: &mut [f32]) {
        let mut y = self.layer(&b.wide[0], &self.even(b.norm, x));
        y.iter_mut().for_each(|v| *v = v.max(0.0));
        add(x, &self.layer(&b.wide[1], &y));
    }

    /// Splits text into the parts the model knows: signs grow together, the commonest pair first.
    fn parts(&self, text: &str) -> Vec<usize> {
        let mut out = vec![];
        for word in text.split_whitespace() {
            let word = format!("▁{word}");
            let mut cuts: Vec<usize> = word.char_indices().map(|c| c.0).chain([word.len()]).collect();
            let known = |from: usize, to: usize| self.ids.get(&word.as_bytes()[from..to]);
            let pair = |cuts: &[usize], i: usize| known(cuts[i], *cuts.get(i + 2)?).map(|p| p.1);
            let mut pairs: Vec<Option<f32>> = (0..cuts.len()).map(|i| pair(&cuts, i)).collect();
            // The first of the best.
            while let Some((at, _)) = pairs.iter().enumerate().filter_map(|(i, p)| Some((i, (*p)?))).reduce(|a, b| if b.1 > a.1 { b } else { a }) {
                cuts.remove(at + 1);
                pairs.remove(at + 1);
                pairs[at] = pair(&cuts, at);
                if at > 0 {
                    pairs[at - 1] = pair(&cuts, at - 1);
                }
            }
            for c in cuts.windows(2) {
                let id = known(c[0], c[1]).map_or(UNKNOWN, |p| p.0);
                if id != UNKNOWN || out.last() != Some(&UNKNOWN) {
                    out.push(id);
                }
            }
        }
        out
    }

    /// `to` is one of `languages`.
    pub fn translate(&self, text: &str, to: &str, stop: &AtomicBool) -> Result<String, String> {
        let language = self.languages.iter().position(|l| l == to).ok_or("that language is not known")?;
        // A line of text is never longer than this; anything beyond would be cut off below.
        let text: String = plain(text).chars().take(1000).collect();
        let mut from = self.parts(&text);
        if from.is_empty() {
            return Ok(String::new());
        }
        from.truncate(LONGEST);
        from.insert(0, self.words.len() + language);
        from.push(END);
        let mut x = vec![];
        from.iter().enumerate().for_each(|(i, id)| self.enter(*id, i, &mut x));
        let [hear, say] = &self.sides;
        for b in &hear.blocks {
            if stop.load(SeqCst) {
                return Err(CANCELLED.into());
            }
            let y = self.even(b.itself.norm, &x);
            let mut seen = Seen::default();
            self.see(&b.itself, &y, &mut seen);
            add(&mut x, &self.gather(&b.itself, &y, &seen));
            self.widen(b, &mut x);
        }
        let heard = self.even(hear.norm, &x);
        let original: Vec<Seen> = say
            .blocks
            .iter()
            .filter_map(|b| b.original.as_ref())
            .map(|look| {
                let mut seen = Seen::default();
                self.see(look, &heard, &mut seen);
                seen
            })
            .collect();
        struct Way {
            score: f32,
            said: Vec<usize>,
            seen: Vec<Seen>,
        }
        let mut ways = vec![Way { score: 0.0, said: vec![END], seen: vec![Seen::default(); say.blocks.len()] }];
        let mut done: Vec<(f32, Vec<usize>)> = vec![];
        for place in 0..(2 * from.len() + 10).min(LONGEST) {
            if stop.load(SeqCst) {
                return Err(CANCELLED.into());
            }
            let mut next: Vec<(f32, usize, usize)> = vec![];
            for (n, w) in ways.iter_mut().enumerate() {
                let mut x = vec![];
                self.enter(*w.said.last().unwrap_or(&END), place, &mut x);
                for ((b, seen), original) in say.blocks.iter().zip(&mut w.seen).zip(&original) {
                    let y = self.even(b.itself.norm, &x);
                    self.see(&b.itself, &y, seen);
                    add(&mut x, &self.gather(&b.itself, &y, seen));
                    if let Some(look) = &b.original {
                        let y = self.even(look.norm, &x);
                        add(&mut x, &self.gather(look, &y, original));
                    }
                    self.widen(b, &mut x);
                }
                let mut likely = self.times(&self.table, None, &self.even(say.norm, &x));
                likely.truncate(self.words.len());
                [0, 1, UNKNOWN].iter().for_each(|i| likely[*i] = f32::MIN);
                let most = likely.iter().fold(f32::MIN, |a, v| a.max(*v));
                let all = likely.iter().map(|v| (v - most).exp()).sum::<f32>().ln() + most;
                let mut top: Vec<(f32, usize, usize)> = vec![];
                for (id, v) in likely.iter().enumerate() {
                    if top.len() < BEAMS || *v - all + w.score > top[BEAMS - 1].0 {
                        top.push((*v - all + w.score, n, id));
                        top.sort_by(|a, b| b.0.total_cmp(&a.0));
                        top.truncate(BEAMS);
                    }
                }
                next.extend(top);
            }
            next.sort_by(|a, b| b.0.total_cmp(&a.0));
            next.truncate(BEAMS);
            let mut on = vec![];
            for (score, n, id) in next {
                let mut said = ways[n].said.clone();
                if id == END {
                    done.push((score / said.len() as f32, said));
                } else {
                    said.push(id);
                    on.push(Way { score, said, seen: ways[n].seen.clone() });
                }
            }
            ways = on;
            if done.len() >= BEAMS || ways.is_empty() {
                break;
            }
        }
        if done.is_empty() {
            done.extend(ways.into_iter().map(|w| (w.score, w.said)));
        }
        let best = done.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1).unwrap_or_default();
        let bytes: Vec<u8> = best.iter().skip(1).flat_map(|i| &self.file[self.words[*i].clone()]).copied().collect();
        Ok(String::from_utf8_lossy(&bytes).replace('▁', " ").trim().to_string())
    }
}

fn add(x: &mut [f32], y: &[f32]) {
    x.iter_mut().zip(y).for_each(|(x, y)| *x += y);
}

/// Signs the model knows by another shape.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '…' => out.push_str("..."),
            '\u{ff01}'..='\u{ff5e}' => out.push(char::from_u32(c as u32 - 0xfee0).unwrap_or(c)),
            '\u{200b}' | '\u{feff}' => {}
            c if c.is_control() || c.is_whitespace() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Languages written without spaces between words.
const DENSE: &[&str] = &["zh", "ja", "th", "km", "lo", "my"];

/// Lines that belong to one sentence, which is translated as a whole.
fn sentences(lines: &[(i64, i64, &str)]) -> Vec<Range<usize>> {
    let (mut out, mut from, mut size) = (vec![], 0, 0);
    for (i, l) in lines.iter().enumerate() {
        size += l.2.chars().count();
        let ends = l.2.trim_end().ends_with(['.', '!', '?', '。', '！', '？', '।', '؟', '…', ':']);
        let last = lines.get(i + 1).is_none_or(|n| ends || n.0 - l.1 > crate::model::FLICKS || size + n.2.chars().count() > 240);
        if last {
            out.push(from..i + 1);
            (from, size) = (i + 1, 0);
        }
    }
    out
}

/// Shares a translated sentence among lines that had `sizes`.
fn share(text: &str, sizes: &[usize], dense: bool) -> Vec<String> {
    if sizes.len() < 2 {
        return vec![text.to_string(); sizes.len()];
    }
    let words: Vec<String> = if dense { text.chars().map(String::from).collect() } else { text.split_whitespace().map(|w| format!("{w} ")).collect() };
    let all: usize = words.iter().map(|w| w.chars().count()).sum();
    let whole = sizes.iter().sum::<usize>().max(1);
    let (mut out, mut at, mut said, mut wanted) = (vec![], 0, 0, 0);
    for (i, size) in sizes.iter().enumerate() {
        wanted += size;
        let to = if i + 1 == sizes.len() { usize::MAX } else { all * wanted / whole };
        // Every line gets something as long as there is enough.
        let keep = sizes.len() - i - 1;
        let mut line = String::new();
        while at < words.len() && (line.is_empty() || (words.len() - at > keep && said + words[at].chars().count() / 2 < to)) {
            line += &words[at];
            said += words[at].chars().count();
            at += 1;
        }
        out.push(line.trim().to_string());
    }
    out
}

/// Translates captions given as start, end and text, in order.
pub fn captions(path: &Path, lines: &[(i64, i64, &str)], to: &str, stop: &AtomicBool, progress: &dyn Fn(f32)) -> Result<Vec<String>, String> {
    let model = Translator::open(path)?;
    let mut out = vec![];
    for r in sentences(lines) {
        progress(r.start as f32 / lines.len() as f32);
        let text = lines[r.clone()].iter().map(|l| l.2).collect::<Vec<_>>().join(" ");
        let sizes: Vec<usize> = lines[r].iter().map(|l| l.2.chars().count().max(1)).collect();
        out.extend(share(&model.translate(&text, to, stop)?, &sizes, DENSE.contains(&to)));
    }
    Ok(out)
}

/// What captions can be translated into. The model knows more, but too little of them.
pub const LANGUAGES: &[&str] = &[
    "ar", "bg", "bn", "ca", "cs", "da", "de", "el", "en", "es", "et", "fa", "fi", "fr", "he", "hi", "hr", "hu", "id", "it", "ja", "ko", "lt",
    "lv", "ml", "mr", "ms", "nl", "no", "pl", "pt", "ro", "ru", "sk", "sl", "sr", "sv", "sw", "ta", "tr", "uk", "ur", "vi", "zh",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_are_shared_out_over_their_lines() {
        let f = crate::model::FLICKS;
        let l = [(0, f, "We waited for"), (f, 2 * f, "the evening."), (2 * f, 3 * f, "Then"), (9 * f, 10 * f, "it came")];
        assert_eq!(sentences(&l), [0..2, 2..3, 3..4]);
        assert_eq!(sentences(&[]), []);
        assert_eq!(share("Esperamos la noche junto al mar", &[13, 12], false), ["Esperamos la", "noche junto al mar"]);
        assert_eq!(share("uno", &[5, 5, 5], false), ["uno", "", ""]);
        assert_eq!(share("a b c", &[50, 1, 1], false), ["a", "b", "c"]);
        assert_eq!(share("我们等到晚上", &[1, 1], true), ["我们等", "到晚上"]);
        assert_eq!(plain("Ａ…\n b"), "A...  b");
    }

    #[test]
    fn numbers_multiply_as_they_should() {
        let a: Vec<i16> = (0..70).map(|i| i * 29 - 1000).collect();
        let b: Vec<i8> = (0..70).map(|i| (i * 3 - 100) as i8).collect();
        assert_eq!(dot(&a, &b), a.iter().zip(&b).map(|(a, b)| *a as i32 * *b as i32).sum::<i32>());
        assert_eq!(dot(&[2047; INNER], &[127; INNER]), 2047 * 127 * INNER as i32);
    }

    #[test]
    fn damaged_files_are_refused() {
        let path = std::env::temp_dir().join(format!("clipcraft-translate-{}", crate::model::new_id()));
        let mut data = MAGIC.to_vec();
        for more in [&b""[..], &[255; 8], &[0; 4000]] {
            data.extend(more);
            std::fs::write(&path, &data).unwrap();
            assert!(Translator::open(&path).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }

    /// Needs the file: CC_TRANSLATION=path cargo test translate
    #[test]
    fn captions_are_translated() {
        let Ok(path) = std::env::var("CC_TRANSLATION") else { return };
        let m = Translator::open(Path::new(&path)).unwrap();
        assert!(LANGUAGES.iter().all(|l| m.languages.iter().any(|k| k == l)));
        let go = AtomicBool::new(false);
        let clock = std::time::Instant::now();
        assert_eq!(m.translate("I can't believe it's already over!", "es", &go).unwrap(), "¡No puedo creer que ya está acabado!");
        assert_eq!(m.translate("We waited for the evening, but the sea stayed empty.", "hi", &go).unwrap(), "हमने शाम तक इंतजार किया, लेकिन समुद्र खाली था।");
        eprintln!("{:?} for two", clock.elapsed());
        assert_eq!(m.translate("  ", "es", &go).unwrap(), "");
        assert!(m.translate("x", "xx", &go).is_err());
        assert_eq!(m.translate("Hello", "es", &AtomicBool::new(true)), Err(CANCELLED.into()));
        let f = crate::model::FLICKS;
        let l = [(0, f, "We waited for the evening, but"), (f, 2 * f, "the sea stayed empty."), (4 * f, 5 * f, "Thank you!")];
        let out = captions(Path::new(&path), &l, "fr", &go, &|_| {}).unwrap();
        eprintln!("{out:?}");
        assert!(out.len() == 3 && out.iter().all(|l| !l.is_empty()));
    }
}
