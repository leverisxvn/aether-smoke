//! How windows share a screen. A plan is a few lines across and down, and every window
//! lies between some of them. Whoever pulls a line takes along all that lies at it.
//! Nothing here knows windows of Windows, only where they are.
use std::{collections::BTreeMap, path::Path};
use windows::Win32::Foundation::{POINT, RECT};

struct Form {
    /// Stays the same for ever, because it is written down.
    key: &'static str,
    name: &'static str,
    /// Lines between the edges, from 0 to 1.
    x: &'static [f32],
    y: &'static [f32],
    /// Left, top, right and bottom line of each window. The first one is the main one.
    cells: &'static [[u8; 4]],
}
/// From one window to six, as the hand goes along the strip.
const FORMS: [Form; 10] = [
    Form {
        key: "one",
        name: "Một mình ở giữa",
        x: &[0.17, 0.83],
        y: &[0.05, 0.95],
        cells: &[[1, 1, 2, 2]],
    },
    Form {
        key: "two",
        name: "Chính và phụ",
        x: &[0.62],
        y: &[],
        cells: &[[0, 0, 1, 1], [1, 0, 2, 1]],
    },
    Form {
        key: "halves",
        name: "Hai nửa",
        x: &[0.5],
        y: &[],
        cells: &[[0, 0, 1, 1], [1, 0, 2, 1]],
    },
    Form {
        key: "lead",
        name: "Chính và hai ô",
        x: &[0.6],
        y: &[0.5],
        cells: &[[0, 0, 1, 2], [1, 0, 2, 1], [1, 1, 2, 2]],
    },
    Form {
        key: "centre",
        name: "Giữa và hai bên",
        x: &[0.25, 0.75],
        y: &[],
        cells: &[[1, 0, 2, 1], [0, 0, 1, 1], [2, 0, 3, 1]],
    },
    Form {
        key: "columns",
        name: "Ba cột",
        x: &[1. / 3., 2. / 3.],
        y: &[],
        cells: &[[0, 0, 1, 1], [1, 0, 2, 1], [2, 0, 3, 1]],
    },
    Form {
        key: "stack",
        name: "Chính và ba ô",
        x: &[0.64],
        y: &[1. / 3., 2. / 3.],
        cells: &[[0, 0, 1, 3], [1, 0, 2, 1], [1, 1, 2, 2], [1, 2, 2, 3]],
    },
    Form {
        key: "four",
        name: "Bốn ô",
        x: &[0.5],
        y: &[0.5],
        cells: &[[0, 0, 1, 1], [1, 0, 2, 1], [0, 1, 1, 2], [1, 1, 2, 2]],
    },
    Form {
        key: "wings",
        name: "Giữa và bốn góc",
        x: &[0.25, 0.75],
        y: &[0.5],
        cells: &[
            [1, 0, 2, 2],
            [0, 0, 1, 1],
            [2, 0, 3, 1],
            [0, 1, 1, 2],
            [2, 1, 3, 2],
        ],
    },
    Form {
        key: "six",
        name: "Sáu ô",
        x: &[1. / 3., 2. / 3.],
        y: &[0.5],
        cells: &[
            [0, 0, 1, 1],
            [1, 0, 2, 1],
            [2, 0, 3, 1],
            [0, 1, 1, 2],
            [1, 1, 2, 2],
            [2, 1, 3, 2],
        ],
    },
];
pub const COUNT: usize = FORMS.len();
/// More windows than that nobody can read next to each other.
pub const MOST: usize = 6;
/// The least a window gets, in layout units.
const LEAST: [f32; 2] = [330., 220.];
/// Between two windows, and between them and the edge.
const GAP: f32 = 10.;

