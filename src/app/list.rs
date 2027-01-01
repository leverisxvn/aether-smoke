//! A long list, of which only what is seen is drawn.
use super::*;

/// Where a list stands. It glides there instead of jumping.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scroll {
    pub at: f32,
    pub to: f32,
    /// How much there is, and how much of it is seen.
    pub all: f32,
    pub view: f32,
    grip: Option<f32>,
}
impl Scroll {
    pub fn most(&self) -> f32 {
        (self.all - self.view).max(0.)
    }
    pub fn by(&mut self, d: f32) {
        self.to = (self.to + d).clamp(0., self.most());
    }
    pub fn jump(&mut self, to: f32) {
        self.to = to.clamp(0., self.most());
        self.at = self.to;
    }
    /// So that this part can be seen.
    pub fn show(&mut self, from: f32, high: f32) {
        if from < self.to {
            self.to = from;
        } else if from + high > self.to + self.view {
            self.to = from + high - self.view;
        }
        self.to = self.to.clamp(0., self.most());
    }
    /// True while it is on its way.
    pub fn step(&mut self, all: f32, view: f32, dt: f32) -> bool {
        (self.all, self.view) = (all, view);
        self.to = self.to.clamp(0., self.most());
        self.at += (self.to - self.at) * (1. - (-18. * dt).exp());
        if (self.to - self.at).abs() < 0.3 {
            self.at = self.to;
        }
        self.at != self.to
    }
    /// The bar beside the list. `id` is the spot it is pulled at.
    pub fn bar(&self, p: &mut Pen, id: Id, [x, y, w, h]: Area) {
        if self.most() < 1. {
            return;
        }
        let part = (self.view / self.all).clamp(0.04, 1.);
        let long = (h * part).max(28.);
        let top = y + (h - long) * (self.at / self.most()).clamp(0., 1.);
        let hot = p.hot == Some(id) || p.held == Some(id);
        let wide = if hot { 5. } else { 3. };
        p.fill(
            [x + w - wide - 2., top, wide, long],
            wide * 0.5,
            1.,
            if hot { 0.5 } else { 0.22 },
        );
        p.spot(id, [x, y, w, h], Kind::Ground, "");
    }
    /// The hand on the bar.
    pub fn pull(&mut self, at: [f32; 2], [_, y, _, h]: Area, fresh: bool) {
        let part = (self.view / self.all).clamp(0.04, 1.);
        let long = (h * part).max(28.);
        let top = y + (h - long) * (self.at / self.most().max(1.));
        if fresh {
            let on = (top..top + long).contains(&at[1]);
            self.grip = Some(if on { at[1] - top } else { long * 0.5 });
        }
        let grip = self.grip.unwrap_or(long * 0.5);
        self.jump((at[1] - grip - y) / (h - long).max(1.) * self.most());
    }
    /// Which rows of this height are seen.
    pub fn rows(&self, high: f32, count: usize) -> std::ops::Range<usize> {
        let first = (self.at / high).floor().max(0.) as usize;
        let last = ((self.at + self.view) / high).ceil().max(0.) as usize;
        first.min(count)..last.min(count)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_list_stays_within_its_ends() {
        let mut s = Scroll::default();
        s.step(1000., 200., 0.01);
        s.by(5000.);
        assert_eq!(s.to, 800.);
        while s.step(1000., 200., 0.02) {}
        assert_eq!(s.rows(40., 25), 20..25);
        s.show(0., 40.);
        assert_eq!(s.to, 0.);
        // It became shorter: nobody looks at emptiness.
        s.jump(800.);
        s.step(150., 200., 0.02);
        assert_eq!(s.to, 0.);
    }
}
