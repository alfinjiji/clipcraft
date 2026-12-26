//! Pictures that lean in space or are pinned by their corners. No I/O.

use crate::model::Props;

/// Three rows of three, for places written as (x, y, 1).
pub type Matrix = [[f64; 3]; 3];

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

fn inverse(m: &Matrix) -> Option<Matrix> {
    let minor = |r: usize, c: usize| {
        let (r1, r2, c1, c2) = ((r + 1) % 3, (r + 2) % 3, (c + 1) % 3, (c + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let det: f64 = (0..3).map(|c| m[0][c] * minor(0, c)).sum();
    (det.abs() > 1e-12 && det.is_finite()).then(|| std::array::from_fn(|r| std::array::from_fn(|c| minor(c, r) / det)))
}

/// Where a place goes, unless it is behind whoever looks.
pub fn put(m: &Matrix, (x, y): (f64, f64)) -> Option<(f64, f64)> {
    let v: [f64; 3] = std::array::from_fn(|r| m[r][0] * x + m[r][1] * y + m[r][2]);
    (v[2] > 1e-9).then(|| (v[0] / v[2], v[1] / v[2]))
}

/// Takes the corners of a square from -1 to 1, clockwise from the top left, to `q`.
fn square_to(q: &[[f32; 2]]) -> Option<Matrix> {
    let p: Vec<(f64, f64)> = q.iter().map(|p| (p[0] as f64, p[1] as f64)).collect();
    let [a, b, c, d] = p[..] else { return None };
    // From a square of 0 to 1; Heckbert's way.
    let (dx1, dx2, sx) = (b.0 - c.0, d.0 - c.0, a.0 - b.0 + c.0 - d.0);
    let (dy1, dy2, sy) = (b.1 - c.1, d.1 - c.1, a.1 - b.1 + c.1 - d.1);
    let det = dx1 * dy2 - dx2 * dy1;
    if det.abs() < 1e-9 {
        return None;
    }
    let (g, h) = ((sx * dy2 - dx2 * sy) / det, (dx1 * sy - sx * dy1) / det);
    let m = [[b.0 - a.0 + g * b.0, d.0 - a.0 + h * d.0, a.0], [b.1 - a.1 + g * b.1, d.1 - a.1 + h * d.1, a.1], [g, h, 1.0]];
    Some(times(&m, &[[0.5, 0.0, 0.5], [0.0, 0.5, 0.5], [0.0, 0.0, 1.0]]))
}

/// Whether four corners make a picture: going round one way without crossing or a dent.
pub fn can_pin(q: &[[f32; 2]]) -> bool {
    let turn = |i: usize| {
        let (a, b, c) = (q[i], q[(i + 1) % 4], q[(i + 2) % 4]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    q.len() == 4 && (0..4).all(|i| turn(i) > 1e-4) && square_to(q).is_some()
}

pub fn is_flat(p: &Props) -> bool {
    p.tilt_x == 0.0 && p.tilt_y == 0.0 && p.pin.is_empty()
}

/// From a place in the picture, -1 to 1 between its edges, to pixels from where its centre is
/// shown. `half` is half its size in pixels before it leans.
pub fn forward(p: &Props, half: (f32, f32)) -> Matrix {
    let (w, h) = (half.0 as f64, half.1 as f64);
    let pin = if p.pin.is_empty() { None } else { square_to(&p.pin) };
    let size = [[w, 0.0, 0.0], [0.0, h, 0.0], [0.0, 0.0, 1.0]];
    let mut m = pin.map_or(size, |pin| times(&size, &pin));
    if p.tilt_x != 0.0 || p.tilt_y != 0.0 {
        let ((sx, cx), (sy, cy)) = ((p.tilt_x as f64).to_radians().sin_cos(), (p.tilt_y as f64).to_radians().sin_cos());
        // Seen from as far as makes it look like a photo of a poster, whatever its size.
        let far = w.max(h) * 3.0;
        let lean = [[cx, 0.0, 0.0], [sx * sy, cy, 0.0], [sx * cy / far, -sy / far, 1.0]];
        m = times(&lean, &m);
    }
    let (sin, cos) = (p.rotation as f64).to_radians().sin_cos();
    times(&[[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]], &m)
}

/// Where on a canvas what is at a pixel now, with `now`, is with `then`: the same picture elsewhere.
/// Each is its place, size and turn, half its size and the pixel its centre is on.
pub fn moved(now: (&Props, (f32, f32), (f32, f32)), then: (&Props, (f32, f32), (f32, f32))) -> Option<Matrix> {
    let on = |(p, half, at): (&Props, (f32, f32), (f32, f32))| {
        times(&[[1.0, 0.0, at.0 as f64], [0.0, 1.0, at.1 as f64], [0.0, 0.0, 1.0]], &forward(p, half))
    };
    let m = times(&on(now), &inverse(&on(then))?);
    // The same place in all three, whatever they are multiplied by.
    let k = m[2][2];
    (k.abs() > 1e-9).then(|| m.map(|r| r.map(|v| v / k)))
}

/// From pixels to places in the picture, 0 to 1. The third number is above 0 in front.
pub fn back(p: &Props, half: (f32, f32)) -> Option<Matrix> {
    inverse(&forward(p, half)).map(|m| times(&[[0.5, 0.0, 0.5], [0.0, 0.5, 0.5], [0.0, 0.0, 1.0]], &m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_go_where_they_are_pinned_and_come_back() {
        let pin = vec![[-0.8, -1.1], [1.3, -0.7], [0.9, 0.8], [-1.2, 1.4]];
        let p = Props { pin: pin.clone(), rotation: 20.0, tilt_x: 35.0, tilt_y: -20.0, ..Default::default() };
        let (m, b) = (forward(&p, (300.0, 200.0)), back(&p, (300.0, 200.0)).unwrap());
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (0.3, 0.9), (0.0, 0.0)] {
            let q = put(&b, put(&m, (x, y)).unwrap()).unwrap();
            assert!((q.0 * 2.0 - 1.0 - x).abs() < 1e-9 && (q.1 * 2.0 - 1.0 - y).abs() < 1e-9);
        }
        let flat = forward(&Props { pin: pin.clone(), ..Default::default() }, (300.0, 200.0));
        for (q, c) in pin.iter().zip([(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]) {
            let at = put(&flat, c).unwrap();
            assert!((at.0 - q[0] as f64 * 300.0).abs() < 1e-4 && (at.1 - q[1] as f64 * 200.0).abs() < 1e-4);
        }
    }

    #[test]
    fn the_side_that_leans_away_is_smaller() {
        let p = Props { tilt_x: 50.0, ..Default::default() };
        let m = forward(&p, (100.0, 100.0));
        let at = |x, y| put(&m, (x, y)).unwrap();
        assert!(at(1.0, 1.0).1 < at(-1.0, 1.0).1 * 0.8 && at(1.0, 0.0).0 < 70.0);
        // Nothing disappears behind the viewer at the steepest.
        for (a, b) in [(80.0, 80.0), (-80.0, 80.0), (80.0, -80.0)] {
            let m = forward(&Props { tilt_x: a, tilt_y: b, ..Default::default() }, (400.0, 100.0));
            assert!([(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().all(|c| put(&m, *c).is_some()));
        }
    }

    #[test]
    fn crossed_or_dented_corners_are_refused() {
        assert!(can_pin(&[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]));
        assert!(!can_pin(&[[1.0, -1.0], [-1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]));
        assert!(!can_pin(&[[-1.0, -1.0], [1.0, -1.0], [-0.5, -0.5], [-1.0, 1.0]]));
        assert!(!can_pin(&[[0.0; 2]; 4]) && !can_pin(&[]));
    }
}