/// Part of a screen that windows share: its place, and pixels in one layout unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub area: RECT,
    pub scale: f32,
}
impl Field {
    fn size(&self) -> [f32; 2] {
        let a = &self.area;
        [(a.right - a.left) as f32, (a.bottom - a.top) as f32]
    }
    /// A screen on its side has its plans on their side.
    fn turned(&self) -> bool {
        self.size()[1] > self.size()[0]
    }
    fn gap(&self) -> f32 {
        (GAP * self.scale).round()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    form: usize,
    /// All lines with both edges, across and down.
    lines: [Vec<f32>; 2],
    pub field: Field,
}
/// Where the lines were left the last time.
#[derive(Default)]
pub struct Habits(BTreeMap<String, [Vec<f32>; 2]>);
impl Habits {
    pub fn load(path: &Path) -> Self {
        let raw = std::fs::read(path).ok().filter(|r| r.len() < 8192);
        let all: BTreeMap<String, [Vec<f32>; 2]> = raw
            .and_then(|r| serde_json::from_slice(&r).ok())
            .unwrap_or_default();
        Self(all.into_iter().filter(|(k, l)| fits(k, l)).collect())
    }
    pub fn keep(&mut self, plan: &Plan, path: &Path) -> Option<()> {
        let inner = |i: usize| plan.lines[i][1..plan.lines[i].len() - 1].to_vec();
        let key = FORMS[plan.form].key.to_string();
        self.0.insert(key, [inner(0), inner(1)]);
        std::fs::create_dir_all(path.parent()?).ok()?;
        let fresh = path.with_extension("new");
        std::fs::write(&fresh, serde_json::to_vec(&self.0).ok()?).ok()?;
        std::fs::rename(fresh, path).ok()
    }
}
/// Whether somebody's lines can be the ones of this form.
fn fits(key: &str, lines: &[Vec<f32>; 2]) -> bool {
    let Some(form) = FORMS.iter().find(|f| f.key == key) else {
        return false;
    };
    let rising = |l: &[f32], n: usize| {
        l.len() == n
            && l.iter().all(|v| (0.04..=0.96).contains(v))
            && l.windows(2).all(|p| p[1] - p[0] > 0.04)
    };
    rising(&lines[0], form.x.len()) && rising(&lines[1], form.y.len())
}
pub fn name(form: usize) -> &'static str {
    FORMS[form].name
}
/// How many windows it has room for.
pub fn seats(form: usize) -> usize {
    FORMS[form].cells.len()
}
/// Its windows from 0 to 1, for a small picture of it.
pub fn sketch(form: usize) -> Vec<[f32; 4]> {
    let f = &FORMS[form];
    let line = |l: &[f32], i: u8| match i {
        0 => 0.,
        i => l.get(i as usize - 1).copied().unwrap_or(1.),
    };
    let cell = |c: &[u8; 4]| {
        [
            line(f.x, c[0]),
            line(f.y, c[1]),
            line(f.x, c[2]),
            line(f.y, c[3]),
        ]
    };
    f.cells.iter().map(cell).collect()
}
impl Plan {
    pub fn new(form: usize, field: Field, habits: &Habits) -> Self {
        let f = &FORMS[form];
        let own = habits.0.get(f.key);
        let whole = |i: usize, plain: &[f32]| {
            let inner = own.map_or(plain, |o| &o[i]);
            let mut all = vec![0.];
            all.extend(inner);
            all.push(1.);
            all
        };
        Self {
            form,
            lines: [whole(0, f.x), whole(1, f.y)],
            field,
        }
    }
    /// Those that this many windows can fill, and that leave each of them enough room.
    pub fn choices(windows: usize, field: Field, habits: &Habits) -> Vec<Self> {
        let all = (0..COUNT).filter(|i| seats(*i) <= windows);
        let all = all.map(|i| Self::new(i, field, habits));
        all.filter(|p| {
            let least = LEAST.map(|v| v * field.scale);
            let wide = |r: &RECT| (r.right - r.left) as f32 >= least[0];
            let high = |r: &RECT| (r.bottom - r.top) as f32 >= least[1];
            p.cells().iter().all(|r| wide(r) && high(r))
        })
        .collect()
    }
    pub fn form(&self) -> usize {
        self.form
    }
    /// Which side of a window lies along which lines, and where in the list it is.
    fn side(&self, i: usize) -> (usize, usize) {
        let along = i % 2;
        let along = if self.field.turned() {
            1 - along
        } else {
            along
        };
        (along, along + i / 2 * 2)
    }
    /// The start and the length that the lines are parts of, for left and top.
    fn span(&self, i: usize) -> (f32, f32) {
        let half = self.field.gap() * 0.5;
        let from = [self.field.area.left, self.field.area.top][i % 2] as f32;
        (from + half, self.field.size()[i % 2] - 2. * half)
    }
    /// Where every window is seen, in pixels of the desktop.
    pub fn cells(&self) -> Vec<RECT> {
        let half = self.field.gap() * 0.5;
        let cells = FORMS[self.form].cells.iter();
        let cell = |c: &[u8; 4]| {
            let at = |i: usize| {
                let (along, at) = self.side(i);
                let (from, long) = self.span(i);
                let inward = if i < 2 { half } else { -half };
                (from + long * self.lines[along][c[at] as usize] + inward).round() as i32
            };
            RECT {
                left: at(0),
                top: at(1),
                right: at(2),
                bottom: at(3),
            }
        };
        cells.map(cell).collect()
    }
    /// The window a hand is over. Between two of them it is the nearer one.
    pub fn under(&self, p: POINT) -> usize {
        let far = |r: &RECT| {
            let x = (r.left - p.x).max(p.x - r.right).max(0) as i64;
            let y = (r.top - p.y).max(p.y - r.bottom).max(0) as i64;
            x * x + y * y
        };
        let cells = self.cells();
        (0..cells.len())
            .min_by_key(|i| far(&cells[*i]))
            .unwrap_or(0)
    }
    /// Puts a line somewhere else, but leaves room on both sides of it.
    fn put(&mut self, i: usize, line: u8, to: f32) -> bool {
        let (along, _) = self.side(i);
        let (_, long) = self.span(i);
        let least = LEAST[i % 2] * self.field.scale;
        let least = (least / long).min(0.2);
        let all = &mut self.lines[along];
        let n = line as usize;
        if n == 0 || n + 1 >= all.len() {
            return false;
        }
        let (low, high) = (all[n - 1] + least, all[n + 1] - least);
        if low > high {
            return false;
        }
        let to = to.clamp(low, high);
        let moved = (to - all[n]).abs() * long >= 1.;
        if moved {
            all[n] = to;
        }
        moved
    }
    /// Somebody has pulled the window of this cell to another size. The lines at the
    /// sides that moved go along. True when one did.
    pub fn pull(&mut self, cell: usize, seen: RECT) -> bool {
        let was = self.cells()[cell];
        let sides = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let (was, now) = (sides(was), sides(seen));
        let half = self.field.gap() * 0.5;
        let mut moved = false;
        for i in 0..4 {
            if (was[i] - now[i]).abs() < 2 {
                continue;
            }
            let (_, at) = self.side(i);
            let line = FORMS[self.form].cells[cell][at];
            let (from, long) = self.span(i);
            let outward = if i < 2 { -half } else { half };
            moved |= self.put(i, line, (now[i] as f32 + outward - from) / long);
        }
        moved
    }
    /// Gives more room to windows that will not be as small as they should. `needs`:
    /// the cell and the size its window insists on.
    pub fn yield_to(&mut self, needs: &[(usize, [i32; 2])]) -> bool {
        let before = self.lines.clone();
        for _ in 0..3 {
            for &(cell, need) in needs {
                for (axis, need) in need.into_iter().enumerate() {
                    let r = self.cells()[cell];
                    let (a, b) = if axis == 0 {
                        (r.left, r.right)
                    } else {
                        (r.top, r.bottom)
                    };
                    let more = need - (b - a);
                    if more < 2 {
                        continue;
                    }
                    let (_, long) = self.span(axis);
                    let more = more as f32 / long;
                    // The far side first, and what is left from the near one.
                    for (i, more) in [(axis + 2, more), (axis, -more)] {
                        let (along, at) = self.side(i);
                        let line = FORMS[self.form].cells[cell][at];
                        let here = self.lines[along][line as usize];
                        if self.put(i, line, here + more) {
                            break;
                        }
                    }
                }
            }
        }
        self.lines != before
    }
}
/// Who sits where: for each cell the number of a window. `windows` come in the order in
/// which they lie, the front one first. `held`: this window has this cell. The others go
/// to the nearest one, so that what is in its place already stays there.
pub fn seat(cells: &[RECT], windows: &[RECT], held: Option<(usize, usize)>) -> Vec<usize> {
    let free: Vec<usize> = (0..cells.len())
        .filter(|c| held.is_none_or(|h| h.1 != *c))
        .collect();
    let rest: Vec<usize> = (0..windows.len())
        .filter(|w| held.is_none_or(|h| h.0 != *w))
        .take(free.len())
        .collect();
    let mid = |r: &RECT| {
        [
            (r.left + r.right) as f32 * 0.5,
            (r.top + r.bottom) as f32 * 0.5,
        ]
    };
    let cost = |w: usize, c: usize, rank: usize, seat: usize| {
        let ([ax, ay], [bx, by]) = (mid(&windows[w]), mid(&cells[c]));
        // Of two that could change places the one in front has the better one.
        (ax - bx).hypot(ay - by) + 9. * rank.abs_diff(seat) as f32
    };
    let mut best = (f32::MAX, vec![]);
    let mut now = vec![];
    fn visit(
        rest: &[usize],
        now: &mut Vec<usize>,
        sum: f32,
        cost: &dyn Fn(usize, usize) -> f32,
        best: &mut (f32, Vec<usize>),
    ) {
        if sum >= best.0 {
            return;
        }
        if now.len() == rest.len() {
            *best = (sum, now.clone());
            return;
        }
        for i in 0..rest.len() {
            if !now.contains(&i) {
                let more = cost(i, now.len());
                now.push(i);
                visit(rest, now, sum + more, cost, best);
                now.pop();
            }
        }
    }
    let price = |i: usize, seat: usize| cost(rest[i], free[seat], i, seat);
    visit(&rest, &mut now, 0., &price, &mut best);
    let mut out = vec![usize::MAX; cells.len()];
    for (seat, i) in best.1.into_iter().enumerate() {
        out[free[seat]] = rest[i];
    }
    if let Some((w, c)) = held {
        out[c] = w;
    }
    out
}
/// Which of `n` stops along the strip a hand is at. It stays at the last one until it
/// has clearly left it.
pub fn stop(x: i32, area: &RECT, n: usize, last: Option<usize>) -> usize {
    // The middle of the screen, where the strip is.
    let wide = (area.right - area.left) as f32;
    let (from, long) = (area.left as f32 + wide * 0.14, wide * 0.72);
    let at = (x as f32 - from) / long * n as f32;
    let stay = |l: &usize| *l < n && (at - *l as f32 - 0.5).abs() < 0.62;
    last.filter(stay)
        .unwrap_or((at.floor().max(0.) as usize).min(n.saturating_sub(1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field(w: i32, h: i32) -> Field {
        let area = RECT {
            left: -200,
            top: 40,
            right: w - 200,
            bottom: h + 40,
        };
        Field { area, scale: 1. }
    }
    fn overlap(a: &RECT, b: &RECT) -> bool {
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
    }
    #[test]
    fn windows_never_overlap_and_the_gaps_are_even() {
        for (w, h) in [(1920, 1120), (1366, 690), (3440, 1390), (1080, 1850)] {
            for i in 0..COUNT {
                let p = Plan::new(i, field(w, h), &Habits::default());
                let cells = p.cells();
                assert_eq!(cells.len(), seats(i));
                for (n, a) in cells.iter().enumerate() {
                    assert!(a.left >= -190 && a.top >= 50, "{i} {a:?}");
                    assert!(a.right <= w - 210 && a.bottom <= h + 30, "{i} {a:?}");
                    for b in &cells[n + 1..] {
                        let wide = RECT {
                            left: a.left - 9,
                            top: a.top - 9,
                            right: a.right + 9,
                            bottom: a.bottom + 9,
                        };
                        assert!(!overlap(&wide, b), "{i} {a:?} {b:?}");
                    }
                }
                // All but the one alone fill the screen.
                if i > 0 {
                    let size = |r: &RECT| (r.right - r.left + 10) * (r.bottom - r.top + 10);
                    let sum: i32 = cells.iter().map(size).sum();
                    let all = (w - 10) * (h - 10);
                    assert!((sum - all).abs() < (w + h) * 6, "{i}: {sum} of {all}");
                }
            }
        }
    }
    #[test]
    fn a_screen_on_its_side_puts_the_others_below() {
        let p = Plan::new(3, field(1080, 1850), &Habits::default());
        let c = p.cells();
        assert!(c[0].right - c[0].left > 1000);
        assert!(c[1].top > c[0].bottom && c[2].top == c[1].top);
    }
    #[test]
    fn small_screens_are_not_cut_into_crumbs() {
        let none = Habits::default();
        let many = |w, h| Plan::choices(6, field(w, h), &none).len();
        assert_eq!(many(1920, 1120), COUNT);
        assert!(many(1024, 700) < COUNT);
        let small = Plan::choices(6, field(1024, 700), &none);
        assert!(!small.is_empty());
        assert!(small.iter().all(|p| seats(p.form()) <= 4));
        // Never more than there are windows.
        let two = Plan::choices(2, field(1920, 1120), &none);
        assert_eq!(two.iter().map(|p| seats(p.form())).max(), Some(2));
    }
    #[test]
    fn a_pulled_side_takes_its_neighbours_along() {
        for (w, h) in [(1920, 1120), (1080, 1850)] {
            let mut p = Plan::new(3, field(w, h), &Habits::default());
            let c = p.cells();
            let mut seen = c[0];
            let wide = w > h;
            if wide {
                seen.right += 120
            } else {
                seen.bottom += 120
            }
            assert!(p.pull(0, seen));
            let d = p.cells();
            assert_eq!(d[0], seen);
            for i in [1, 2] {
                let (a, b) = if wide {
                    (c[i].left, d[i].left)
                } else {
                    (c[i].top, d[i].top)
                };
                assert_eq!(b - a, 120, "{i}");
            }
            // Pulled again to where it is: nothing to do.
            assert!(!p.pull(0, seen));
            // The outer side belongs to the screen.
            let mut out = seen;
            if wide {
                out.left += 60
            } else {
                out.top += 60
            }
            assert!(!p.pull(0, out));
            // Not so far that nothing is left of the others.
            let mut all = seen;
            (all.right, all.bottom) = (all.right + 4000, all.bottom + 4000);
            p.pull(0, all);
            let least = if wide { 200 } else { 150 };
            for r in p.cells() {
                assert!(
                    r.right - r.left > least && r.bottom - r.top > least,
                    "{r:?}"
                );
            }
        }
    }
    #[test]
    fn a_window_that_will_not_shrink_gets_its_room() {
        let mut p = Plan::new(3, field(1920, 1120), &Habits::default());
        assert!(p.yield_to(&[(1, [1000, 400])]));
        let c = p.cells();
        assert!((c[1].right - c[1].left - 1000).abs() <= 1, "{c:?}");
        assert!(c[0].right < c[1].left);
        // Enough already.
        assert!(!p.yield_to(&[(1, [600, 300])]));
        let mut p = Plan::new(5, field(1920, 1120), &Habits::default());
        assert!(p.yield_to(&[(1, [800, 300])]));
        let c = p.cells();
        assert!((c[1].right - c[1].left - 800).abs() <= 1, "{c:?}");
    }
    #[test]
    fn windows_stay_where_they_are_and_the_held_one_goes_where_the_hand_is() {
        let p = Plan::new(7, field(1920, 1120), &Habits::default());
        let c = p.cells();
        let windows = [c[2], c[0], c[3], c[1]];
        assert_eq!(seat(&c, &windows, None), [1, 3, 0, 2]);
        // The one that was in the corner of the hand has to go to the one that is free.
        assert_eq!(seat(&c, &windows, Some((0, 0))), [0, 3, 1, 2]);
        // All of them fill the screen: the front one is the main one.
        let whole = [p.field.area; 4];
        assert_eq!(seat(&c, &whole, None), [0, 1, 2, 3]);
        // More windows than places.
        let six = [c[0], c[1], c[2], c[3], c[0], c[1]];
        assert_eq!(seat(&c, &six, None), [0, 1, 2, 3]);
        assert_eq!(seat(&c[..1], &six, Some((4, 0))), [4]);
    }
    #[test]
    fn a_hand_that_trembles_does_not_change_the_plan() {
        let area = field(1920, 1120).area;
        let x = |k: f32| area.left + (1920. * (0.14 + 0.72 * k)) as i32;
        assert_eq!(stop(area.left, &area, 5, None), 0);
        assert_eq!(stop(area.right, &area, 5, None), 4);
        let border = x(0.4);
        assert_eq!(stop(border + 3, &area, 5, Some(1)), 1);
        assert_eq!(stop(border - 3, &area, 5, Some(2)), 2);
        assert_eq!(stop(border + 90, &area, 5, Some(1)), 2);
        // Fewer plans than before.
        assert_eq!(stop(area.right, &area, 2, Some(4)), 1);
    }
    #[test]
    fn lines_are_remembered_and_nonsense_is_not() {
        let dir = std::env::temp_dir().join(format!("aether-plans-{}", std::process::id()));
        let file = dir.join("plans-v1.json");
        let mut habits = Habits::default();
        let mut p = Plan::new(2, field(1920, 1120), &habits);
        let mut seen = p.cells()[0];
        seen.right += 200;
        assert!(p.pull(0, seen));
        habits.keep(&p, &file).unwrap();
        let again = Plan::new(2, field(1920, 1120), &Habits::load(&file));
        assert_eq!(again, p);
        for bad in [
            r#"{"halves":[[0.5,0.6],[]]}"#,
            r#"{"halves":[[1.5],[]]}"#,
            r#"{"who":[[0.5],[]]}"#,
            "no",
        ] {
            std::fs::write(&file, bad).unwrap();
            assert!(Habits::load(&file).0.is_empty(), "{bad}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
