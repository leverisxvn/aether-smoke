//! Vector product marks in native Direct2D paths, cached once per canvas.

#[allow(clippy::approx_constant)] // Exact SVG coordinates, not mathematical constants.
mod source {
    #[derive(Clone, Copy)]
    pub enum Op {
        M(f32, f32),
        L(f32, f32),
        C(f32, f32, f32, f32, f32, f32),
        Z,
    }
    use Op::*;
    include!("outlines.rs");
}
use source::*;
/// Not in the set of artwork: a plain arch stands for Antigravity.
const ARCH: &[Op] = &[
    Op::M(2.4, 20.6),
    Op::C(6.4, 16.5, 7.2, 3.4, 12., 3.4),
    Op::C(16.8, 3.4, 17.6, 16.5, 21.6, 20.6),
    Op::C(18.2, 21., 15.9, 13.2, 12., 13.2),
    Op::C(8.1, 13.2, 5.8, 21., 2.4, 20.6),
    Op::Z,
];
/// Coverage of a product mark in a square of n pixels: Codex, Claude,
/// Antigravity. One tone, for ink that takes the colour of the text beside it.
pub fn stencil(i: usize, n: usize) -> Vec<u8> {
    const FINE: usize = 8;
    let (mut from, mut edges) = ([0f32; 2], vec![]);
    let mut start = from;
    let mut line = |a: [f32; 2], b: [f32; 2]| {
        if a[1] != b[1] {
            edges.push(if a[1] < b[1] { [a, b] } else { [b, a] })
        }
    };
    for op in [CODEX1, CLAUDE0, ARCH][i.min(2)] {
        match *op {
            Op::M(x, y) => {
                from = [x, y];
                start = from;
            }
            Op::L(x, y) => {
                line(from, [x, y]);
                from = [x, y];
            }
            Op::C(a, b, c, d, x, y) => {
                let first = from;
                for k in 1..=10 {
                    let t = k as f32 / 10.;
                    let s = 1. - t;
                    let w = [s * s * s, 3. * s * s * t, 3. * s * t * t, t * t * t];
                    let to = [
                        w[0] * first[0] + w[1] * a + w[2] * c + w[3] * x,
                        w[0] * first[1] + w[1] * b + w[2] * d + w[3] * y,
                    ];
                    line(from, to);
                    from = to;
                }
            }
            Op::Z => line(from, start),
        }
    }
    // The knot of Codex is drawn for a tile and leaves room around itself.
    let grow = [n as f32 / 17., n as f32 / 24., n as f32 / 24.][i.min(2)];
    let place = |v: f32| (v - 12.) * grow + n as f32 * 0.5;
    let mut sum = vec![0f32; n * n];
    for y in 0..n * FINE {
        let at = (y as f32 + 0.5) / FINE as f32;
        let mut cuts: Vec<f32> = edges
            .iter()
            .filter(|[a, b]| place(a[1]) <= at && place(b[1]) > at)
            .map(|[a, b]| {
                let t = (at - place(a[1])) / (place(b[1]) - place(a[1]));
                place(a[0]) + (place(b[0]) - place(a[0])) * t
            })
            .collect();
        cuts.sort_unstable_by(f32::total_cmp);
        for pair in cuts.as_chunks::<2>().0 {
            let row = &mut sum[y / FINE * n..][..n];
            let (l, r) = (pair[0].clamp(0., n as f32), pair[1].clamp(0., n as f32));
            for (x, c) in row.iter_mut().enumerate().skip(l as usize) {
                let part = r.min(x as f32 + 1.) - l.max(x as f32);
                if part <= 0. {
                    break;
                }
                *c += part / FINE as f32;
            }
        }
    }
    sum.iter()
        .map(|v| (v * 255. + 0.5).min(255.) as u8)
        .collect()
}
