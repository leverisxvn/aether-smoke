//! The mark of Aether Smoke: an A of two strands of smoke that rise from a
//! point of light. Curves in a box of 64 units, for icons of every size.
//! Also compiled into the build script, which puts it into the programs.

type Point = [f32; 2];
const LEFT: [Point; 7] = [
    [8.5, 53.],
    [18.5, 50.],
    [23., 34.5],
    [28., 22.5],
    [31., 15.],
    [37., 9.],
    [43.5, 14.],
];
const RIGHT: [Point; 4] = [[55.5, 53.], [46.5, 50.5], [42.7, 39.5], [37.6, 26.5]];
/// Half the width of a strand at a few places along it.
const LEFT_WIDE: [Point; 4] = [[0., 0.3], [0.34, 3.7], [0.68, 4.2], [1., 0.3]];
const RIGHT_WIDE: [Point; 3] = [[0., 0.3], [0.52, 4.2], [1., 2.]];
const LIGHT: [f32; 3] = [31.8, 46., 3.7];
const STEPS: usize = 40;

fn along(wide: &[Point], t: f32) -> f32 {
    let i = wide.iter().rposition(|w| w[0] <= t).unwrap_or(0);
    let i = i.min(wide.len() - 2);
    let u = ((t - wide[i][0]) / (wide[i + 1][0] - wide[i][0])).clamp(0., 1.);
    let u = u * u * (3. - 2. * u);
    wide[i][1] + (wide[i + 1][1] - wide[i][1]) * u
}
fn strand(points: &[Point], wide: &[Point]) -> Vec<[f32; 3]> {
    let parts = (points.len() - 1) / 3;
    let at = |k: usize| {
        let (i, t) = (k / STEPS, (k % STEPS) as f32 / STEPS as f32);
        let (i, t) = if i == parts { (i - 1, 1.) } else { (i, t) };
        let p = &points[i * 3..i * 3 + 4];
        let s = 1. - t;
        let w = [s * s * s, 3. * s * s * t, 3. * s * t * t, t * t * t];
        let [x, y] = std::array::from_fn(|a| (0..4).map(|j| w[j] * p[j][a]).sum());
        [x, y, along(wide, (i as f32 + t) / parts as f32)]
    };
    (0..=parts * STEPS).map(at).collect()
}
/// Discs that make up the mark: middle and radius.
pub fn strands() -> [Vec<[f32; 3]>; 3] {
    [
        strand(&LEFT, &LEFT_WIDE),
        strand(&RIGHT, &RIGHT_WIDE),
        vec![LIGHT],
    ]
}
/// The icon, premultiplied, 0xAARRGGBB. Dark smoke on a white tile, or without
/// a tile white smoke alone.
pub fn icon(n: usize, tile: bool) -> Vec<u32> {
    let discs = strands().concat();
    let one = 64. / n as f32;
    // Inside a tile the mark is a little smaller, except where every pixel counts.
    let grow = match (tile, n) {
        (false, _) => 1.,
        (_, ..=24) => 0.94,
        _ => 1.04,
    };
    // Small pictures lose thin strands first.
    let bold = if n > 96 { 0. } else { 0.45 };
    let cover = |d: f32| (0.5 - d / one).clamp(0., 1.);
    (0..n * n)
        .map(|i| {
            let x = (i % n) as f32 * one + one * 0.5;
            let y = (i / n) as f32 * one + one * 0.5;
            let (u, v) = ((x - 32.) * grow + 32., (y - 31.) * grow + 31.);
            let d = discs
                .iter()
                .map(|[a, b, r]| (u - a).hypot(v - b) - r - bold)
                .fold(f32::MAX, f32::min)
                / grow;
            let (mut alpha, mut grey) = (cover(d), 0.98 - 0.16 * y / 64.);
            if tile {
                let ink = alpha;
                let far = |v: f32| (v - 32.).abs().powf(4.6);
                let edge = (far(x) + far(y)).powf(1. / 4.6) - 30.;
                alpha = cover(edge);
                let shine = cover((edge + 0.9).abs() - 0.6) * (1. - y / 64.) * 0.6;
                let body = 0.965 - 0.17 * y / 64.;
                grey = body + (1. - body) * shine;
                grey += (0.05 + 0.10 * y / 64. - grey) * ink;
            }
            let part = |v: f32| (v * alpha * 255. + 0.5) as u32;
            let g = part(grey);
            part(1.) << 24 | g << 16 | g << 8 | g
        })
        .collect()
}

