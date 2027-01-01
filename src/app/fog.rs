//! Smoke for the windows of the apps, made by the processor alone: a small field of
//! noise that is drawn large. Nothing of the graphics driver is loaded for it, and
//! it only moves while something in the window moves.
use rayon::prelude::*;

const N: usize = 256;
pub const W: usize = 200;
pub const H: usize = 126;

/// More threads than this do not paint any sooner, they only cost more.
pub const FEW: usize = 4;
/// The threads that paint. Few of them, with small stacks: each costs memory.
pub fn hands() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let n = std::thread::available_parallelism().map_or(2, |n| n.get());
        rayon::ThreadPoolBuilder::new()
            .num_threads((n / 2).clamp(1, FEW))
            .stack_size(256 << 10)
            .build()
            .expect("threads")
    })
}
/// So many rows are worth waking another thread for.
fn least(w: usize) -> usize {
    (300_000 / w.max(1)).max(2)
}
pub struct Fog {
    /// Noise that repeats, so that it can be moved without an end.
    grain: Vec<f32>,
    /// What is seen now, 0 to 1.
    pub field: Vec<f32>,
    pub time: f32,
}
fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}
pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn at(map: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (x0, y0) = (
        (fx as i32).rem_euclid(w as i32) as usize,
        (fy as i32).rem_euclid(h as i32) as usize,
    );
    let (x1, y1) = ((x0 + 1) % w, (y0 + 1) % h);
    let top = map[y0 * w + x0] + (map[y0 * w + x1] - map[y0 * w + x0]) * tx;
    let low = map[y1 * w + x0] + (map[y1 * w + x1] - map[y1 * w + x0]) * tx;
    top + (low - top) * ty
}
impl Fog {
    pub fn new(seed: f32) -> Self {
        let mut grain = vec![0f32; N * N];
        hands().install(|| {
            grain.par_chunks_mut(N).enumerate().for_each(|(y, row)| {
                for (x, out) in row.iter_mut().enumerate() {
                    let (mut sum, mut part, mut cells) = (0., 0.5, 4u32);
                    for octave in 0..5u32 {
                        let step = N as f32 / cells as f32;
                        let (u, v) = (x as f32 / step, y as f32 / step);
                        let (i, j) = (u as u32, v as u32);
                        let (tx, ty) = (smooth(0., 1., u.fract()), smooth(0., 1., v.fract()));
                        let one = |a: u32, b: u32| {
                            hash(
                                (i + a) % cells + octave * 977,
                                (j + b) % cells + octave * 613,
                            )
                        };
                        let top = one(0, 0) + (one(1, 0) - one(0, 0)) * tx;
                        let low = one(0, 1) + (one(1, 1) - one(0, 1)) * tx;
                        sum += part * (top + (low - top) * ty);
                        part *= 0.5;
                        cells *= 2;
                    }
                    *out = sum;
                }
            })
        });
        let mut fog = Self {
            grain,
            field: vec![0.; W * H],
            time: seed,
        };
        fog.blow(0.);
        fog
    }
    /// Time goes on, and the smoke with it.
    pub fn blow(&mut self, dt: f32) {
        self.time += dt;
        let (t, grain) = (self.time, &self.grain);
        let row = |(y, line): (usize, &mut [f32])| {
            let y = y as f32;
            for (x, out) in line.iter_mut().enumerate() {
                let x = x as f32;
                // Bent twice: that is what makes it curl instead of drift as clouds do.
                let a = at(grain, N, N, x * 0.55 + t * 2.1, y * 0.62 - t * 1.3) - 0.48;
                let b = at(
                    grain,
                    N,
                    N,
                    x * 0.5 - t * 1.7 + 91.,
                    y * 0.55 + 47. - t * 2.2,
                ) - 0.48;
                let (u, v) = (x * 0.82 + a * 118., y * 0.95 + b * 118. - t * 3.4);
                let c = at(grain, N, N, u + b * 60. + 17., v - a * 60.);
                // Thin bright sheets where it is folded, and much that is nearly empty.
                let fold = 1. - (c - 0.5).abs() * 7.;
                let veil = smooth(0.38, 0.72, c);
                *out = (veil * 0.62 + fold.max(0.) * 0.38 * veil.max(0.25)).clamp(0., 1.);
            }
        };
        hands().install(|| self.field.par_chunks_mut(W).enumerate().for_each(row));
    }
}
/// What lies under everything: a dark body, smoke in it, and the light of the hand.
/// `high` is where the heading ends, `side` where the list at the left does.
pub struct Body {
    pub hand: Option<[f32; 2]>,
    pub scale: f32,
    pub smoke: f32,
    pub side: f32,
}
/// Greys are few on a screen. A grain of half a step hides where one ends.
fn grain(x: usize, y: usize) -> f32 {
    const M: [u8; 64] = [
        0, 48, 12, 60, 3, 51, 15, 63, 32, 16, 44, 28, 35, 19, 47, 31, 8, 56, 4, 52, 11, 59, 7, 55,
        40, 24, 36, 20, 43, 27, 39, 23, 2, 50, 14, 62, 1, 49, 13, 61, 34, 18, 46, 30, 33, 17, 45,
        29, 10, 58, 6, 54, 9, 57, 5, 53, 42, 26, 38, 22, 41, 25, 37, 21,
    ];
    M[(y & 7) * 8 + (x & 7)] as f32 / 64.
}
pub fn body(out: &mut [u32], w: usize, h: usize, fog: &Fog, how: &Body) {
    let (kx, ky) = ((W - 1) as f32 / w as f32, (H - 1) as f32 / h as f32);
    let reach = 1. / (230. * how.scale).powi(2);
    // The columns are the same in every row.
    let across: Vec<(usize, f32)> = (0..w)
        .map(|x| {
            let u = (x as f32 + 0.5) * kx;
            (u as usize, u.fract())
        })
        .collect();
    let row = |(y, line): (usize, &mut [u32])| {
        let v = (y as f32 + 0.5) * ky;
        let (j, ty) = (v as usize, v.fract());
        let top = &fog.field[j * W..][..W];
        let low = &fog.field[(j + 1).min(H - 1) * W..][..W];
        // More of it at the top and at the bottom, where nothing has to be read.
        let part = y as f32 / h as f32;
        let edge = 0.42 + 0.58 * (1. - smooth(0., 0.24, part)) + 0.36 * smooth(0.78, 1., part);
        let away = how.hand.map(|[_, hy]| (y as f32 - hy).powi(2));
        for ((x, px), &(i, tx)) in line.iter_mut().enumerate().zip(&across) {
            let k = (i + 1).min(W - 1);
            let a = top[i] + (top[k] - top[i]) * tx;
            let b = low[i] + (low[k] - low[i]) * tx;
            let s = a + (b - a) * ty;
            let mut lit = edge * how.smoke;
            let mut glow = 0.;
            if let (Some([hx, _]), Some(dy)) = (how.hand, away) {
                let d = ((x as f32 - hx).powi(2) + dy) * reach;
                if d < 4. {
                    let near = (1. - d * 0.25).powi(2);
                    lit += near * 0.75 * how.smoke;
                    glow = near * 2.6;
                }
            }
            let ground = if (x as f32) < how.side { 13.5 } else { 10. };
            let grey = ground + glow + s * lit * 34. + grain(x, y);
            *px = 0xff00_0000 | (grey as u32 * 0x0001_0101);
        }
    };
    hands().install(|| {
        out.par_chunks_mut(w)
            .enumerate()
            .with_min_len(least(w))
            .for_each(row)
    });
}
/// A part of the picture gathers from smoke, or goes up in it. `t` goes from nothing,
/// 0, to all there, 1. `from` holds the finished picture. `bare`: nothing is behind it.
#[derive(Clone, Copy)]
pub struct Waft {
    pub area: [i32; 4],
    pub t: f32,
    pub scale: f32,
    pub bare: bool,
    pub gone: bool,
}
pub fn waft(out: &mut [u32], from: &[u32], w: usize, h: usize, fog: &Fog, how: Waft) {
    let [l, t, r, b] = how.area;
    let (l, r) = (l.clamp(0, w as i32) as usize, r.clamp(0, w as i32) as usize);
    let (t, b) = (t.clamp(0, h as i32) as usize, b.clamp(0, h as i32) as usize);
    if l >= r || t >= b {
        return;
    }
    let cell = 7.5 * how.scale;
    let reach = 46. * how.scale;
    let rise = if how.gone { -1. } else { 1. };
    let row = |(n, line): (usize, &mut [u32])| {
        let y = t + n;
        for (x, px) in line.iter_mut().enumerate().take(r).skip(l) {
            let (u, v) = (x as f32 / cell, y as f32 / cell);
            let s = at(&fog.field, W, H, u, v);
            // Where the smoke is thin the picture comes first. All of it is there at 1.
            let keep = smooth(0., 1., how.t * 1.62 - s * 0.62);
            let away = 1. - keep;
            let seen = if away < 0.004 {
                from[y * w + x]
            } else {
                let e = at(&fog.field, W, H, u + 1.4, v) - s;
                let f = at(&fog.field, W, H, u, v + 1.4) - s;
                // Along the curls, not towards them: it flows instead of shattering.
                let sx = x as f32 + f * away * reach * 5.;
                let sy = y as f32 + (away * 0.55 * rise - e * away * 5.) * reach;
                let sx = (sx.max(l as f32) as usize).min(r - 1);
                let sy = (sy.max(t as f32) as usize).min(b - 1);
                from[sy * w + sx]
            };
            let part = |shift: u32| (seen >> shift & 255) as f32 * keep;
            // Most of the smoke while it is half there.
            let thick = (keep * away * 4.).min(1.) * (0.22 + s * 0.78);
            let dens = thick * if how.bare { 0.5 } else { 0.2 };
            let light = 150. + 70. * s;
            let mix = |c: f32| (c * (1. - dens) + light * dens + 0.5).min(255.) as u32;
            let a = (part(24) * (1. - dens) + 255. * dens + 0.5).min(255.) as u32;
            let new = a << 24 | mix(part(16)) << 16 | mix(part(8)) << 8 | mix(part(0));
            *px = if how.bare {
                new
            } else {
                // The body stays, only what lies on it moves.
                0xff00_0000 | new
            };
        }
    };
    hands().install(|| {
        out[t * w..b * w]
            .par_chunks_mut(w)
            .enumerate()
            .with_min_len(least(w) / 2)
            .for_each(row)
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_has_gathered_is_the_picture_itself() {
        let fog = Fog::new(3.);
        let (w, h) = (120, 80);
        let from: Vec<u32> = (0..w * h).map(|i| 0xff00_0000 | i as u32).collect();
        let mut out = from.clone();
        let how = Waft {
            area: [0, 0, w as i32, h as i32],
            t: 1.,
            scale: 1.,
            bare: true,
            gone: false,
        };
        waft(&mut out, &from, w, h, &fog, how);
        assert_eq!(out, from);
        waft(&mut out, &from, w, h, &fog, Waft { t: 0., ..how });
        assert!(
            out.iter().all(|p| p >> 24 == 0),
            "nothing is there at first"
        );
    }
    #[test]
    fn the_smoke_has_light_and_dark() {
        let fog = Fog::new(1.);
        let mean = fog.field.iter().sum::<f32>() / fog.field.len() as f32;
        let most = fog.field.iter().cloned().fold(0., f32::max);
        assert!((0.08..0.6).contains(&mean) && most > 0.45, "{mean} {most}");
    }
}
