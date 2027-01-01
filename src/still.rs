//! The wallpaper without a GPU: the same composition, once, at the resolution
//! of the screen. One byte per pixel, the colours of the scene come from its
//! palette, so that a still desktop costs one picture and nothing more.
use super::{material, turbulence};
use rayon::prelude::*;
use windows::Win32::Graphics::Gdi::RGBQUAD;

/// Coarse grid of the cold smoke, in screen pixels.
const CELL: usize = 4;
/// Height of the pool in layout units, as on the live desktop.
const POOL: f32 = super::vapor_ui::FLOOR;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn hash(x: usize, y: usize) -> f32 {
    let n = (x as f32 * 0.067_110_56 + y as f32 * 0.005_837_15).fract();
    (52.982_918 * n).fract() - 0.5
}
struct Light {
    at: [f32; 2],
    r: f32,
    /// Direction of the lit side, -1 for a full disc and -2 for a hole.
    angle: f32,
    /// Width of the screen in heights, height in pixels.
    wide: f32,
    high: f32,
}
impl Light {
    /// Spread light and the light itself, as in `glow` and `source`.
    fn sample(&self, u: f32, v: f32) -> [f32; 2] {
        let (x, y) = ((u - self.at[0]) * self.wide, v - self.at[1]);
        if self.angle < -1.5 {
            return self.pit(x / self.r, y / self.r);
        }
        let r = x.hypot(y);
        let d = r - self.r;
        let disc = self.angle < 0.;
        let lit = if disc {
            0.8 - 0.72 * smooth(-0.55, 1., y / self.r)
        } else {
            let (s, c) = self.angle.sin_cos();
            (((x * c - y * s) / r.max(1e-4)) * 0.5 + 0.5)
                .clamp(0., 1.)
                .powf(2.4 + 34. * self.r * self.r)
        };
        let a = if disc { d.max(0.) } else { d.abs() };
        let shade = if d < 0. && !disc {
            0.16 * (d / 0.10).exp()
        } else {
            1.
        };
        let glow = 0.150 * (-a / 0.018).exp()
            + 0.075 * (-a / 0.070).exp()
            + 0.026 * (-a / 0.21).exp()
            + 0.007 * (-a / 0.62).exp();
        let sharp = if disc {
            let low = (y / self.r * 0.5 + 0.5).clamp(0., 1.);
            (0.5 - d * self.high).clamp(0., 1.)
                * 0.95
                * (1. - 0.45 * low)
                * (1. - smooth(0.06, 0.80, low))
        } else {
            let e = d.max(0.);
            lit * (0.5 + d * self.high / 1.4).clamp(0., 1.)
                * (1.60 * (-e / 0.0022).exp() + 0.30 * (-e / 0.0090).exp())
        };
        [glow * shade * lit, sharp]
    }
    /// The hole with its disc of hot gas, in radii of the shadow, as in `pit`.
    fn pit(&self, x: f32, y: f32) -> [f32; 2] {
        let (x, y) = (x * 0.982 - y * 0.191, x * 0.191 + y * 0.982);
        let r = x.hypot(y);
        let gas = |rho: f32, side: f32| {
            let rings = 0.72 + 0.20 * (rho * 9.).sin() + 0.16 * (rho * 23. + 1.).sin();
            let room = smooth(1.42, 1.80, rho) * smooth(5.6, 2.2, rho);
            rings * rings * room * (-(rho - 1.7) * 0.52).exp() * 1.35 * (1. - 0.30 * side).powi(3)
        };
        let dy = y / 0.115;
        let rho = x.hypot(dy);
        let front = smooth(0.02, 0.16, y);
        let mut hot = gas(rho, x / rho.max(0.1)) * mix(smooth(1.02, 1.12, r), 1., front);
        let up = -y / r.max(0.1);
        let over = smooth(-0.10, 0.55, up) * smooth(1.05, 1.15, r);
        hot += gas(1.62 + (r - 1.12) * 3., x / r.max(0.1)) * over * (1. - 0.7 * hot.min(1.));
        let glow = 0.30 * (0.05 * (-(r - 1.).max(0.) * 0.55).exp()) * smooth(0.90, 1.10, r);
        let ring = (-(r - 1.045).abs() / 0.014).exp() * (1. - 0.85 * front * smooth(0.46, 0.24, y));
        [glow, hot * 0.86 + ring * (0.72 - 0.30 * x / r.max(0.1))]
    }
    /// What the shadow leaves of the room behind it.
    fn night(&self, u: f32, v: f32) -> f32 {
        if self.angle >= -1.5 {
            return 1.;
        }
        let far = ((u - self.at[0]) * self.wide).hypot(v - self.at[1]);
        smooth(0.93, 1.08, far / self.r)
    }
    fn lamp(&self) -> [f32; 2] {
        if self.angle < 0. {
            return self.at;
        }
        let (s, c) = self.angle.sin_cos();
        [self.at[0] + self.r * c / self.wide, self.at[1] - self.r * s]
    }
}
/// Round heads and sharp creases, as in the shader. Coarse, then complete.
fn billow(x: f32, y: f32, z: f32) -> [f32; 2] {
    let puff = |n: f32| 0.30 - n.abs() * 1.55;
    let turn = |x: f32, y: f32| (0.8 * x - 0.6 * y, 0.6 * x + 0.8 * y);
    let a = turbulence(x, y, z);
    let (u, v) = turn(x, y);
    let (u, v) = (u * 2.1 + a * 1.25, v * 2.1 + a * 1.25);
    let b = puff(turbulence(u, v, z * 1.7 + 7.));
    let (s, t) = turn(u, v);
    let c = puff(turbulence(
        s * 2.2 + b * 1.1,
        t * 2.2 + b * 1.1,
        z * 2.6 + 3.,
    ));
    let big = a * 1.10 - b * 0.85;
    [big, big - c * 0.46]
}
/// How much of the picture the smoke hides here, and how bright it is.
/// Both in layout units, `up` from the bottom of the screen.
fn chill(x: f32, up: f32, side: f32) -> [f32; 2] {
    let deep = POOL * (0.86 + 0.46 * side * side);
    let (mut light, mut cover) = (0., 0.);
    for i in 0..4 {
        let z = i as f32 / 3.;
        let h = up / (deep * mix(1.22, 0.46, z));
        if h > 1.9 {
            continue;
        }
        let size = mix(1.30, 0.74, z);
        let w = [
            x * 0.0034 * size + i as f32 * 13.7 + 4.,
            -up * 0.0082 * size + i as f32 * 5.1,
        ];
        let s = i as f32 * 2.3 + 0.8;
        let [big, n] = billow(w[0], w[1], s);
        let d = ((1.02 - h + n * 0.98) / 1.02).clamp(0., 1.);
        if d == 0. {
            continue;
        }
        let shade = big - billow(w[0] + 0.05, w[1] - 0.17, s)[0];
        let sun =
            (0.34 + 1.25 * shade + 0.62 * n).clamp(0., 1.) * smooth(-0.35, 0.95, h + big * 0.3);
        let a = d * d * (3. - 2. * d) * mix(0.42, 0.74, z);
        let c = (sun * sun * 1.15 + 1.2 * d * (1. - d) * sun).clamp(0., 1.) * mix(0.72, 1.12, z);
        light = light * (1. - a) + c * a;
        cover = 1. - (1. - cover) * (1. - a);
    }
    let thin = (1. - up / (POOL * 2.7)).clamp(0., 1.);
    let breath = 0.26 * thin * thin * thin;
    light += 0.30 * breath * (1. - cover);
    [1. - (1. - cover) * (1. - breath), light]
}
/// Bytes from one row to the next. Windows wants them in fours.
pub(super) fn pitch(w: usize) -> usize {
    w.next_multiple_of(4)
}
/// Brightness of every pixel of the desktop.
pub(super) fn paint(w: usize, h: usize, scale: f32, preset: u8, off: [f32; 2]) -> Vec<u8> {
    let rows = material::SCENES[preset.min(4) as usize];
    let light = Light {
        at: [rows[0][1] + off[0], rows[1][1] + off[1]],
        r: rows[2][1],
        angle: rows[3][1],
        wide: w as f32 / h as f32,
        high: h as f32,
    };
    let from = light.lamp();
    let (cols, lines) = (w / CELL + 2, h / CELL + 2);
    let mut out = vec![0; pitch(w) * h];
    material::workers().install(|| {
        let fog: Vec<[f32; 2]> = (0..cols * lines)
            .into_par_iter()
            .map(|i| {
                let (x, y) = ((i % cols * CELL) as f32, (i / cols * CELL) as f32);
                let up = (h as f32 - y) / scale;
                if up > POOL * 2.7 {
                    return [0.; 2];
                }
                let [a, l] = chill(x / scale, up, (x / w as f32 - 0.5).abs() * 2.);
                let dx = (x / w as f32 - from[0]) * light.wide;
                let dy = (y / h as f32 - from[1]) * 0.72;
                let reach = (-(dx * dx + dy * dy) * 1.25).exp();
                [a, l * (0.17 + 1.08 * reach) + a * (0.012 + 0.022 * reach)]
            })
            .collect();
        out.par_chunks_exact_mut(pitch(w))
            .enumerate()
            .for_each(|(y, row)| {
                let v = (y as f32 + 0.5) / h as f32;
                let (j, q) = (y / CELL, (y % CELL) as f32 / CELL as f32);
                let room = rows[0][0] * rows[0][0] * (0.34 + 0.90 * v * v);
                for (x, c) in row[..w].iter_mut().enumerate() {
                    let [glow, sharp] = light.sample((x as f32 + 0.5) / w as f32, v);
                    let (i, p) = (x / CELL, (x % CELL) as f32 / CELL as f32);
                    let at = |k: usize| {
                        let part = |i: usize, j: usize| fog[j * cols + i][k];
                        mix(
                            mix(part(i, j), part(i + 1, j), p),
                            mix(part(i, j + 1), part(i + 1, j + 1), p),
                            q,
                        )
                    };
                    let night = light.night((x as f32 + 0.5) / w as f32, v);
                    let sum = (room * night + glow + sharp) * (1. - at(0)) + at(1);
                    *c = (sum.sqrt() * 255. + hash(x, y) + 0.5).clamp(0., 255.) as u8;
                }
            });
    });
    out
}
/// The picture holds brightness and nothing else.
pub(super) fn palette() -> [RGBQUAD; 256] {
    std::array::from_fn(|i| RGBQUAD {
        rgbRed: i as u8,
        rgbGreen: i as u8,
        rgbBlue: i as u8,
        rgbReserved: 0,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_still_desktop_has_its_light_and_its_smoke_at_every_size() {
        for (w, h) in [(1366, 768), (1920, 1200), (1080, 1920)] {
            for preset in 0..5 {
                let out = paint(w, h, 1.25, preset, [0.; 2]);
                let p = pitch(w);
                assert_eq!(out.len(), p * h);
                // Dark room, one light that is nearly white, smoke on the floor.
                assert!(out[..w].iter().all(|v| *v < 70), "{preset}");
                assert!(out.iter().any(|v| *v > 200), "{w}x{h} {preset}");
                let floor: u32 = out[p * (h - 40)..p * (h - 39)]
                    .iter()
                    .map(|v| *v as u32)
                    .sum();
                assert!(floor / w as u32 > 45, "{preset} {}", floor / w as u32);
            }
        }
    }
}