/// What the marks of the apps are cut from.
enum Form {
    /// Left, top, right, bottom, and how round.
    Slab([f32; 4], f32),
    /// Through these points, half as thick as this.
    Line(&'static [Point], f32),
    /// Between these points, and round.
    Sail(&'static [Point], f32),
    Disc(Point, f32),
    Ring(Point, f32, f32),
}
impl Form {
    /// How far outside a point lies.
    fn far(&self, x: f32, y: f32) -> f32 {
        let part = |a: &Point, b: &Point| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy);
            let t = t.clamp(0., 1.);
            (x - a[0] - dx * t).hypot(y - a[1] - dy * t)
        };
        match self {
            Self::Slab([l, t, r, b], round) => {
                let dx = (l + round - x).max(x - r + round);
                let dy = (t + round - y).max(y - b + round);
                dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - round
            }
            Self::Line(points, half) => {
                let near = points.windows(2).map(|p| part(&p[0], &p[1]));
                near.fold(f32::MAX, f32::min) - half
            }
            Self::Sail(points, round) => {
                let (mut near, mut inside) = (f32::MAX, false);
                for (i, a) in points.iter().enumerate() {
                    let b = &points[(i + 1) % points.len()];
                    near = near.min(part(a, b));
                    let cross = (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0];
                    if (a[1] > y) != (b[1] > y) && x < cross {
                        inside = !inside;
                    }
                }
                if inside { -near - round } else { near - round }
            }
            Self::Disc([a, b], r) => (x - a).hypot(y - b) - r,
            Self::Ring([a, b], r, half) => ((x - a).hypot(y - b) - r).abs() - half,
        }
    }
}
const NIGHT: f32 = 0.12;
/// From the back to the front: a form and how bright it is.
fn marks(which: usize) -> Vec<(Form, f32)> {
    use Form::*;
    match which {
        // A folder.
        0 => vec![
            (Slab([14., 17., 31., 34.], 4.5), 0.6),
            (Slab([14., 21.5, 50., 44.], 5.), 0.6),
            (Slab([12., 26.2, 52., 50.], 6.5), NIGHT),
            (Slab([14., 28.2, 50., 47.5], 5.), 1.),
        ],
        // The pulse of the machine.
        1 => vec![(
            Line(
                &[
                    [12.5, 33.],
                    [22., 33.],
                    [27., 20.],
                    [35.5, 46.],
                    [40.5, 33.],
                    [51.5, 33.],
                ],
                2.1,
            ),
            1.,
        )],
        // A paper with writing on it.
        2 => vec![
            (Slab([18.5, 13., 45.5, 51.], 5.), 1.),
            (Line(&[[24.5, 23.], [39.5, 23.]], 1.35), NIGHT),
            (Line(&[[24.5, 31.5], [39.5, 31.5]], 1.35), NIGHT),
            (Line(&[[24.5, 40.], [33., 40.]], 1.35), NIGHT),
        ],
        // The sun over two mountains.
        3 => vec![
            (Disc([42.5, 20.5], 4.6), 1.),
            (Sail(&[[31., 45.5], [41.5, 31.], [50., 45.5]], 2.2), 0.6),
            (Sail(&[[13.5, 46.], [26., 24.5], [39.5, 46.]], 4.2), NIGHT),
            (Sail(&[[15., 45.5], [26., 26.], [37.5, 45.5]], 2.2), 1.),
        ],
        // An open book.
        4 => vec![
            (
                Sail(&[[15., 18.5], [29.2, 22.5], [29.2, 47.], [15., 43.]], 1.8),
                1.,
            ),
            (
                Sail(&[[49., 18.5], [34.8, 22.5], [34.8, 47.], [49., 43.]], 1.8),
                0.66,
            ),
        ],
        // What sets a film in motion.
        5 => vec![(Sail(&[[25.5, 20.], [25.5, 44.], [45.5, 32.]], 3.6), 1.)],
        // Plus, and what comes out.
        7 => vec![
            (Line(&[[32., 15.5], [32., 36.5]], 2.5), 1.),
            (Line(&[[21.5, 26.], [42.5, 26.]], 2.5), 1.),
            (Line(&[[21.5, 46.], [42.5, 46.]], 2.5), 0.66),
        ],
        // The eye that records.
        _ => vec![
            (Ring([32., 32.], 16.6, 1.7), 0.66),
            (Disc([32., 32.], 9.6), 1.),
        ],
    }
}
/// The icon of an app, as `icon` makes it: a white mark on a plate of dark ice.
pub fn app(which: usize, n: usize) -> Vec<u32> {
    let one = 64. / n as f32;
    let cover = |d: f32| (0.5 - d / one).clamp(0., 1.);
    let (marks, bold) = (marks(which), if n > 40 { 0. } else { 0.4 });
    (0..n * n)
        .map(|i| {
            let x = (i % n) as f32 * one + one * 0.5;
            let y = (i / n) as f32 * one + one * 0.5;
            let far = |v: f32| (v - 32.).abs().powf(4.6);
            let edge = (far(x) + far(y)).powf(1. / 4.6) - 30.;
            // Lit from above, with a little smoke in the ice.
            let glow = (-((x - 17.).powi(2) + (y - 7.).powi(2)) / 620.).exp() * 0.15;
            let rim = cover((edge + 0.9).abs() - 0.6) * (0.62 - 0.5 * y / 64.);
            let mut grey = 0.23 - 0.13 * y / 64. + glow;
            grey += (1. - grey) * rim;
            for (form, bright) in &marks {
                let more = if *bright > 0.5 { bold } else { 0. };
                let ink = cover(form.far(x, y) - more);
                // The ice behind shows where something is cut out of the mark.
                let v = if *bright > 0.5 {
                    bright - 0.15 * y / 64.
                } else {
                    *bright
                };
                grey += (v - grey) * ink;
            }
            let alpha = cover(edge);
            let part = |v: f32| (v * alpha * 255. + 0.5) as u32;
            let g = part(grey);
            part(1.) << 24 | g << 16 | g << 8 | g
        })
        .collect()
}
