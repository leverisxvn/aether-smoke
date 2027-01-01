//! Windows that leave as smoke, and places where windows are about to be.
//!
//! What a window shows is torn off in shreds. Each shred is dye in the air from then
//! on: the wind of the room and the draught of the strip carry it, and nothing is
//! moved, scaled or cut. All windows share one field and one picture, so that a whole
//! session costs hardly more than one of them.
use super::*;
use windows::Foundation::Numerics::Matrix3x2;

/// One that goes, with what it shows, or one that comes, with its icon.
pub struct Ghost {
    /// In desktop pixels: left, top, right, bottom.
    pub area: [f32; 4],
    /// Premultiplied. A window that will not be looked at is plain smoke.
    pub face: Option<(Vec<u32>, (u32, u32))>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// It is torn off, and drawn into the mouth.
    Out,
    /// Smoke has gathered there and waits for its window.
    In,
    /// The window is there. What stood for it drifts away.
    Off,
}
struct Spirit {
    area: [f32; 4],
    view: ViewRef,
    way: Way,
    /// How much of it is torn off, in the last frame and now.
    torn: [f32; 2],
    wait: f32,
    seed: f32,
    /// Its place in the list that it came with. What has left has none.
    slot: Option<usize>,
    /// The one that is meant, and how much of that is to be seen.
    chosen: bool,
    lit: f32,
}
impl Spirit {
    fn new(g: Ghost, pipe: &Pipeline, out: bool, i: usize) -> Result<Self> {
        let view = match &g.face {
            Some((pixels, size)) => pipe.picture(pixels, *size)?,
            None => None,
        };
        Ok(Self {
            area: g.area,
            view,
            way: if out { Way::Out } else { Way::In },
            torn: [if out { 0. } else { 1. }; 2],
            wait: if out { 0.07 } else { 0.16 } + PACE * i as f32,
            seed: condensate::roll(),
            slot: Some(i),
            chosen: false,
            lit: 0.,
        })
    }
    /// Moves on. True while it does.
    fn step(&mut self, dt: f32) -> bool {
        self.torn[0] = self.torn[1];
        self.lit += (self.chosen as u8 as f32 - self.lit) * (1. - (-dt * 13.).exp());
        self.wait -= dt;
        if self.wait > 0. {
            return true;
        }
        let (to, pace) = match self.way {
            Way::Out => (1., 1. / 0.72),
            Way::In => (0., 1. / 0.36),
            Way::Off => (1., 1. / 0.46),
        };
        let now = self.torn[1];
        self.torn[1] = if now < to {
            (now + dt * pace).min(to)
        } else {
            (now - dt * pace).max(to)
        };
        self.torn[1] != to
    }
    fn there(&self) -> bool {
        self.torn[1] < 1.
    }
}
/// How long smoke is left in the air after the last of it was torn off.
const LINGER: f32 = 1.15;
/// Nobody waits for a window for longer than this.
const PATIENCE: f32 = 6.;
/// One follows the other by so many seconds.
const PACE: f32 = 0.075;
/// Cold smoke that covers a screen while the windows on it change their places.
struct Veil {
    up: bool,
    /// How far it has come, from 0 to 1.
    risen: f32,
    /// Where the strip begins, which it does not cover.
    floor: f32,
    hand: [f32; 2],
}
impl Veil {
    fn step(&mut self, dt: f32) -> bool {
        let to = self.up as u8 as f32;
        let by = dt / if self.up { 0.44 } else { 0.62 };
        self.risen += (to - self.risen).clamp(-by, by);
        // It rolls as long as it is there.
        self.up || self.risen > 0.
    }
}
/// Where it is seen. A picture of it in a test has none of that.
struct Stage {
    target: IDCompositionTarget,
    _root: IDCompositionVisual,
    field: IDCompositionSurface,
    /// It lies right below this window, not above everything.
    below: Option<HWND>,
    /// Last, because the others let go of it first.
    cloud: Cloud,
}
impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            let _ = self.target.SetRoot(None);
        }
    }
}
pub(super) struct Flight {
    stage: Option<Stage>,
    size: (u32, u32),
    /// The part of the desktop that it covers: corner and size.
    area: Row,
    dye: [Texture; 2],
    now: usize,
    list: Vec<Spirit>,
    mouth: [f32; 2],
    inward: bool,
    age: f32,
    /// Seconds since the last of it was torn off.
    calm: f32,
    shown: bool,
    veil: Option<Veil>,
}
type Row = [f32; 4];
impl Flight {
    pub fn bare(
        pipe: &Pipeline,
        area: Row,
        ghosts: Vec<Ghost>,
        mouth: [f32; 2],
        out: bool,
    ) -> Result<Self> {
        let (w, h) = (area[2], area[3]);
        ensure!(
            w >= 8. && h >= 8. && !ghosts.is_empty(),
            "nothing to blow away"
        );
        // Smoke is soft. Only what has not been torn off yet could tell, and it goes
        // out of focus first.
        let small = pipe.name.contains("Intel");
        let [most, air] = if small {
            [1.0e6, 0.32e6]
        } else {
            [2.6e6, 0.58e6]
        };
        let k = (w * h / most).sqrt().max(1.);
        let size = ((w / k).ceil() as u32, (h / k).ceil() as u32);
        let grid = {
            let k = (w * h / air).sqrt().max(1.);
            ((w / k) as u32, (h / k) as u32)
        };
        let dye = || Texture::canvas(&pipe.dev, grid, DXGI_FORMAT_R16G16B16A16_FLOAT);
        let list = ghosts.into_iter().enumerate();
        let list = list.map(|(i, g)| Spirit::new(g, pipe, out, i));
        let list = list.collect::<Result<Vec<_>>>()?;
        Ok(Self {
            stage: None,
            size,
            area,
            dye: [dye()?, dye()?],
            now: 0,
            list,
            mouth,
            inward: out,
            age: 0.,
            calm: 0.,
            shown: false,
            veil: None,
        })
    }
    /// `on`: that part of the desktop on the screen.
    pub fn open(
        pipe: &Pipeline,
        comp: &IDCompositionDevice,
        on: RECT,
        area: Row,
        ghosts: Vec<Ghost>,
        mouth: [f32; 2],
        out: bool,
    ) -> Result<Self> {
        let mut this = Self::bare(pipe, area, ghosts, mouth, out)?;
        let ([_, _, w, h], size) = (area, this.size);
        let cloud = Cloud::over(on)?;
        unsafe {
            let target = comp.CreateTargetForHwnd(cloud.0, true)?;
            let root = comp.CreateVisual()?;
            let picture = comp.CreateVisual()?;
            let field = comp.CreateSurface(
                size.0,
                size.1,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            picture.SetContent(&field)?;
            picture.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            picture.SetTransform2(&Matrix3x2 {
                M11: w / size.0 as f32,
                M22: h / size.1 as f32,
                ..Default::default()
            })?;
            stack(&root, &picture)?;
            target.SetRoot(&root)?;
            this.stage = Some(Stage {
                target,
                _root: root,
                field,
                below: None,
                cloud,
            });
        }
        Ok(this)
    }
    /// The window that belongs there has come.
    pub fn land(&mut self, i: usize) {
        let here = |s: &&mut Spirit| s.slot == Some(i) && s.way == Way::In;
        if let Some(s) = self.list.iter_mut().find(here) {
            // What has hardly begun to gather need not finish.
            (s.way, s.wait) = (Way::Off, s.wait.max(0.) * 0.3);
        }
        if let Some(v) = &mut self.veil {
            v.up = false;
        }
    }
    pub fn land_all(&mut self) {
        let most = self.list.iter().filter_map(|s| s.slot).max();
        (0..=most.unwrap_or(0)).for_each(|i| self.land(i));
    }
    /// All of the screen goes under cold smoke down to `floor`. `below`: this window is
    /// in somebody's hand, and stays above that.
    pub fn cover(&mut self, floor: f32, hand: [f32; 2], below: Option<HWND>) {
        self.veil = Some(Veil {
            up: true,
            risen: 0.,
            floor,
            hand,
        });
        for (i, s) in self.list.iter_mut().enumerate() {
            s.wait = 0.20 + 0.045 * i as f32;
        }
        if let Some(stage) = &mut self.stage {
            stage.below = below;
        }
    }
    pub fn covers(&self) -> bool {
        self.veil.as_ref().is_some_and(|v| v.up)
    }
    /// The places are other ones, or others will be in them. What stays the same does.
    pub fn shape(&mut self, pipe: &Pipeline, ghosts: Vec<Ghost>) -> Result<()> {
        let near = |a: &Row, b: &Row| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2.);
        for s in &mut self.list {
            s.slot = None;
        }
        let mut fresh = vec![];
        for (i, g) in ghosts.into_iter().enumerate() {
            let same =
                |s: &&mut Spirit| s.way == Way::In && s.slot.is_none() && near(&s.area, &g.area);
            let old = self.list.iter_mut().find(same);
            let mut next = Spirit::new(g, pipe, false, i)?;
            match old {
                Some(s) => (s.view, s.slot) = (next.view, next.slot),
                None => {
                    next.wait = 0.05 + 0.03 * i as f32;
                    fresh.push(next)
                }
            }
        }
        for s in self.list.iter_mut().filter(|s| s.slot.is_none()) {
            if s.way == Way::In {
                (s.way, s.wait) = (Way::Off, 0.);
            }
            s.chosen = false;
        }
        self.list.retain(|s| s.slot.is_some() || s.there());
        if !fresh.is_empty() {
            // New threads of smoke are sent to them.
            self.age = self.age.min(0.42);
            self.list.extend(fresh);
        }
        // A hand that sweeps along the strip leaves only the last ones behind.
        let gone = self.list.len().saturating_sub(18);
        self.list.drain(..gone);
        Ok(())
    }
    pub fn point(&mut self, hand: [f32; 2], chosen: Option<usize>) {
        if let Some(v) = &mut self.veil {
            v.hand = hand;
        }
        for s in &mut self.list {
            s.chosen = chosen.is_some() && s.slot == chosen;
        }
    }
    /// The window was let go of over its place. What it shows is torn off and goes there.
    pub fn take_in(&mut self, pipe: &Pipeline, ghost: Option<Ghost>, to: [f32; 2]) -> Result<()> {
        if let Some(stage) = &mut self.stage {
            stage.below = None;
            stage.cloud.rise();
        }
        if let Some(ghost) = ghost {
            let mut s = Spirit::new(ghost, pipe, true, 0)?;
            (s.slot, s.wait) = (None, 0.);
            self.list.push(s);
            (self.mouth, self.inward, self.age) = (to, true, 0.);
        }
        Ok(())
    }
    /// Something can be seen to move.
    pub fn moves(&self) -> bool {
        self.calm < LINGER
    }
    pub fn over(&self) -> bool {
        !self.moves() && !self.list.iter().any(Spirit::there)
    }
    /// How hard the strip draws, or pushes.
    fn pull(&self) -> f32 {
        let ease = |a: f32, b: f32, x: f32| {
            let k = ((x - a) / (b - a)).clamp(0., 1.);
            k * k * (3. - 2. * k)
        };
        if self.inward {
            ease(0.10, 0.62, self.age)
        } else {
            -(1. - ease(0.55, 1.15, self.age))
        }
    }
    pub fn step(&mut self, dt: f32) {
        let dt = dt.min(0.05);
        self.age += dt;
        let mut busy = false;
        for s in &mut self.list {
            busy |= s.step(dt);
        }
        if let Some(v) = &mut self.veil {
            busy |= v.step(dt);
        }
        if self.age > PATIENCE && !self.covers() {
            self.land_all();
        }
        self.calm = if busy { 0. } else { self.calm + dt };
    }
    fn rows(&self, s: &Spirit, size: (u32, u32), at: POINT) -> [Row; condensate::ITEM] {
        let [w, h] = [size.0 as f32, size.1 as f32];
        let [l, t, r, b] = s.area;
        // The picture of the desktop to the target.
        let k = [w / self.area[2], h / self.area[3]];
        let mut item = [[0.; 4]; condensate::ITEM];
        item[0] = [
            ((l - self.area[0]) * k[0]).floor() - 1.,
            ((t - self.area[1]) * k[1]).floor() - 1.,
            (r - l) * k[0] + 3.,
            (b - t) * k[1] + 3.,
        ];
        item[1] = [at.x as f32, at.y as f32, w, h];
        item[2] = [(l + r) * 0.5, (t + b) * 0.5, (r - l) * 0.5, (b - t) * 0.5];
        let plain = s.way != Way::Out || s.view.is_none();
        let icon = plain && s.view.is_some();
        item[3] = [s.lit, s.torn[0], s.torn[1], 1.];
        let come = (s.way == Way::In) as u8 as f32;
        item[4] = [plain as u8 as f32, icon as u8 as f32, s.seed, come];
        let hand = self.veil.as_ref().map_or([0.; 2], |v| v.hand);
        item[6] = [self.mouth[0], self.mouth[1], hand[0], hand[1]];
        item[7] = self.area;
        item
    }
    /// The air moves on by `dt`, and takes what has been torn off.
    pub fn blow(&mut self, pipe: &Pipeline, dt: f32) -> Result<()> {
        let dt = dt.min(0.05);
        let grid = (self.dye[0].desc.Width, self.dye[0].desc.Height);
        let left = (1. - self.calm / LINGER).clamp(0., 1.);
        let mut item = [[0.; 4]; condensate::ITEM];
        item[1] = [0., 0., grid.0 as f32, grid.1 as f32];
        let coming = self.list.iter().filter(|s| s.way != Way::Off);
        for (i, s) in coming.take(6).enumerate() {
            let [l, t, r, b] = s.area;
            let row = &mut item[[0, 2, 5][i / 2]];
            row[i % 2 * 2..][..2].copy_from_slice(&[(l + r) * 0.5, (t + b) * 0.5]);
        }
        // It thins out by itself, and all of it is gone in the end.
        let thin = 0.30 + 5.5 * (1. - left).powi(2);
        let gush = if self.inward {
            0.
        } else {
            (1. - self.age / 1.05).clamp(0., 1.)
        };
        item[3] = [thin, gush, 0., 0.];
        item[4] = [0., 0., self.list.first().map_or(0., |s| s.seed), 0.];
        item[6] = [self.mouth[0], self.mouth[1], self.pull(), dt];
        item[7] = self.area;
        pipe.drift(&item, &self.dye[self.now], &self.dye[1 - self.now]);
        self.now = 1 - self.now;
        let torn = self.list.iter().filter(|s| s.torn[1] > s.torn[0]);
        let shreds: Vec<_> = torn
            .map(|s| (s.view.clone(), self.rows(s, grid, POINT::default())))
            .collect();
        if !shreds.is_empty() {
            pipe.shed(&self.dye[self.now], grid, &shreds)?;
        }
        Ok(())
    }
    pub fn paint(&self, pipe: &Pipeline, tex: &ID3D11Texture2D, at: POINT) -> Result<()> {
        let mut air = [[0.; 4]; condensate::ITEM];
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        air[0] = [0., 0., w, h];
        air[1] = [at.x as f32, at.y as f32, w, h];
        let grid = &self.dye[self.now];
        air[4] = [grid.desc.Width as f32, grid.desc.Height as f32, 0., 0.];
        if let Some(v) = &self.veil {
            // Fast at first, and slowly at the top.
            let k = v.risen * (2. - v.risen);
            (air[3][0], air[5][0]) = (if v.up { k } else { v.risen }, v.floor);
            air[6] = [self.mouth[0], self.mouth[1], v.hand[0], v.hand[1]];
        }
        air[7] = self.area;
        let there = self.list.iter().filter(|s| s.there());
        let bodies: Vec<_> = there
            .map(|s| (s.view.clone(), self.rows(s, self.size, at)))
            .collect();
        let veil = self.veil.as_ref().is_some_and(|v| v.risen > 0.);
        pipe.plume((tex, at), self.size, grid, &air, &bodies, veil)
    }
    pub fn draw(&mut self, pipe: &Pipeline, dt: f32) -> Result<()> {
        self.step(dt);
        // Waiting costs nothing.
        if self.shown && self.calm > LINGER + 0.1 && !self.over() {
            return Ok(());
        }
        self.blow(pipe, dt)?;
        let Some(stage) = &self.stage else {
            return Ok(());
        };
        write(&stage.field, None, |tex, at| self.paint(pipe, tex, at))?;
        if !std::mem::replace(&mut self.shown, true) {
            match stage.below {
                Some(window) => stage.cloud.under(window),
                None => stage.cloud.rise(),
            }
        }
        Ok(())
    }
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn spirit(way: Way) -> Spirit {
        Spirit {
            area: [0., 0., 100., 100.],
            view: None,
            way,
            torn: [if way == Way::In { 1. } else { 0. }; 2],
            wait: 0.1,
            seed: 1.,
            slot: Some(0),
            chosen: false,
            lit: 0.,
        }
    }
    #[test]
    fn what_leaves_is_torn_off_once_and_what_comes_gathers() {
        for (way, end) in [(Way::Out, 1.), (Way::In, 0.), (Way::Off, 1.)] {
            let mut s = spirit(way);
            let (mut n, mut last) = (0, s.torn[1]);
            while s.step(1. / 60.) {
                // Never back and forth, and never a jump that could be seen.
                assert!((s.torn[1] - last).abs() < 0.05);
                assert!((s.torn[1] - last) * (end - last) >= 0.);
                (last, n) = (s.torn[1], n + 1);
                assert!(n < 80, "{way:?}");
            }
            assert_eq!(s.torn[1], end);
            // Nothing is torn off twice.
            s.step(1. / 60.);
            assert_eq!(s.torn[0], s.torn[1]);
        }
    }
}
