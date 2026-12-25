//! Measures the colours of a picture, for the charts that colour work goes by.

use serde::Serialize;

/// Steps of brightness, places across the picture, and steps of colour each way.
pub const LEVELS: usize = 64;
pub const ACROSS: usize = 128;
pub const HUES: usize = 64;

/// Every number is 0..=255, where 255 is the most frequent.
#[derive(Serialize)]
pub struct Scopes {
    /// How often each level of red, green and blue occurs, darkest first.
    pub levels: Vec<Vec<u8>>,
    /// How often each brightness occurs from left to right: rows from bright to dark.
    pub wave: Vec<u8>,
    /// How often each colour occurs: blueness to the right, redness up. Grey is the middle.
    pub hues: Vec<u8>,
}

/// `data` holds four bytes for each pixel.
pub fn measure(data: &[u8], width: u32, height: u32) -> Scopes {
    let (w, h) = (width as usize, height as usize);
    let mut levels = vec![vec![0u32; LEVELS]; 3];
    let mut wave = vec![0u32; ACROSS * LEVELS];
    let mut hues = vec![0u32; HUES * HUES];
    // Some hundred thousand pixels say as much as all of them.
    let step = ((w * h) as f64 / 120_000.0).sqrt().ceil().max(1.0) as usize;
    if w > 0 && data.len() >= w * h * 4 {
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let i = (y * w + x) * 4;
                let c = [data[i] as f32 / 255.0, data[i + 1] as f32 / 255.0, data[i + 2] as f32 / 255.0];
                for (l, v) in levels.iter_mut().zip(c) {
                    l[(v * (LEVELS - 1) as f32).round() as usize] += 1;
                }
                let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                let (blue, red) = ((c[2] - light) / 1.8556, (c[0] - light) / 1.5748);
                wave[(LEVELS - 1 - at(light, LEVELS)) * ACROSS + x * ACROSS / w] += 1;
                hues[(HUES - 1 - at(red + 0.5, HUES)) * HUES + at(blue + 0.5, HUES)] += 1;
            }
        }
    }
    Scopes { levels: even(levels), wave: bright(&wave), hues: bright(&hues) }
}

fn at(v: f32, n: usize) -> usize {
    ((v * (n - 1) as f32).round().max(0.0) as usize).min(n - 1)
}

/// All three colours share one scale. Large areas of pure black or white do not flatten the rest.
fn even(l: Vec<Vec<u32>>) -> Vec<Vec<u8>> {
    let inner = l.iter().flat_map(|c| &c[1..LEVELS - 1]).copied().max().unwrap_or(0);
    let most = if inner > 0 { inner } else { l.iter().flatten().copied().max().unwrap_or(0).max(1) };
    l.iter().map(|c| c.iter().map(|v| (*v as u64 * 255 / most as u64).min(255) as u8).collect()).collect()
}

/// Rare values stay visible beside frequent ones.
fn bright(v: &[u32]) -> Vec<u8> {
    let most = v.iter().copied().max().unwrap_or(0).max(1) as f32;
    v.iter().map(|x| ((*x as f32 / most).powf(0.35) * 255.0) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_measured_where_they_are() {
        // Left half black, right half red.
        let data: Vec<u8> = (0..200 * 100).flat_map(|i| if i % 200 < 100 { [0, 0, 0, 255] } else { [255, 0, 0, 255] }).collect();
        let s = measure(&data, 200, 100);
        assert!(s.levels[1][0] == 255 && s.levels[1][LEVELS - 1] == 0);
        assert!(s.levels[0][0] == 127 && s.levels[0][LEVELS - 1] == 127);
        let column = |x: usize| (0..LEVELS).find(|y| s.wave[y * ACROSS + x] > 0).unwrap();
        assert_eq!(column(10), LEVELS - 1, "black is at the bottom");
        assert_eq!(LEVELS - 1 - column(120), at(0.2126, LEVELS));
        let found: Vec<(usize, usize)> = (0..HUES * HUES).filter(|i| s.hues[*i] > 0).map(|i| (i % HUES, i / HUES)).collect();
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].1 <= 1 && found[0].0 < HUES / 2, "red is at the top, a little left");
        assert!(found[1].1.abs_diff(HUES / 2) <= 1 && found[1].0.abs_diff(HUES / 2) <= 1, "black has no colour");
        // Too little data must not be read past its end.
        assert!(measure(&data[..100], 200, 100).wave.iter().all(|v| *v == 0));
        measure(&[], 0, 0);
    }
}
