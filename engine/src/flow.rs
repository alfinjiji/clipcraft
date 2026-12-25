//! Finds how everything moves from one frame of a video to the next, so that slow motion can
//! show the moments between them.

use crate::media::{Image, half};
use crate::study::{Grey, follow, levels};

/// The long side of the pictures compared, and the distance between places looked at.
const SIDE: usize = 320;
const CELL: usize = 11;

type Move = (f32, f32);

/// A coarse table of movements from `a` to `b`, in widths and heights of the picture: right,
/// left, down and up, as 16-bit floats. None if the two have little in common.
pub fn between(a: &Image, b: &Image) -> Option<Image> {
    if (a.width, a.height) != (b.width, b.height) || a.width.min(a.height) < 32 {
        return None;
    }
    let (la, lb) = (levels(Grey::small(a, SIDE)), levels(Grey::small(b, SIDE)));
    let (w, h) = (la[0].w, la[0].h);
    if w.min(h) < 16 {
        return None;
    }
    let (cols, rows) = ((w / CELL).max(2), (h / CELL).max(2));
    let place = |i: usize| ((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5);
    let at = |i: usize| (place(i).0 * w as f32 / cols as f32 - 0.5, place(i).1 * h as f32 / rows as f32 - 0.5);
    let seen: Vec<Option<Move>> = (0..cols * rows).map(|i| follow(&la, &lb, at(i))).collect();

    // How badly a movement explains what is around a place.
    let off = |(x, y): (f32, f32), m: Move| -> f32 {
        let mut sum = 0.0;
        for j in -3..=3 {
            for i in -3..=3 {
                let (px, py) = (x + i as f32 * 2.0, y + j as f32 * 2.0);
                sum += (la[0].at(px, py) - lb[0].at(px + m.0, py + m.1)).abs();
            }
        }
        sum / 49.0
    };
    let middle = |mut v: Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let all = (middle(seen.iter().flatten().map(|m| m.0).collect()), middle(seen.iter().flatten().map(|m| m.1).collect()));
    // Places without detail and mistaken ones take over what fits best from around them.
    let mut errors = 0.0;
    let mut best: Vec<Move> = vec![];
    for i in 0..cols * rows {
        let (x, y) = ((i % cols) as i32, (i / cols) as i32);
        let mut choice = ((0.0, 0.0), off(at(i), (0.0, 0.0)));
        let around = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)));
        let around = around.filter(|c| (0..cols as i32).contains(&c.0) && (0..rows as i32).contains(&c.1));
        for m in around.filter_map(|c| seen[c.1 as usize * cols + c.0 as usize]).chain([all]) {
            let e = off(at(i), m);
            // Standing still is likelier than a movement that explains hardly more.
            if e < choice.1 - 0.4 {
                choice = (m, e);
            }
        }
        errors += choice.1;
        best.push(choice.0);
    }
    // Another shot, or a flash.
    if errors / best.len() as f32 > 22.0 {
        return None;
    }
    let mut data = Vec::with_capacity(best.len() * 8);
    for i in 0..best.len() {
        let (x, y) = (i % cols, i / cols);
        let (mut mx, mut my, mut n) = (0.0, 0.0, 0.0);
        for (dx, dy, k) in [(0i32, 0i32, 4.0), (-1, 0, 1.0), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0)] {
            let (cx, cy) = (x as i32 + dx, y as i32 + dy);
            if (0..cols as i32).contains(&cx) && (0..rows as i32).contains(&cy) {
                let m = best[cy as usize * cols + cx as usize];
                (mx, my, n) = (mx + m.0 * k, my + m.1 * k, n + k);
            }
        }
        let (mx, my) = (mx / n / w as f32, my / n / h as f32);
        for v in [mx, -mx, my, -my] {
            data.extend(half(v.max(0.0)).to_le_bytes());
        }
    }
    let (cw, ch) = (cols as u32, rows as u32);
    Some(Image { deep: true, data, ..Image::new(cw, ch, 0, vec![0; cols * rows * 4]) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::whole;

    /// Soft blots, shifted by `dx`; the part right of `from` moves, the rest stands still.
    fn scene(dx: f32, from: f32) -> Image {
        let (w, h) = (320u32, 180u32);
        let light = |x: f32, y: f32| 128.0 + 50.0 * (x * 0.21).sin() * (y * 0.17).cos() + 40.0 * (x * 0.09 + y * 0.13).sin();
        let data = (0..w * h).flat_map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let v = light(if x >= from { x - dx } else { x }, y) as u8;
            [v, v, v, 255]
        });
        Image::new(w, h, 0, data.collect())
    }
    fn moved(f: &Image, x: usize, y: usize) -> f32 {
        let i = (y * f.width as usize + x) * 8;
        let v = |c: usize| whole(u16::from_le_bytes([f.data[i + c * 2], f.data[i + c * 2 + 1]]));
        (v(0) - v(1)) * 320.0
    }

    #[test]
    fn movement_is_found_where_it_is() {
        let f = between(&scene(0.0, 160.0), &scene(6.0, 160.0)).unwrap();
        let (w, h) = (f.width as usize, f.height as usize);
        for y in 1..h - 1 {
            assert!(moved(&f, 3, y).abs() < 1.0, "the still part moved by {}", moved(&f, 3, y));
            assert!((moved(&f, w - 5, y) - 6.0).abs() < 1.0, "found {}", moved(&f, w - 5, y));
        }
        let f = between(&scene(5.0, 0.0), &scene(0.0, 0.0)).unwrap();
        assert!((moved(&f, w / 2, h / 2) + 5.0).abs() < 0.7);
    }

    #[test]
    fn another_shot_is_not_a_movement() {
        let mut other = scene(0.0, 0.0);
        for (i, p) in other.data.chunks_exact_mut(4).enumerate() {
            let v = if (i / 4000) % 2 == 0 { 250 } else { 5 };
            p[..3].fill(v);
        }
        assert!(between(&scene(0.0, 0.0), &other).is_none());
        assert!(between(&scene(0.0, 0.0), &Image::new(40, 40, 0, vec![0; 6400])).is_none());
        for v in [0.0f32, 1.0, 0.5, 0.013, 2.06] {
            assert!((whole(half(v)) - v).abs() < 0.002);
        }
    }
}
