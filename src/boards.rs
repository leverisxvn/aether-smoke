//! What the three panels show. A board is a flat list of marks to draw and
//! spots to press, both made from the same numbers, so that a control is always
//! where it looks to be. Nothing here touches a window.
use super::*;
use crate::reader::State as Is;
use crate::words::name as own;
#[path = "shelves.rs"]
mod shelves;
pub(super) use shelves::*;

pub(super) const WHITE: u32 = 0xf6f6f6;
pub(super) const GREY: u32 = 0xb1b1b1;
const DARK: u32 = 0x121212;
/// Light of the panes. Emphasis is brightness, there is no colour for it.
const LIGHT: u32 = 0xe8e8e8;
/// Corners inside a panel, whose own are twenty: what lies in it, and what lies
/// in that. Sizes of text are 12, 14 and 20 and nothing else.
const CARD: i32 = 14;
const CHIP: i32 = 10;

/// left, top, width, height in layout units.
pub(super) type Cell = [i32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Act {
    /// An entry of the list of programs.
    App(usize),
    Open(&'static str),
    Page(usize),
    Level,
    /// The place in the song that plays.
    Song,
    Scene(u8),
    Quiet,
    Pause,
    Stop,
    Tab(u8),
    Clip(usize),
    Task(usize),
    Week(i32),
    Turn(isize),
    Tray,
    Exit,
    /// Asks Windows for the notifications, or shows why it cannot.
    Link,
    /// A message of Windows: open the program it came from, or take its code.
    Note(u64),
    Code(u64),
    /// What the words typed into Start mean by themselves.
    Answer,
    /// The program that changes the account of Codex.
    Switcher,
    /// Another page of the control panel.
    Sub(u8),
    Light,
    Wifi(bool),
    Net(u8),
    Join,
    Leave,
    Blue(bool),
    Seek,
    Gadget(u8),
    Out(u8),
    /// Volume of one program, and its silence.
    Voice(u8),
    Hush(u8),
    /// A program by the number made from its name: send it away, call it back.
    Blow(u32),
    Recall(u32),
    /// Something that starts with Windows, by the number made from its name, and
    /// everything as it was.
    Boot(u32),
    Back,
    /// A program in the tray, by its number.
    Guest(u64),
    Mode(u8),
    Rate(u32),
    Size(u32, u32),
    /// The size on trial stays, or it goes.
    Hold(bool),
    /// The screen that the strip is on, from left to right.
    Home(u8),
    /// A choice of the menu of the desktop, by its number there.
    Style(u16),
    Session(u8),
    /// A folder of the list at the side, the one above, and other programs
    /// that show the same folder.
    Place(u8),
    Up,
    Explorer,
    /// A row that is meant together with others, and what is done with them.
    Mark(usize),
    Tool(Tool),
    /// Something of the menu of the right button.
    Do(menu::Deed),
    /// What is kept: put in what lies on the clipboard, take everything out, let one
    /// thing stay when others make room, or have it no longer.
    Take,
    Gather,
    Stick(usize),
    Drop(usize),
    /// A place to work in, and what else can be done with it.
    Desk(u8),
    More(u8),
    /// Windows share the screen like this, see `plans.rs`.
    Shape(u8),
    /// As it was before.
    Tidy,
    /// All open windows are meant, or none.
    All,
}
/// Work with files.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tool {
    New,
    Copy,
    Cut,
    Paste,
    Name,
    Keep,
    Throw,
    Undo,
    /// The name is written, or nothing is meant any more.
    Fine,
    Clear,
}
/// A name that is being written: the part that changes, its ending, whether it is
/// for a new folder, whether the next letter replaces it, and how wide it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Naming {
    pub stem: String,
    pub ending: String,
    pub new: bool,
    pub whole: bool,
    pub wide: i32,
}
/// What the menu of the right button is about.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct About {
    pub title: String,
    /// The desktop itself: its scenes and its tools instead of a title.
    pub desk: bool,
    /// A window, that can be put somewhere else.
    pub places: bool,
    pub items: Vec<Item>,
    /// Drawn above the title where there is no icon of a program.
    pub sign: &'static str,
}
/// Glyph, words, and what it does.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item(pub &'static str, pub String, pub menu::Deed);
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pen {
    pub size: i32,
    pub color: u32,
    pub bold: bool,
    pub glyph: bool,
    /// 0 left, 1 centre, 2 right.
    pub side: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Mark {
    /// Frosted glass, or solid colour when `alpha` is near one.
    Fill(Cell, i32, u32, f32),
    /// The same with a second colour at the lower right.
    Blend(Cell, i32, u32, u32, f32),
    Text(Cell, Pen, String),
    /// Icon of a program in the list, in its own colours or in silver.
    Icon(usize, i32, i32, i32, bool),
    Ring(i32, i32, i32, f32, u32),
    /// Product mark: number, left, top, size, colour.
    Brand(usize, i32, i32, i32, u32),
    /// A small picture of a scene.
    View(Cell, i32, u8),
    /// The last minute as a line with a shade under it, in percent.
    Graph(Cell, Vec<u8>),
    /// A picture of the list, by number, in its own colours.
    Photo(usize, Cell, i32),
}
impl Mark {
    pub fn bounds(&self) -> Cell {
        match self {
            Self::Fill(c, ..)
            | Self::Blend(c, ..)
            | Self::Text(c, ..)
            | Self::View(c, ..)
            | Self::Photo(_, c, _)
            | Self::Graph(c, _) => *c,
            Self::Icon(_, x, y, d, _) | Self::Brand(_, x, y, d, _) => [*x, *y, *d, *d],
            Self::Ring(x, y, r, ..) => [x - r - 2, y - r - 2, 2 * r + 4, 2 * r + 4],
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spot {
    pub at: Cell,
    pub radius: i32,
    pub act: Act,
    /// What a screen reader says of it besides its name.
    pub is: Is,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Board {
    pub size: [i32; 2],
    pub marks: Vec<Mark>,
    pub spots: Vec<Spot>,
    /// Another language is another picture, though nothing else has changed.
    pub english: bool,
}
/// Everything a board needs that is not in the state of the shell.
#[derive(Clone, Debug, Default)]
pub(super) struct Look {
    pub scene: u8,
    /// Where the hand holds the song.
    pub song: Option<u8>,
    pub level: Option<u8>,
    pub tab: u8,
    pub week: i32,
    pub page: usize,
    pub query: String,
    pub bridge: bool,
    /// Aether has the tray itself: number and name of every icon in it.
    pub hosts: bool,
    pub guests: Vec<(u64, String)>,
    /// Names of the programs in the order they are shown, pinned ones first.
    pub apps: Vec<String>,
    pub pins: usize,
    /// The program under the hand.
    pub lit: Option<usize>,
    pub loading: bool,
    /// What else was found: windows, places, files and things to do. In the list of
    /// the panel they come after the programs.
    pub finds: Vec<Find>,
    /// Glyph, answer and what pressing it does.
    pub answer: Option<(&'static str, String, &'static str)>,
    pub tasks: Vec<String>,
    /// Year, month, day.
    pub today: [i32; 3],
    /// Seconds since 1970.
    pub now: i64,
    /// What the thing under the hand is called.
    pub hint: String,
    /// Page of the control panel, and what Windows says about itself.
    pub sub: u8,
    pub machine: crate::system::Machine,
    /// The network whose password is being typed, and how long it is by now.
    pub secret: Option<(String, usize)>,
    /// Programs that make sound: name, volume, silent.
    pub voices: Vec<(String, u8, bool)>,
    pub style: surface::Style,
    /// The screens from left to right, true for the one with the strip.
    pub screens: Vec<bool>,
    /// Seconds that are left for a new size of the screen.
    pub trial: Option<u8>,
    /// Pressed once. The second time it happens.
    pub sure: Option<Act>,
    pub vitals: crate::vitals::Vitals,
    /// Programs that can be sent away, those that are, with their weight and
    /// whether they still run, and those that make room.
    pub light: Vec<String>,
    pub blown: Vec<(String, u64, bool)>,
    pub eased: Vec<String>,
    /// What starts with Windows, how many of it can be put back, and the services.
    pub boot: Vec<crate::startup::Item>,
    pub undo: usize,
    pub services: Vec<crate::startup::Service>,
    /// What the drop at the top says, and how wide its longest line is.
    pub island: (Shown, i32),
    pub files: Files,
    pub kept: Kept,
    pub places: Places,
    /// The page about one thing, instead of the list it stands in.
    pub about: Option<About>,
    /// Which picture belongs to it.
    pub face: Option<usize>,
    /// The windows on this page of the switcher, which one is meant, and the
    /// page out of how many.
    pub windows: Windows,
}
/// Names with whether there is an icon, the chosen one, the page of how many.
pub(super) type Windows = (Vec<(String, bool)>, usize, [usize; 2]);
/// A folder as the panel shows it. Its rows are the visible programs of the
/// other panels: they are searched and pressed in the same way.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Files {
    pub places: Vec<folders::Place>,
    pub place: Option<usize>,
    pub title: String,
    pub top: bool,
    pub ready: Option<bool>,
    pub rows: Vec<Lying>,
    /// How many are marked, on all pages.
    pub marked: usize,
    pub naming: Option<Naming>,
    /// Files lie on the clipboard, something is on its way, or can be taken back.
    pub paste: bool,
    pub busy: bool,
    pub undo: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Lying {
    pub name: String,
    /// What is to be said about it.
    pub note: String,
    pub folder: bool,
    pub marked: bool,
    /// Cut, and not yet at its new place.
    pub faint: bool,
}
fn pen(size: i32, color: u32) -> Pen {
    Pen {
        size,
        color,
        ..Default::default()
    }
}
impl Pen {
    fn bold(self) -> Self {
        Self { bold: true, ..self }
    }
    fn glyph(self) -> Self {
        Self {
            glyph: true,
            side: 1,
            ..self
        }
    }
    fn mid(self) -> Self {
        Self { side: 1, ..self }
    }
    fn right(self) -> Self {
        Self { side: 2, ..self }
    }
}
impl Board {
    /// The part of the panel that differs from an earlier picture, as left, top,
    /// right and bottom. None when the two have nothing in common.
    pub fn damage(&self, old: &Self) -> Option<[i32; 4]> {
        let other = self.english != old.english;
        if other || self.size != old.size || self.marks.len() != old.marks.len() {
            return None;
        }
        let mut out = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for (a, b) in self.marks.iter().zip(&old.marks) {
            if a != b {
                for [x, y, w, h] in [a.bounds(), b.bounds()] {
                    out = [
                        out[0].min(x),
                        out[1].min(y),
                        out[2].max(x + w),
                        out[3].max(y + h),
                    ];
                }
            }
        }
        Some(out)
    }
    fn fill(&mut self, at: Cell, radius: i32, color: u32, alpha: f32) {
        self.marks.push(Mark::Fill(at, radius, color, alpha));
    }
    /// A pane a little lighter than the panel it lies in.
    fn pane(&mut self, at: Cell, radius: i32) {
        self.fill(at, radius, LIGHT, 0.075);
    }
    fn text(&mut self, at: Cell, pen: Pen, value: impl Into<String>) {
        self.marks.push(Mark::Text(at, pen, value.into()));
    }
    fn spot(&mut self, at: Cell, radius: i32, act: Act) {
        let is = Is::Plain;
        self.spots.push(Spot {
            at,
            radius,
            act,
            is,
        });
    }
    /// The last button is on or off, or one of several.
    fn is(&mut self, is: Is) {
        if let Some(spot) = self.spots.last_mut() {
            spot.is = is;
        }
    }
    /// A button with a word or a glyph on it. The strong one is white.
    fn chip(&mut self, at: Cell, name: &str, strong: bool, act: Act) {
        self.fill(at, CHIP, LIGHT, if strong { 0.96 } else { 0.11 });
        let pen = pen(14, if strong { DARK } else { WHITE });
        let sign = name.starts_with(|c| ('\u{e000}'..='\u{f8ff}').contains(&c));
        let pen = if sign {
            Pen {
                size: 16,
                ..pen.glyph()
            }
        } else {
            pen.bold().mid()
        };
        self.text(at, pen, name);
        self.spot(at, CHIP, act);
    }
    /// How much is left, as a thin line.
    fn gauge(&mut self, [x, y, w, h]: Cell, part: Option<u8>) {
        self.fill([x, y, w, h], h / 2, LIGHT, 0.16);
        if let Some(n) = part.filter(|n| *n > 0) {
            self.fill([x, y, (w * n as i32 / 100).max(h), h], h / 2, WHITE, 0.94);
        }
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.spots.iter().rposition(|s| {
            let [l, t, w, h] = s.at;
            (l..l + w).contains(&x) && (t..t + h).contains(&y)
        })
    }
    /// The nearest spot in a direction, the way the eye would look for it.
    pub fn toward(&self, from: usize, dx: i32, dy: i32) -> Option<usize> {
        let middle = |c: Cell| (c[0] + c[2] / 2, c[1] + c[3] / 2);
        let here = self.spots.get(from)?.at;
        let (x, y) = middle(here);
        self.spots
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != from)
            .filter_map(|(i, s)| {
                let (u, v) = middle(s.at);
                let along = (u - x) * dx + (v - y) * dy;
                // Rows of different widths overlap instead of lining up.
                let gap = |a: i32, b: i32, c: i32, d: i32| (c - b).max(a - d).max(0);
                let across = if dx != 0 {
                    gap(here[1], here[1] + here[3], s.at[1], s.at[1] + s.at[3])
                } else {
                    gap(here[0], here[0] + here[2], s.at[0], s.at[0] + s.at[2])
                };
                let off = ((u - x) * dy).abs() + ((v - y) * dx).abs();
                (along > 4).then_some((along + across * 6 + off / 4, i))
            })
            .min()
            .map(|(_, i)| i)
    }
}

// ------------------------------------------------------------- controls --
/// Value under a pointer on a slider.
pub(super) fn gain(at: Cell, x: i32) -> u8 {
    // The end caps belong to nothing and to everything.
    let (left, span) = (at[0] + at[3] / 2, at[2] - at[3]);
    ((x - left).clamp(0, span) * 100 / span) as u8
}
pub(super) const SCENES: [&str; 5] = ["Sương", "Tĩnh", "Than", "Rạng", "Vực"];
/// What an icon without a word on it does. The panel says it in one place, for
/// the icon under the hand.
pub(super) fn caption(act: Act, s: &State) -> &'static str {
    match act {
        Act::Open("ms-settings:") => "Cài đặt Windows",
        Act::Open("ms-settings:nightlight") => "Ánh sáng đêm",
        Act::Open("ms-settings:display") => "Màn hình trong Windows",
        Act::Open("ms-settings:privacy-location") => "Mở quyền vị trí",
        Act::Open("taskmgr.exe" | "aether:tasks") => "Quản lý tác vụ",
        Act::Open("aether:record") => "Quay màn hình",
        Act::Open("mailto:") => "Soạn thư",
        Act::Open("ms-settings:defaultapps") => "Chọn ứng dụng thư",
        Act::Open(_) => "Mạng",
        Act::Page(2 | 19) => "Các cửa sổ",
        Act::Page(DESKS) => "Không gian làm việc",
        Act::Page(KEEP) => "Khay",
        Act::Page(11) => "Chụp một vùng",
        Act::Page(13) => "Tệp",
        Act::Page(18) => "Điều khiển",
        Act::Page(22) => "Hạn mức AI",
        Act::Page(41) => "Phát hoặc tạm dừng",
        Act::Page(42) => "Bài tiếp theo",
        Act::Page(43) => "Bài trước",
        Act::Page(73) => "Phát ngẫu nhiên",
        Act::Page(74) => "Lặp lại",
        Act::Song => "Tua",
        Act::Level => "Âm lượng",
        Act::Scene(n) => SCENES[n.min(4) as usize],
        Act::Quiet if s.inbox.quiet => "Đang yên lặng",
        Act::Quiet => "Yên lặng",
        Act::Pause if s.countdown.held.is_some() => "Đếm tiếp",
        Act::Pause => "Tạm dừng",
        Act::Stop => "Dừng đếm giờ",
        Act::Tab(0) => "Khay tạm",
        Act::Tab(1) => "Thông báo",
        Act::Tab(2) => "Các cửa sổ",
        Act::Tab(WORDS) => "Chữ đã chép",
        Act::Tab(PAPERS) | Act::Page(HELD) => "Tệp đang giữ",
        Act::Tab(PICTURES) | Act::Page(SHOTS) => "Ảnh đã chụp",
        Act::Tab(_) => "Thư",
        Act::Week(d) if d < 0 => "Tuần trước",
        Act::Week(_) => "Tuần sau",
        Act::Code(_) => "Chép mã",
        Act::Tray => "Khay của Windows",
        Act::Exit => "Trở về Windows",
        Act::Switcher => "Đổi tài khoản Codex",
        Act::Page(23) => "Hiệu năng",
        Act::Sub(0) => "Trở lại",
        Act::Sub(1) => "Wi-Fi",
        Act::Sub(2) => match s.links.now.bluetooth {
            Some(true) => "Bluetooth đang bật",
            Some(false) => "Bluetooth đang tắt",
            None => "Không có Bluetooth",
        },
        Act::Sub(3) => "Âm thanh",
        Act::Sub(4) => "Màn hình và nguồn",
        Act::Sub(5) => "Diện mạo",
        Act::Sub(7) => "RAM theo ứng dụng",
        Act::Sub(8) => "Khởi động cùng máy",
        Act::Sub(9) => "Dịch vụ chạy ngầm",
        Act::Sub(10) => "Khay hệ thống",
        Act::Boot(_) => "Có hiệu lực từ lần đăng nhập sau",
        Act::Back => "Bấm hai lần để trả mọi thay đổi về như cũ",
        Act::Sub(_) => "Khóa, ngủ, tắt máy",
        Act::Light => "Độ sáng",
        Act::Home(_) => "Đưa dải sang màn này",
        Act::Style(148) => "Khói trên mọi màn hình",
        Act::Style(150) => "Ứng dụng không ai thấy dùng ít điện và RAM hơn",
        Act::Blow(_) => "Bấm hai lần để thổi đi. Gọi lại được ở đây",
        Act::Recall(_) => "Gọi lại",
        Act::Up => "Lên một bậc",
        Act::Mark(_) => "Chọn",
        Act::Tool(tool) => match tool {
            Tool::New => "Thư mục mới",
            Tool::Copy => "Chép",
            Tool::Cut => "Cắt",
            Tool::Paste => "Dán vào đây",
            Tool::Name => "Đổi tên",
            Tool::Keep => "Giữ trong khay",
            Tool::Throw => "Bỏ vào thùng rác",
            Tool::Undo => "Hoàn tác",
            Tool::Fine => "Xong",
            Tool::Clear => "Bỏ chọn",
        },
        Act::Explorer => "Mở thành cửa sổ",
        Act::Take => "Giữ thứ vừa chép",
        Act::Gather => "Chép tất cả",
        Act::Stick(_) => "Ghim",
        Act::Drop(_) => "Bỏ khỏi khay",
        Act::More(_) => "Thêm",
        Act::Shape(n) => plans::name(usize::from(n)),
        Act::All => "Chọn tất cả",
        Act::Tidy => "Hoàn tác",
        Act::Do(menu::Deed::Place(n)) => arrange::BUTTONS[n as usize % 4].label(),
        _ => "",
    }
}
/// All pages of the control panel are of one size, so that only what is written
/// on it changes.
pub(super) const CONTROL: [i32; 2] = [368, 392];
impl Board {
    /// The whole bar is the handle. The number stands where the ink is legible.
    fn slider(&mut self, at: Cell, value: u8, glyph: &str, act: Act) {
        let [x, y, w, h] = at;
        self.fill(at, CARD.min(h / 2), LIGHT, 0.13);
        let full = h + (w - h) * value.min(100) as i32 / 100;
        self.fill([x, y, full, h], CARD.min(h / 2), WHITE, 0.94);
        if !glyph.is_empty() {
            self.text([x + 4, y, 34, h], pen(16, DARK).glyph(), glyph);
        }
        let label = format!("{value}%");
        if w - full > 52 {
            self.text([x + w - 60, y, 48, h], pen(14, WHITE).bold().right(), label);
        } else {
            let ink = pen(14, DARK).bold().right();
            self.text([x + full - 60, y, 46, h], ink, label);
        }
        self.spot(at, CARD.min(h / 2), act);
    }
    /// Way back, name of the page and, for a radio, its switch.
    fn head(&mut self, title: &str, switch: Option<(bool, Act)>) {
        self.text([12, 12, 36, 36], pen(16, WHITE).glyph(), "\u{e76b}");
        self.spot([12, 12, 36, 36], CHIP, Act::Sub(0));
        self.text([54, 12, 220, 36], pen(20, WHITE).bold(), title);
        if let Some((on, act)) = switch {
            self.switch([306, 18], on);
            self.spot([300, 12, 56, 36], CHIP, act);
            self.is(Is::Switch(on));
        }
    }
    /// The two languages, at the end of a title. Each is called what it calls itself.
    fn tongues(&mut self) {
        let english = crate::words::english();
        self.fill([264, 14, 88, 32], CHIP, LIGHT, 0.09);
        for (x, name, on, id) in [(266, "VI", !english, 151), (309, "EN", english, 152)] {
            let at = [x, 16, 41, 28];
            if on {
                self.fill(at, CHIP - 2, LIGHT, 0.96);
            }
            let ink = pen(12, if on { DARK } else { GREY }).bold().mid();
            self.text(at, ink, name);
            self.spot(at, CHIP - 2, Act::Style(id));
            self.is(Is::Choice(on));
        }
    }
    fn switch(&mut self, [x, y]: [i32; 2], on: bool) {
        self.fill([x, y, 44, 24], 12, LIGHT, if on { 0.96 } else { 0.18 });
        let (left, ink) = if on { (x + 23, DARK) } else { (x + 3, WHITE) };
        self.fill([left, y + 3, 18, 18], 9, ink, 0.96);
    }
    /// One line of a list: glyph, name, what is to be said about it.
    fn line(
        &mut self,
        y: i32,
        (glyph, name, note): (&str, &str, &str),
        on: bool,
        act: Option<Act>,
    ) {
        let at = [16, y, 336, 42];
        if on {
            self.pane(at, CHIP);
        }
        let ink = if act.is_some() || on { WHITE } else { GREY };
        self.text([24, y, 32, 42], pen(16, ink).glyph(), glyph);
        self.text([64, y, 182, 42], pen(14, ink).bold(), name);
        let sign = note.starts_with(|c| ('\u{e000}'..='\u{f8ff}').contains(&c));
        if sign {
            self.text([308, y, 36, 42], pen(16, WHITE).glyph(), note);
        } else {
            self.text([230, y, 112, 42], pen(12, GREY).right(), note);
        }
        if let Some(act) = act {
            self.spot(at, CHIP, act);
        }
    }
    /// Some choices side by side, one of which is taken.
    fn choice(&mut self, y: i32, glyph: &str, list: &[(&str, bool, Act)]) {
        self.text([18, y, 36, 40], pen(16, GREY).glyph(), glyph);
        let n = list.len().max(1) as i32;
        let whole = [62, y, 290, 40];
        self.fill(whole, CARD, LIGHT, 0.09);
        let w = (whole[2] - 6) / n;
        for (i, (name, on, act)) in list.iter().enumerate() {
            let at = [65 + i as i32 * w, y + 3, w, 34];
            if *on {
                self.fill(at, CHIP, LIGHT, 0.96);
            }
            let ink = pen(14, if *on { DARK } else { WHITE });
            self.text(at, ink.bold().mid(), *name);
            self.spot(at, CHIP, *act);
            self.is(Is::Choice(*on));
        }
    }
    /// Something that is missing, in the middle of an empty page.
    fn blank(&mut self, glyph: &str, line: &str) {
        self.text([16, 142, 336, 44], pen(26, 0x878787).glyph(), glyph);
        self.text([16, 190, 336, 26], pen(14, GREY).mid(), line);
    }
}
fn bars(n: u8) -> &'static str {
    ["\u{e872}", "\u{e872}", "\u{e873}", "\u{e874}", "\u{e701}"][n.min(4) as usize]
}
/// Lines of a list that fit under the head of a page.
const LINES: usize = 7;
/// Pages of the longest list, for the wheel.
pub(super) fn list_pages(k: &Look) -> usize {
    let n = match k.sub {
        1 => k.machine.nets.len(),
        2 => k.machine.gadgets.len(),
        _ => 0,
    };
    n.div_ceil(LINES).max(1)
}
fn wifi(s: &State, k: &Look) -> Board {
    use crate::system::Reach;
    let mut b = Board::default();
    let m = &k.machine;
    if let Some((name, n)) = &k.secret {
        b.head(name, None);
        b.text([16, 104, 336, 30], pen(26, WHITE).glyph(), "\u{e72e}");
        let field = [48, 154, 272, 44];
        b.fill(field, CARD, LIGHT, 0.13);
        let shown = if *n == 0 {
            "Mật khẩu".into()
        } else {
            "•".repeat((*n).min(24))
        };
        let ink = if *n == 0 { GREY } else { WHITE };
        b.text([62, 154, 244, 44], pen(14, ink), shown);
        let ready = *n >= 8;
        b.chip([48, 210, 272, 40], "Nối", ready, Act::Join);
        let note = "Chỉ Windows giữ mật khẩu này";
        b.text([48, 262, 272, 24], pen(12, GREY).mid(), note);
        return b;
    }
    b.head("Wi-Fi", m.wifi.map(|on| (on, Act::Wifi(!on))));
    match (m.wifi, m.reach) {
        (None, Reach::Missing) => b.blank("\u{eb5e}", "Máy này không có Wi-Fi"),
        (Some(false), _) => b.blank("\u{eb5e}", "Wi-Fi đang tắt"),
        (_, Reach::Denied) => {
            b.blank("\u{e81d}", "Windows cần quyền vị trí để hiện mạng");
            let act = Act::Open("ms-settings:privacy-location");
            b.chip([94, 230, 180, 36], "Mở quyền", true, act);
        }
        _ if m.nets.is_empty() => b.blank("\u{e701}", "Đang tìm mạng"),
        _ => {}
    }
    let page = k.page.min(list_pages(k) - 1) * LINES;
    for (i, n) in m.nets.iter().enumerate().skip(page).take(LINES) {
        let hidden = format!("Mạng {}", i + 1);
        let name = if s.share { &hidden } else { &own(&n.name) };
        let note = if m.joining.as_ref() == Some(&n.name) {
            "Đang nối"
        } else if m.refused.as_ref() == Some(&n.name) {
            "Không nối được"
        } else if n.on {
            "\u{e8fb}"
        } else if n.known {
            "Đã lưu"
        } else if n.office || n.locked {
            "\u{e72e}"
        } else {
            "Mở"
        };
        let act = if n.on {
            Act::Leave
        } else if n.office {
            Act::Open("ms-settings:network-wifi")
        } else {
            Act::Net(i as u8)
        };
        let y = 58 + (i - page) as i32 * 46;
        b.line(y, (bars(n.bars), name, note), n.on, Some(act));
    }
    b
}
fn blue(s: &State, k: &Look) -> Board {
    let mut b = Board::default();
    let m = &k.machine;
    b.head("Bluetooth", m.blue.map(|on| (on, Act::Blue(!on))));
    match m.blue {
        None => b.blank("\u{e702}", "Máy này không có Bluetooth"),
        Some(false) => b.blank("\u{e702}", "Bluetooth đang tắt"),
        Some(true) if m.gadgets.is_empty() => b.blank("\u{e702}", "Chưa có thiết bị nào"),
        _ => {}
    }
    let page = k.page.min(list_pages(k) - 1) * (LINES - 1);
    for (i, g) in m.gadgets.iter().enumerate().skip(page).take(LINES - 1) {
        let hidden = format!("Thiết bị {}", i + 1);
        let name = if s.share { &hidden } else { &own(&g.name) };
        let note = match (g.busy, g.on, g.paired) {
            (true, ..) => "Chờ một chút",
            (_, true, _) => "\u{e8fb}",
            (.., false) if m.refused.as_ref() == Some(&g.name) => "Không ghép được",
            (.., false) => "Ghép đôi",
            _ if g.sound => "Nối",
            _ => "Đã ghép",
        };
        let glyph = if g.sound { "\u{e7f6}" } else { "\u{e702}" };
        // Other things than headphones connect by themselves when touched.
        let act = (g.sound || !g.paired).then_some(Act::Gadget(i as u8));
        let y = 58 + (i - page) as i32 * 46;
        b.line(y, (glyph, name, note), g.on, act);
    }
    if m.blue == Some(true) {
        let label = if m.seeking {
            "Đang tìm…"
        } else {
            "Tìm thiết bị"
        };
        b.chip([16, 338, 336, 38], label, false, Act::Seek);
    }
    b
}
/// Programs with a volume of their own that fit on the page.
pub(super) const VOICES: usize = 4;
fn sound(s: &State, k: &Look) -> Board {
    let mut b = Board::default();
    b.head("Âm thanh", None);
    let mut y = 56;
    for (i, o) in k.machine.outputs.iter().enumerate().take(3) {
        let glyph = if o.head { "\u{e7f6}" } else { "\u{e7f5}" };
        let note = if o.on { "\u{e8fb}" } else { "" };
        b.line(
            y,
            (glyph, &own(&o.name), note),
            o.on,
            Some(Act::Out(i as u8)),
        );
        y += 44;
    }
    y += 6;
    if let Some(n) = k.level {
        b.slider([16, y, 336, 38], n, speaker(n), Act::Level);
        y += 48;
    }
    let room = ((384 - y) / 40).max(0) as usize;
    for (i, (name, level, mute)) in k.voices.iter().enumerate().take(room.min(VOICES)) {
        let glyph = if *mute { "\u{e74f}" } else { "\u{e767}" };
        b.text(
            [18, y, 32, 32],
            pen(16, if *mute { GREY } else { WHITE }).glyph(),
            glyph,
        );
        b.spot([18, y, 32, 32], CHIP, Act::Hush(i as u8));
        let hidden = format!("Ứng dụng {}", i + 1);
        let name = if s.share { &hidden } else { &own(name) };
        b.text([56, y, 104, 32], pen(14, WHITE), name);
        b.slider([168, y, 184, 32], *level, "", Act::Voice(i as u8));
        y += 40;
    }
    b
}
fn screen(s: &State, k: &Look) -> Board {
    let mut b = Board::default();
    let m = &k.machine;
    let word = |[w, h]: [u32; 2]| format!("{w} × {h}");
    if let Some(left) = k.trial {
        b.head("Giữ độ phân giải này?", None);
        b.text(
            [16, 108, 336, 56],
            pen(40, WHITE).bold().mid(),
            left.to_string(),
        );
        let line = format!("{} · hết giờ sẽ trở lại như cũ", word(m.size));
        b.text([16, 170, 336, 26], pen(14, GREY).mid(), line);
        b.chip([16, 224, 164, 40], "Trở lại", false, Act::Hold(false));
        b.chip([188, 224, 164, 40], "Giữ", true, Act::Hold(true));
        return b;
    }
    b.head("Màn hình và nguồn", None);
    if let Some(n) = s.battery {
        let at = [262, 12, 90, 36];
        b.text(at, pen(14, WHITE).bold().right(), format!("{n}%"));
    }
    let several = k.screens.len() > 1;
    let step = if several { 46 } else { 50 };
    let mut y = 62;
    if let Some(n) = m.light {
        b.slider([16, y, 336, 38], n, "\u{e706}", Act::Light);
        y += step;
    }
    if m.rates.len() > 1 {
        let words: Vec<_> = m.rates.iter().map(|n| format!("{n} Hz")).collect();
        let list: Vec<_> = m
            .rates
            .iter()
            .zip(&words)
            .map(|(n, word)| (&**word, *n == m.rate, Act::Rate(*n)))
            .collect();
        b.choice(y, "\u{e916}", &list);
        y += step;
    }
    if m.sizes.len() > 1 {
        let words: Vec<_> = m.sizes.iter().map(|s| word(*s)).collect();
        let list: Vec<_> = m
            .sizes
            .iter()
            .zip(&words)
            .map(|(s, word)| (&**word, *s == m.size, Act::Size(s[0], s[1])))
            .collect();
        b.choice(y, "\u{e740}", &list);
        y += step;
    }
    if let Some(now) = m.mode {
        let list = [("Tiết kiệm", 0), ("Cân bằng", 1), ("Nhanh", 2)]
            .map(|(name, n)| (name, n == now, Act::Mode(n)));
        b.choice(y, "\u{e945}", &list);
        y += step;
    }
    if several {
        // Small screens. The strip lies on one of them, and smoke on all of them.
        b.text([18, y, 36, 40], pen(16, GREY).glyph(), "\u{e7f4}");
        for (i, here) in k.screens.iter().enumerate().take(4) {
            let at = [62 + i as i32 * 58, y + 3, 50, 34];
            b.fill(at, 6, LIGHT, if *here { 0.96 } else { 0.16 });
            let line = [at[0] + 12, at[1] + 26, 26, 3];
            b.fill(
                line,
                1,
                if *here { DARK } else { LIGHT },
                if *here { 0.9 } else { 0.30 },
            );
            b.spot(at, 6, Act::Home(i as u8));
            b.is(Is::Choice(*here));
        }
        b.switch([306, y + 8], k.style.rooms);
        b.spot([300, y, 56, 40], CHIP, Act::Style(148));
        b.is(Is::Switch(k.style.rooms));
    }
    for (x, name, uri) in [
        (16, "\u{e708}", "ms-settings:nightlight"),
        (188, "\u{e7f4}", "ms-settings:display"),
    ] {
        b.chip([x, 338, 164, 38], name, false, Act::Open(uri));
    }
    b
}
fn looks(k: &Look) -> Board {
    let mut b = Board::default();
    b.head("Diện mạo", None);
    b.tongues();
    let v = &k.style;
    let row = |names: [&'static str; 3], now: u8, first: u16, turn: [u8; 3]| {
        std::array::from_fn::<_, 3, _>(|i| {
            let n = turn[i];
            (names[i], n == now, Act::Style(first + n as u16))
        })
    };
    let motion = row(["Mượt", "Tiết kiệm", "Tĩnh"], v.motion, 136, [1, 2, 0]);
    b.choice(54, "\u{ec4a}", &motion);
    b.choice(
        98,
        "\u{e753}",
        &row(["Lặng gió", "Gió nhẹ", "Gió mạnh"], v.wind, 144, [0, 1, 2]),
    );
    b.choice(
        142,
        "\u{e790}",
        &row(["Gốc", "Khối", "Bạc"], v.dock, 140, [0, 1, 2]),
    );
    for (i, (glyph, name, on, id)) in [
        ("\u{e8a3}", "Phóng to biểu tượng dưới tay", v.magnify, 135),
        ("\u{e73f}", "Dock nhỏ", v.compact, 134),
        ("\u{e9d9}", "Hạn mức AI trên dải", v.limits, 133),
        ("\u{e8a0}", "Chỉ hiện dock", v.alone, 139),
        ("\u{e917}", "Giờ ở mép trên khi bị che", v.clock, 147),
        ("\u{e765}", "Phím Windows mở phần của Aether", v.key, 149),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 187 + i as i32 * 33;
        b.text([18, y, 36, 32], pen(16, GREY).glyph(), glyph);
        b.text([64, y, 230, 32], pen(14, WHITE), name);
        b.switch([306, y + 4], on);
        b.spot([16, y, 340, 32], CHIP, Act::Style(id));
        b.is(Is::Switch(on));
    }
    b
}
fn leave(k: &Look) -> Board {
    let mut b = Board::default();
    b.head("Phiên làm việc", None);
    for (i, (glyph, name, act)) in [
        ("\u{e72e}", "Khóa", Act::Session(0)),
        ("\u{e708}", "Ngủ", Act::Session(1)),
        ("\u{e77b}", "Đăng xuất", Act::Session(2)),
        ("\u{e777}", "Khởi động lại", Act::Session(3)),
        ("\u{e7e8}", "Tắt máy", Act::Session(4)),
        ("\u{e8bb}", "Về Windows", Act::Exit),
    ]
    .into_iter()
    .enumerate()
    {
        let i = i as i32;
        let at = [16 + i % 2 * 172, 60 + i / 2 * 106, 164, 98];
        let sure = k.sure == Some(act);
        b.fill(at, CARD, LIGHT, if sure { 0.96 } else { 0.075 });
        let ink = if sure { DARK } else { WHITE };
        let [x, y, w, _] = at;
        b.text([x, y + 16, w, 36], pen(20, ink).glyph(), glyph);
        let word = if sure { "Nhấn lần nữa" } else { name };
        b.text([x, y + 56, w, 24], pen(14, ink).bold().mid(), word);
        b.spot(at, CARD, act);
    }
    b
}
fn speaker(n: u8) -> &'static str {
    match n {
        0 => "\u{e74f}",
        1..=32 => "\u{e993}",
        33..=66 => "\u{e994}",
        _ => "\u{e767}",
    }
}
pub(super) fn controls(s: &State, k: &Look) -> Board {
    let page = match k.sub {
        0 => first(s, k),
        1 => wifi(s, k),
        2 => blue(s, k),
        3 => sound(s, k),
        4 => screen(s, k),
        5 => looks(k),
        10 => guests(k),
        11 => hello(k),
        _ => leave(k),
    };
    Board {
        size: CONTROL,
        ..page
    }
}
/// What a new user sees once: which sky, and three things worth to know.
fn hello(k: &Look) -> Board {
    let mut b = Board::default();
    b.text([20, 14, 238, 32], pen(20, WHITE).bold(), "Chọn bầu trời");
    b.tongues();
    for i in 0..5 {
        let at = match i {
            0 | 1 => [16 + i * 172, 54, 164, 86],
            _ => [16 + (i - 2) * 114, 148, 108, 86],
        };
        let on = i == k.scene as i32;
        let (ink, power) = if on { (WHITE, 0.96) } else { (LIGHT, 0.10) };
        b.fill(at, CARD, ink, power);
        let [x, y, w, h] = at;
        b.marks
            .push(Mark::View([x + 2, y + 2, w - 4, h - 4], CARD - 2, i as u8));
        b.spot(at, CARD, Act::Scene(i as u8));
        b.is(Is::Choice(on));
    }
    for (i, (glyph, key, what)) in [
        ("\u{e8a9}", "Phím Win", "Ứng dụng"),
        ("\u{e927}", "Kéo ánh sáng", "Tới chỗ khác"),
        ("\u{e8c8}", "Win V", "Khay tạm"),
    ]
    .into_iter()
    .enumerate()
    {
        let at = [16 + i as i32 * 114, 242, 108, 88];
        b.pane(at, CARD);
        let [x, y, w, _] = at;
        b.text([x, y + 8, w, 30], pen(20, WHITE).glyph(), glyph);
        b.text([x, y + 40, w, 20], pen(14, WHITE).bold().mid(), key);
        b.text([x, y + 61, w, 18], pen(12, GREY).mid(), what);
    }
    let go = [16, 338, 336, 38];
    b.fill(go, CARD, LIGHT, 0.96);
    b.text(go, pen(14, DARK).bold().mid(), "Bắt đầu");
    b.spot(go, CARD, Act::Page(17));
    b
}
/// How many icons of the tray one page has.
pub(super) const GUESTS: usize = 30;
/// The tray: icons as they are, what they are called below them.
fn guests(k: &Look) -> Board {
    let mut b = Board::default();
    b.head("Khay hệ thống", None);
    let pages = k.guests.len().div_ceil(GUESTS).max(1);
    let page = k.page.min(pages - 1);
    if k.guests.is_empty() {
        b.text([16, 150, 336, 40], pen(26, 0x878787).glyph(), "\u{e70e}");
        let words = "Chưa có ứng dụng nào ở khay";
        b.text([16, 194, 336, 26], pen(14, GREY).mid(), words);
    }
    // A few of them have room for their names.
    let all = k.guests.iter().enumerate();
    if k.guests.len() <= 6 {
        for (n, (serial, name)) in all {
            let at = [16, 60 + n as i32 * 46, 336, 42];
            b.pane(at, CARD);
            b.marks.push(Mark::Icon(n, 28, at[1] + 9, 24, true));
            b.text([64, at[1], 276, 42], pen(14, WHITE), own(name));
            b.spot(at, CARD, Act::Guest(*serial));
        }
        return b;
    }
    for (n, (serial, _)) in all.skip(page * GUESTS).take(GUESTS) {
        let i = (n % GUESTS) as i32;
        let at = [16 + i % 6 * 57, 60 + i / 6 * 55, 51, 49];
        b.pane(at, CARD);
        b.marks
            .push(Mark::Icon(n, at[0] + 13, at[1] + 12, 25, true));
        b.spot(at, CARD, Act::Guest(*serial));
    }
    // The name of the one under the hand.
    let wide = if pages > 1 { 246 } else { 328 };
    b.text([20, 342, wide, 36], pen(14, GREY), &*k.hint);
    if pages > 1 {
        for (x, glyph, act) in [
            (274, "\u{e76b}", Act::Turn(-1)),
            (316, "\u{e76c}", Act::Turn(1)),
        ] {
            b.text([x, 342, 36, 36], pen(12, WHITE).glyph(), glyph);
            b.spot([x, 342, 36, 36], CHIP, act);
        }
    }
    b
}
fn first(s: &State, k: &Look) -> Board {
    let mut b = Board::default();
    let links = &s.links.now;
    let wired = links.net.is_some() && links.bars.is_none();
    // Two things have something to say. Their value is their name.
    let net = match &links.net {
        None => "Chưa kết nối",
        Some(_) if s.share => "Đã kết nối",
        Some(name) => name,
    };
    let power = s.battery.map_or("Điện lưới".into(), |n| format!("{n}%"));
    let cell = s.battery.map_or('\u{e83e}', |n| {
        char::from_u32(0xe850 + (n as u32 + 5) / 10).unwrap_or('\u{e83f}')
    });
    let page = if wired {
        Act::Open("ms-settings:network-ethernet")
    } else {
        Act::Sub(1)
    };
    let large = [
        (links.glyph(), net, links.net.is_some(), page),
        (&*cell.to_string(), &*power, false, Act::Sub(4)),
    ];
    for (i, (glyph, value, on, act)) in large.into_iter().enumerate() {
        let at = [16 + i as i32 * 172, 16, 164, 54];
        b.pane(at, CARD);
        let chip = [at[0] + 10, 26, 34, 34];
        b.fill(chip, CHIP, LIGHT, if on { 0.96 } else { 0.13 });
        b.text(chip, pen(16, if on { DARK } else { WHITE }).glyph(), glyph);
        b.text([at[0] + 54, 16, 102, 54], pen(14, WHITE).bold(), value);
        b.spot(at, CARD, act);
    }
    let blue = links.bluetooth == Some(true);
    let tools = [
        ("\u{e702}", blue, Act::Sub(2)),
        ("\u{e7f6}", false, Act::Sub(3)),
        ("\u{e771}", false, Act::Sub(5)),
        ("\u{e708}", s.inbox.quiet, Act::Quiet),
        ("\u{e722}", false, Act::Page(11)),
        ("\u{e7b8}", false, Act::Page(KEEP)),
        ("\u{e8a9}", false, Act::Page(DESKS)),
        ("\u{e9d2}", false, Act::Page(23)),
    ];
    for (i, (glyph, on, act)) in tools.into_iter().enumerate() {
        let at = [16 + i as i32 % 4 * 86, [78, 284][i / 4], 78, 46];
        if on {
            b.fill(at, CARD, LIGHT, 0.96);
        } else {
            b.pane(at, CARD);
        }
        b.text(at, pen(20, if on { DARK } else { WHITE }).glyph(), glyph);
        b.spot(at, CARD, act);
        if act == Act::Quiet {
            b.is(Is::Switch(on));
        }
    }
    let bar = [16, 132, 336, 38];
    if let Some(n) = k.level {
        b.slider(bar, n, speaker(n), Act::Level);
    } else {
        b.fill(bar, CARD, LIGHT, 0.13);
        b.text(bar, pen(14, GREY).mid(), "Không có đầu ra âm thanh");
    }
    // A screen on a cable has no light of its own that Windows could change.
    if let Some(n) = k.machine.light {
        b.slider([16, 178, 336, 38], n, "\u{e706}", Act::Light);
    } else if let Some(now) = k.machine.mode {
        let w = 336 / 3;
        b.fill([16, 178, 336, 38], CARD, LIGHT, 0.09);
        for (i, glyph) in ["\u{e8be}", "\u{e945}", "\u{ec4a}"].into_iter().enumerate() {
            let at = [16 + i as i32 * w, 178, w, 38];
            let on = i as u8 == now;
            if on {
                b.fill(at, CARD, LIGHT, 0.96);
            }
            b.text(at, pen(16, if on { DARK } else { WHITE }).glyph(), glyph);
            b.spot(at, CARD, Act::Mode(i as u8));
            b.is(Is::Choice(on));
        }
    }
    // The scenes of the smoke, each as what it looks like.
    for i in 0..5 {
        let at = [16 + i * 69, 226, 60, 50];
        let on = i == k.scene as i32;
        b.fill(
            at,
            CARD,
            if on { WHITE } else { LIGHT },
            if on { 0.96 } else { 0.10 },
        );
        let [x, y, w, h] = at;
        b.marks
            .push(Mark::View([x + 2, y + 2, w - 4, h - 4], CARD - 2, i as u8));
        b.spot(at, CARD, Act::Scene(i as u8));
        b.is(Is::Choice(on));
    }
    b.text([20, 342, 200, 36], pen(14, GREY), &*k.hint);
    let mut x = 316;
    for (glyph, act) in [
        ("\u{e7e8}", Act::Sub(6)),
        ("\u{e713}", Act::Open("ms-settings:")),
        ("\u{e70e}", if k.hosts { Act::Sub(10) } else { Act::Tray }),
    ] {
        if act == Act::Tray && !k.bridge {
            continue;
        }
        b.text([x, 342, 36, 36], pen(16, GREY).glyph(), glyph);
        b.spot([x, 342, 36, 36], CHIP, act);
        x -= 42;
    }
    b
}

// --------------------------------------------------------------- island --
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Shown {
    #[default]
    Nothing,
    /// Waits while a window covers the desktop.
    Rest {
        glyph: &'static str,
        words: String,
    },
    Level(u8),
    Song {
        title: String,
        artist: String,
        playing: bool,
    },
    Note {
        glyph: &'static str,
        brand: Option<usize>,
        title: String,
        under: String,
        /// Glyph of what pressing it does.
        sign: &'static str,
        act: Act,
    },
}
/// The lines that decide how wide it becomes.
pub(super) fn words(shown: &Shown) -> Vec<(i32, &str)> {
    match shown {
        Shown::Rest { words, .. } => vec![(14, words)],
        Shown::Song { title, artist, .. } => vec![(14, title), (12, artist)],
        Shown::Note { title, under, .. } => vec![(14, title), (12, under)],
        _ => vec![],
    }
}
pub(super) fn song(s: &State) -> Option<Shown> {
    if s.song.is_empty() || s.share {
        return None;
    }
    let title = s.song.split("  ·  ").next().unwrap_or(&s.song);
    Some(Shown::Song {
        title: title.into(),
        artist: s.track_info.artist.clone(),
        playing: s.playing,
    })
}
pub(super) fn day(s: &State) -> Shown {
    let unread = s.inbox.unread();
    Shown::Note {
        glyph: "\u{e787}",
        brand: None,
        title: s.date.replace("   ·   ", ", "),
        under: match unread {
            0 => "Không có gì mới".into(),
            n => format!("{n} thông báo"),
        },
        sign: "\u{e76c}",
        act: Act::Page(20),
    }
}
pub(super) fn rest(s: &State, now: Instant) -> Shown {
    let left = s.countdown.left(now).filter(|n| *n > 0);
    let glyph = match left {
        Some(_) => "\u{e916}",
        None if s.inbox.unread() > 0 => "\u{ea8f}",
        None if s.playing && !s.share => "\u{e8d6}",
        None => "",
    };
    Shown::Rest {
        glyph,
        words: left.map_or_else(|| s.time.clone(), clock),
    }
}
/// How a new note arrives, and for how many seconds. None for what nobody
/// wants to be told now.
pub(super) fn arrival(s: &State, id: u64, now: Instant) -> Option<(Shown, f32)> {
    use inbox::Source;
    let note = s.inbox.note(id)?;
    let feed = &s.inbox.feed;
    let toast = feed.find(note.source);
    let code = toast.and_then(|t| t.code());
    let known = matches!(note.source, Source::Windows(..));
    if s.inbox.quiet && code.is_none() || known && code.is_none() && feed.pulse(now).is_none() {
        return None;
    }
    let mut glyph = "\u{ea8f}";
    let mut brand = None;
    let mut sign = "\u{e76c}";
    let (mut title, mut under) = (note.text.clone(), String::new());
    let mut act = Act::Note(id);
    let mut stay = 5.;
    match note.source {
        Source::Clock => glyph = "\u{e916}",
        Source::Attention(_) => {
            glyph = "\u{e737}";
            under = "Đang gọi bạn".into();
        }
        Source::Agent(tool, asks) => {
            brand = Some(tool as usize);
            stay = if asks { 9. } else { 6. };
        }
        Source::Guest(_) => {
            glyph = "\u{e8bd}";
            if let Some((what, more)) = note.text.split_once("  ·  ") {
                (title, under) = (own(what), own(more));
            }
        }
        Source::Signal => {
            brand = ["Codex", "Claude", "Antigravity"]
                .iter()
                .position(|n| note.text.starts_with(n));
        }
        Source::Windows(..) => {
            let t = toast?;
            title = own(&t.title);
            under = match t.body.is_empty() {
                true => own(&t.app),
                false => own(&format!("{}  ·  {}", t.app, t.body)),
            };
            glyph = if t.mail() { "\u{e715}" } else { "\u{e8bd}" };
        }
    }
    if let Some((what, place)) = note.text.split_once("  ·  ").filter(|_| brand.is_some()) {
        (title, under) = (what.into(), own(place));
    }
    if let Some(code) = code {
        glyph = "\u{e8d7}";
        under = toast.map(|t| own(&t.app)).unwrap_or_default();
        title = crate::codes::spaced(&code);
        sign = "\u{e8c8}";
        act = Act::Code(id);
        stay = 12.;
    }
    if s.share {
        title = if act == Act::Code(id) {
            "Mã mới"
        } else {
            "Thông báo mới"
        }
        .into();
        under.clear();
    }
    let shown = Shown::Note {
        glyph,
        brand,
        title,
        under,
        sign,
        act,
    };
    Some((shown, stay))
}
pub(super) fn island_size(k: &Look) -> [i32; 2] {
    let text = k.island.1;
    match &k.island.0 {
        Shown::Nothing => [30, 30],
        Shown::Rest { glyph, .. } => [text + if glyph.is_empty() { 32 } else { 56 }, 30],
        Shown::Level(_) => [248, 38],
        Shown::Song { .. } => [(text + 60 + 124).clamp(260, 420), 58],
        Shown::Note { .. } => [(text + 60 + 50).clamp(190, 420), 58],
    }
}
pub(super) fn island(k: &Look) -> Board {
    let mut b = Board {
        size: portals_canvas(),
        ..Default::default()
    };
    let [w, h] = island_size(k);
    let x = (b.size[0] - w) / 2;
    let two = |b: &mut Board, title: &str, under: &str, room: i32| {
        let alone = under.is_empty();
        let at = [
            x + 58,
            if alone { 0 } else { 10 },
            room,
            if alone { h } else { 20 },
        ];
        b.text(at, pen(14, WHITE).bold(), title);
        b.text([x + 58, 30, room, 18], pen(12, GREY), under);
    };
    match &k.island.0 {
        Shown::Nothing => {}
        Shown::Rest { glyph, words } => {
            let off = if glyph.is_empty() { 0 } else { 24 };
            b.text([x + 14, 0, 20, h], pen(14, GREY).glyph(), *glyph);
            b.text(
                [x + 15 + off, 0, k.island.1 + 4, h],
                pen(14, WHITE).bold(),
                &**words,
            );
        }
        Shown::Level(n) => {
            b.text([x + 10, 0, 30, h], pen(16, WHITE).glyph(), speaker(*n));
            b.gauge([x + 46, h / 2 - 3, 140, 6], Some(*n));
            b.text(
                [x + 190, 0, 44, h],
                pen(14, WHITE).bold().right(),
                format!("{n}%"),
            );
        }
        Shown::Song {
            title,
            artist,
            playing,
        } => {
            b.fill([x + 11, 11, 36, 36], 18, LIGHT, 0.13);
            b.text([x + 11, 11, 36, 36], pen(16, WHITE).glyph(), "\u{e8d6}");
            two(&mut b, title, artist, w - 58 - 122);
            let play = if *playing { "\u{e769}" } else { "\u{e768}" };
            for (i, (glyph, id)) in [("\u{e892}", 43), (play, 41), ("\u{e893}", 42)]
                .into_iter()
                .enumerate()
            {
                let at = [x + w - 118 + i as i32 * 36, 11, 36, 36];
                b.text(at, pen(16, WHITE).glyph(), glyph);
                b.spot(at, 18, Act::Page(id));
            }
        }
        Shown::Note {
            glyph,
            brand,
            title,
            under,
            sign,
            act,
        } => {
            b.fill([x + 11, 11, 36, 36], 18, LIGHT, 0.13);
            match brand {
                Some(n) => b.marks.push(Mark::Brand(*n, x + 20, 20, 18, WHITE)),
                None => b.text([x + 11, 11, 36, 36], pen(16, WHITE).glyph(), *glyph),
            }
            two(&mut b, title, under, w - 58 - 48);
            let at = [x + w - 47, 11, 36, 36];
            b.text(at, pen(14, WHITE).glyph(), *sign);
            b.spot([x + 5, 5, w - 10, h - 10], 24, *act);
        }
    }
    b
}
fn portals_canvas() -> [i32; 2] {
    super::island::CANVAS
}

// --------------------------------------------------------------- vitals --
pub(super) fn vitals(k: &Look) -> Board {
    use crate::vitals::bytes;
    let mut b = Board {
        size: [440, 508],
        ..Default::default()
    };
    match k.sub {
        0 => {}
        8 => return boot(k, b),
        9 => return services(k, b),
        _ => return ledger(k, b),
    }
    let v = &k.vitals;
    let percent = |i: usize| {
        if v.ready {
            format!("{}%", v.last(i))
        } else {
            "–".into()
        }
    };
    let names = [
        ("\u{e950}", "CPU".to_owned(), percent(0)),
        ("\u{e964}", format!("RAM {}", bytes(v.ram.0)), percent(1)),
        ("\u{f211}", "GPU".to_owned(), percent(2)),
        ("\u{f1cb}", "Mỗi giây".to_owned(), bytes(v.down + v.up)),
    ];
    for (i, ((glyph, name, value), line)) in names.into_iter().zip(&v.lines).enumerate() {
        let i = i as i32;
        let [x, y] = [16 + i % 2 * 208, 16 + i / 2 * 112];
        b.pane([x, y, 200, 104], CARD);
        b.text([x + 8, y + 8, 28, 30], pen(16, GREY).glyph(), glyph);
        b.text([x + 40, y + 8, 84, 30], pen(12, GREY), name);
        b.text(
            [x + 92, y + 8, 96, 30],
            pen(20, WHITE).bold().right(),
            value,
        );
        b.marks
            .push(Mark::Graph([x + 12, y + 44, 176, 48], line.clone()));
    }
    b.spot([224, 16, 200, 104], CARD, Act::Sub(7));
    // What has no graph, in one line.
    b.pane([16, 240, 408, 44], CARD);
    let up = crate::usage::until(v.uptime as i64, 0);
    let power = v.cell.map_or("Điện lưới".into(), |c| {
        let watts = c.power as f32 / 1000.;
        let word = format!("{watts:+.1} W").replace('.', ",");
        if c.power == 0 {
            "Đầy pin".into()
        } else {
            word
        }
    });
    for (i, (glyph, word)) in [
        ("\u{eda2}", format!("{}/s", bytes(v.disk))),
        ("\u{e83f}", power),
        ("\u{e81c}", up),
    ]
    .into_iter()
    .enumerate()
    {
        let x = [24, 148, 262][i];
        b.text([x, 240, 28, 44], pen(16, GREY).glyph(), glyph);
        b.text(
            [x + 34, 240, [84, 74, 122][i], 44],
            pen(14, WHITE).bold(),
            word,
        );
    }
    for (i, t) in v.tasks.iter().enumerate() {
        let y = 294 + i as i32 * 32;
        b.text([28, y, 200, 32], pen(14, WHITE), own(&t.name));
        b.text([232, y, 90, 32], pen(12, GREY).right(), bytes(t.memory));
        let cpu = format!("{},{}%", t.cpu / 10, t.cpu % 10);
        b.text([336, y, 76, 32], pen(14, WHITE).bold().right(), cpu);
    }
    let (fps, memory, cpu) = v.own;
    let own = format!(
        "Aether   {fps} hình/giây   {}   {},{}%",
        bytes(memory),
        cpu / 10,
        cpu % 10
    );
    let own = if k.hint.is_empty() { &own } else { &k.hint };
    b.text([28, 462, 340, 36], pen(12, GREY), own);
    b.text([384, 462, 36, 36], pen(16, GREY).glyph(), "\u{e9f5}");
    // Aether's own when it is there, otherwise the one of Windows.
    let more = crate::suite::exe().map_or("taskmgr.exe", |_| "aether:tasks");
    b.spot([384, 462, 36, 36], CHIP, Act::Open(more));
    b
}
/// Whose memory it is, and how that has changed since signing in.
/// A number for a name, so that a list may move under the hand between two presses.
pub(super) fn tag(name: &str) -> u32 {
    crc32fast::hash(name.as_bytes())
}
fn ledger(k: &Look, mut b: Board) -> Board {
    use crate::vitals::bytes;
    const ROWS: usize = 6;
    let v = &k.vitals;
    let away = &k.blown[k.blown.len().saturating_sub(3)..];
    for (i, (name, memory, lurks)) in away.iter().enumerate() {
        // Only a rim is left where a program was.
        let y = 140 + i as i32 * 39;
        b.fill([16, y, 408, 35], CHIP, LIGHT, 0.03);
        b.text([28, y, 150, 35], pen(14, GREY), own(name));
        let word = if *lurks {
            "còn chạy nền"
        } else {
            "đã thổi"
        };
        b.text([182, y, 136, 35], pen(12, GREY).right(), word);
        b.text([322, y, 58, 35], pen(12, GREY).right(), bytes(*memory));
        b.text([384, y, 32, 35], pen(16, WHITE).glyph(), "\u{e7a7}");
        b.spot([16, y, 408, 35], CHIP, Act::Recall(tag(name)));
    }
    b.head("RAM", None);
    let whole = format!("{} / {}", bytes(v.ram.0), bytes(v.ram.1));
    b.text([232, 12, 180, 36], pen(14, GREY).right(), whole);
    // One scale: programs, the kernel with its drivers, and what several of them
    // share, which Windows does not say whose it is.
    let apps: u64 = v.apps.iter().map(|a| a.memory).sum();
    let rest = v.ram.0.saturating_sub(apps + v.kernel);
    let parts = [
        ("Ứng dụng", apps, 0.92),
        ("Nhân Windows", v.kernel, 0.42),
        ("Dùng chung", rest, 0.20),
    ];
    b.pane([16, 58, 408, 72], CARD);
    b.fill([28, 72, 384, 8], 4, LIGHT, 0.08);
    let mut x = 28;
    for (i, (name, n, light)) in parts.into_iter().enumerate() {
        let w = (n as f64 / v.ram.1.max(1) as f64 * 384.).round() as i32;
        let w = w.min(412 - x);
        if w > 3 {
            b.fill([x, 72, w - 2, 8], 4, LIGHT, light);
        }
        x += w;
        let at = 28 + 132 * i as i32;
        b.fill([at, 101, 8, 8], 4, LIGHT, light);
        b.text([at + 14, 88, 114, 18], pen(12, GREY), name);
        b.text([at + 14, 105, 114, 20], pen(14, WHITE).bold(), bytes(n));
    }
    let most = v.apps.first().map_or(1, |a| a.memory.max(1));
    for (i, a) in v.apps.iter().take(ROWS - away.len()).enumerate() {
        let y = 140 + (i + away.len()) as i32 * 39;
        let act = Act::Blow(tag(&a.name));
        if k.light.contains(&a.name) {
            b.spot([16, y, 408, 35], CHIP, act);
        }
        if k.sure == Some(act) {
            b.fill([16, y, 408, 35], CHIP, LIGHT, 0.96);
            b.text([28, y, 200, 35], pen(14, DARK).bold(), own(&a.name));
            b.text(
                [232, y, 180, 35],
                pen(14, DARK).right(),
                "Bấm lần nữa để thổi",
            );
            continue;
        }
        // The heavier, the longer: one sees it before one reads it.
        let w = 40 + (a.memory as f64 / most as f64 * 368.) as i32;
        b.fill([16, y, w, 35], CHIP, LIGHT, 0.085);
        b.text([28, y, 150, 35], pen(14, WHITE), own(&a.name));
        let many = if a.count > 1 {
            format!("×{}", a.count)
        } else {
            String::new()
        };
        b.text([182, y, 44, 35], pen(12, GREY).right(), many);
        let old = v.first.as_ref().map(|f| {
            let one = f.apps.iter().find(|o| o.name == a.name);
            a.memory as i64 - one.map_or(0, |o| o.memory as i64)
        });
        // Small changes are the breath of a program.
        if let Some(d) = old.filter(|d| d.abs() >= 32 << 20) {
            let sign = if d < 0 { "−" } else { "+" };
            let word = format!("{sign}{}", bytes(d.unsigned_abs()));
            b.text([232, y, 86, 35], pen(12, GREY).right(), word);
        }
        b.text(
            [322, y, 90, 35],
            pen(14, WHITE).bold().right(),
            bytes(a.memory),
        );
    }
    b.text([28, 380, 300, 34], pen(14, WHITE), "Khởi động cùng máy");
    b.text([384, 380, 32, 34], pen(12, GREY).glyph(), "\u{e76c}");
    b.spot([16, 380, 408, 34], CHIP, Act::Sub(8));
    b.text(
        [28, 416, 300, 34],
        pen(14, WHITE),
        "Nhường chỗ khi bị khuất",
    );
    let many = match k.eased.len() {
        0 => String::new(),
        n => format!("{n}"),
    };
    b.text([300, 416, 60, 34], pen(12, GREY).right(), many);
    b.switch([366, 421], k.style.yields);
    b.spot([16, 416, 408, 34], CHIP, Act::Style(150));
    b.is(Is::Switch(k.style.yields));
    let foot = match &v.first {
        _ if !k.hint.is_empty() => k.hint.clone(),
        Some(f) => format!(
            "{} phút sau khi đăng nhập: {}, {} tiến trình. Nay {}.",
            (f.after + 30) / 60,
            bytes(f.used),
            f.processes,
            v.processes
        ),
        None => format!(
            "{} tiến trình. Chưa có mốc của lần đăng nhập này.",
            v.processes
        ),
    };
    b.text([28, 458, 384, 40], pen(12, GREY), foot);
    b
}
/// Rows of a page of what starts with Windows.
pub(super) const BOOTED: usize = 8;
fn boot(k: &Look, mut b: Board) -> Board {
    use crate::vitals::bytes;
    b.head("Khởi động cùng máy", None);
    let on = k.boot.iter().filter(|i| i.on).count();
    let many = format!("{on} / {}", k.boot.len());
    b.text([332, 12, 80, 36], pen(14, GREY).right(), many);
    let pages = k.boot.len().div_ceil(BOOTED).max(1);
    let page = k.page.min(pages - 1);
    for (i, it) in k.boot.iter().skip(page * BOOTED).take(BOOTED).enumerate() {
        let y = 58 + i as i32 * 43;
        let free = it.fixed.is_none();
        b.pane([16, y, 408, 39], CHIP);
        let ink = if it.on && free { WHITE } else { GREY };
        b.text([28, y, 180, 39], pen(14, ink).bold(), own(&it.name));
        // What it weighs now says whether it is worth it.
        let now = k.vitals.apps.iter().find(|a| a.name == it.app && !it.gone);
        let note = match (now, it.fixed) {
            (_, Some(why)) => why.to_owned(),
            _ if it.gone => "ứng dụng không còn".into(),
            (Some(a), _) => format!("đang dùng {}", bytes(a.memory)),
            _ => String::new(),
        };
        b.text([190, y, 166, 39], pen(12, GREY).right(), note);
        if free {
            b.switch([368, y + 8], it.on);
            b.spot([16, y, 408, 39], CHIP, Act::Boot(tag(&it.key)));
            b.is(Is::Switch(it.on));
        } else {
            b.text([374, y, 32, 39], pen(14, GREY).glyph(), "\u{e72e}");
        }
    }
    if k.boot.is_empty() {
        b.text(
            [28, 58, 384, 40],
            pen(14, GREY),
            "Không có gì khởi động cùng máy",
        );
    }
    let y = 410;
    if pages > 1 {
        let words = format!("{} / {pages}", page + 1);
        b.text([300, y, 60, 34], pen(12, GREY).mid(), words);
        for (x, glyph, act) in [
            (266, "\u{e76b}", Act::Turn(-1)),
            (360, "\u{e76c}", Act::Turn(1)),
        ] {
            b.text([x, y, 34, 34], pen(12, WHITE).glyph(), glyph);
            b.spot([x, y, 34, 34], CHIP, act);
        }
    }
    if k.undo > 0 {
        let sure = k.sure == Some(Act::Back);
        if sure {
            b.fill([16, y, 236, 34], CHIP, LIGHT, 0.96);
        }
        let ink = if sure { DARK } else { WHITE };
        b.text([22, y, 32, 34], pen(16, ink).glyph(), "\u{e7a7}");
        let word = match sure {
            true => "Bấm lần nữa để trả lại".into(),
            false => format!("Trả lại {} thay đổi", k.undo),
        };
        b.text([58, y, 190, 34], pen(14, ink), word);
        b.spot([16, y, 236, 34], CHIP, Act::Back);
    }
    b.text([28, 448, 300, 24], pen(14, WHITE), "Dịch vụ chạy ngầm");
    b.text([384, 448, 32, 24], pen(12, GREY).glyph(), "\u{e76c}");
    b.spot([16, 444, 408, 32], CHIP, Act::Sub(9));
    b.text([28, 478, 384, 20], pen(12, GREY), &*k.hint);
    b
}
/// Only a user with more rights may change these, so they are explained here and
/// changed in the program of Windows for it.
fn services(k: &Look, mut b: Board) -> Board {
    b.head("Dịch vụ chạy ngầm", None);
    for (i, s) in k.services.iter().enumerate() {
        let y = 58 + i as i32 * 56;
        b.pane([16, y, 408, 52], CHIP);
        b.text([28, y + 6, 240, 20], pen(14, WHITE).bold(), s.name);
        let state = if s.runs {
            "đang chạy"
        } else {
            "đang tắt"
        };
        b.text([290, y + 6, 122, 20], pen(12, GREY).right(), state);
        b.text(
            [28, y + 26, 384, 20],
            pen(12, GREY),
            format!("Tắt thì: {}", s.loses),
        );
    }
    let y = 58 + k.services.len() as i32 * 56 + 6;
    b.row(
        y,
        "\u{e8a7}",
        "Mở Dịch vụ của Windows",
        Act::Open("services.msc"),
    );
    b.text(
        [28, 458, 384, 40],
        pen(12, GREY),
        "Cần quyền quản trị, nên ở đây chỉ xem.",
    );
    b
}
fn clock(t: u32) -> String {
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    }
}

// ---------------------------------------------------------------- today --
/// Days since 1970-01-01, and back. Proleptic Gregorian calendar.
pub(super) fn day_number([y, m, d]: [i32; 3]) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}
pub(super) fn date_of(n: i32) -> [i32; 3] {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i32::from(m <= 2);
    [y, m, doy - (153 * mp + 2) / 5 + 1]
}
const ROWS: usize = 4;
/// Number of the list of mail. It stands second, but came last.
pub(super) const MAIL: u8 = 3;
struct Row {
    glyph: &'static str,
    title: String,
    under: String,
    note: String,
    /// The note is a code, and pressing the row takes it.
    code: bool,
    act: Act,
}
/// Notes of the shell and of Windows, with the mail among them set apart.
fn messages(s: &State, mail: bool) -> Vec<Row> {
    let entries = s.inbox.entries();
    let row = |e: &Entry| {
        let Action::Alert(id) = e.action else {
            return None;
        };
        let note = s.inbox.note(id)?;
        let toast = s.inbox.feed.find(note.source);
        let from_mail = toast.is_some_and(|t| t.mail());
        if from_mail != mail {
            return None;
        }
        let mut row = Row {
            glyph: if mail { "\u{e715}" } else { "\u{ea8f}" },
            title: note.text.clone(),
            under: String::new(),
            note: note.at.clone(),
            code: false,
            act: Act::Note(id),
        };
        if let inbox::Source::Guest(_) = note.source
            && let Some((what, more)) = note.text.split_once("  ·  ")
        {
            (row.title, row.under) = (own(what), own(more));
        }
        if let Some(t) = toast {
            row.title = own(&t.title);
            row.under = match (mail, t.body.is_empty()) {
                (true, _) => own(&t.body),
                (_, true) => own(&t.app),
                _ => own(&format!("{} · {}", t.app, t.body)),
            };
            if let Some(code) = t.code().filter(|_| !s.share) {
                row.glyph = "\u{e8d7}";
                row.note = crate::codes::spaced(&code);
                row.code = true;
                row.act = Act::Code(id);
            }
        }
        if s.share {
            row.title = if mail { "Thư mới" } else { "Thông báo" }.into();
            row.under.clear();
        }
        Some(row)
    };
    entries.iter().filter_map(row).collect()
}
pub(super) const TODAY: [i32; 2] = [440, 590];
pub(super) fn today(s: &State, k: &Look) -> Board {
    let mut b = Board {
        size: TODAY,
        ..Default::default()
    };
    let now = Instant::now();
    let mut date = s.date.split("   ·   ");
    b.text(
        [22, 16, 280, 28],
        pen(20, WHITE).bold(),
        date.next().unwrap_or_default(),
    );
    let under = if k.hint.is_empty() {
        date.next().unwrap_or_default()
    } else {
        &k.hint
    };
    b.text([22, 43, 340, 20], pen(14, GREY), under);
    let quiet = s.inbox.quiet;
    b.fill(
        [384, 21, 38, 38],
        CHIP,
        LIGHT,
        if quiet { 0.96 } else { 0.10 },
    );
    let ink = if quiet { DARK } else { WHITE };
    b.text(
        [384, 21, 38, 38],
        pen(16, ink).glyph(),
        if quiet { "\u{e7ed}" } else { "\u{ea8f}" },
    );
    b.spot([384, 21, 38, 38], CHIP, Act::Quiet);
    b.is(Is::Switch(quiet));

    // What plays.
    b.pane([16, 76, 408, 108], CARD);
    b.marks.push(Mark::Blend(
        [28, 88, 84, 84],
        CHIP,
        0xf0f0f0,
        0x4a4a4a,
        0.92,
    ));
    b.text([28, 88, 84, 84], pen(30, DARK).glyph(), "\u{e8d6}");
    let track = &s.track_info;
    let playing = !s.song.is_empty();
    let hidden = s.share && playing;
    // The song arrives as "title  ·  artist" from the player.
    let title = match (hidden, playing) {
        (true, _) => "Đang phát".into(),
        (_, false) => "Chưa phát nhạc".into(),
        _ => own(&s.song),
    };
    let artist = match (hidden, playing) {
        (true, _) => String::new(),
        (_, false) => String::new(),
        _ => own(&track.artist),
    };
    let wide = if playing { 214 } else { 284 };
    b.text([126, 86, wide, 24], pen(14, WHITE).bold(), title);
    b.text([126, 108, wide, 18], pen(12, GREY), artist);
    if playing {
        let again = ["\u{e8ee}", "\u{e8ee}", "\u{e8ed}"][usize::from(track.repeat.min(2))];
        let ways = [
            (350, "\u{e8b1}", track.shuffle, 73),
            (384, again, track.repeat > 0, 74),
        ];
        for (x, glyph, on, id) in ways {
            let ink = if on { WHITE } else { 0x747474 };
            b.text([x, 88, 30, 30], pen(16, ink).glyph(), glyph);
            b.spot([x, 88, 30, 30], CHIP, Act::Page(id));
            b.is(Is::Switch(on));
        }
    }
    if playing && track.length > 0 {
        // While the hand is on it, it shows where the hand is.
        let position = match k.song {
            Some(n) => (u64::from(track.length) * u64::from(n) / 100) as u32,
            None => track.position.min(track.length),
        };
        let part = position as f32 / track.length as f32;
        b.fill([126, 131, 284, 4], 2, LIGHT, 0.20);
        b.fill([126, 131, ((284. * part) as i32).max(4), 4], 2, WHITE, 1.);
        b.text([126, 140, 60, 34], pen(12, GREY), clock(position));
        b.text(
            [350, 140, 60, 34],
            pen(12, GREY).right(),
            clock(track.length),
        );
        if track.seek {
            b.spot([118, 122, 300, 20], 10, Act::Song);
        }
    }
    for (x, glyph, id) in [(206, "\u{e892}", 43), (298, "\u{e893}", 42)] {
        let ink = if playing { WHITE } else { 0x747474 };
        b.text([x, 140, 34, 34], pen(16, ink).glyph(), glyph);
        b.spot([x, 140, 34, 34], CHIP, Act::Page(id));
    }
    b.fill([251, 139, 36, 36], 18, WHITE, 0.96);
    let glyph = if s.playing { "\u{f8ae}" } else { "\u{f5b0}" };
    b.text([251, 139, 36, 36], pen(16, DARK).glyph(), glyph);
    b.spot([251, 139, 36, 36], 18, Act::Page(41));

    // The limits of the AI tools. While a timer runs, it takes their place.
    let row = [16, 194, 408, 52];
    b.pane(row, CARD);
    if let Some(left) = s.countdown.left(now) {
        let part = (left as f32 / s.start_secs.max(1) as f32).min(1.);
        b.marks.push(Mark::Ring(42, 220, 11, part, WHITE));
        let label = if left == 0 {
            "Hết giờ".into()
        } else {
            clock(left)
        };
        b.text([64, 194, 120, 52], pen(20, WHITE).bold(), label);
        let held = s.countdown.held.is_some();
        b.chip([318, 203, 46, 34], "\u{e71a}", false, Act::Stop);
        let glyph = if held { "\u{e768}" } else { "\u{e769}" };
        b.chip([370, 203, 46, 34], glyph, true, Act::Pause);
    } else {
        for tool in 0..2 {
            let x = 30 + tool as i32 * 204;
            let left = s.usage.headline(tool, k.now);
            b.marks.push(Mark::Brand(tool, x, 210, 20, WHITE));
            b.gauge([x + 32, 218, 88, 4], left);
            let sure = left.is_some() && s.usage.sure(tool, k.now);
            let pen = pen(14, if sure { WHITE } else { GREY }).bold();
            let label = left.map_or("–".into(), |n| format!("{n}%"));
            b.text([x + 122, 194, 48, 52], pen.right(), label);
        }
        b.spot(row, CARD, Act::Page(22));
    }

    // Four lists behind one another.
    let notes = messages(s, false);
    let mails = messages(s, true);
    let windows = match k.tasks.is_empty() {
        true => "Các cửa sổ",
        false => "Cửa sổ",
    };
    let tabs = [
        (0, "\u{e8c8}", "Khay tạm", s.clips.len()),
        (MAIL, "\u{e715}", "Thư", mails.len()),
        (1, "\u{ea8f}", "Thông báo", notes.len()),
        (2, "\u{e737}", windows, k.tasks.len()),
    ];
    b.tabs(256, &tabs, k.tab);
    let line = |glyph, title: String, note: &str, act| Row {
        glyph,
        title,
        under: String::new(),
        note: note.into(),
        code: false,
        act,
    };
    let rows: Vec<Row> = match k.tab {
        0 => s
            .clips
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let name = match s.share {
                    true => "Mục đã ẩn".into(),
                    false => own(&e.name),
                };
                line("\u{e8c8}", name, e.kind, Act::Clip(i))
            })
            .collect(),
        1 => notes,
        MAIL => mails,
        _ => k
            .tasks
            .iter()
            .enumerate()
            .map(|(i, name)| line("\u{e737}", own(name), "", Act::Task(i)))
            .collect(),
    };
    // The last row of the mail is for writing one.
    let room = if k.tab == MAIL { ROWS - 1 } else { ROWS };
    for (i, row) in rows.iter().take(room).enumerate() {
        let y = 298 + i as i32 * 42;
        b.fill([24, y + 4, 34, 34], CHIP, LIGHT, 0.11);
        b.text([24, y + 4, 34, 34], pen(16, WHITE).glyph(), row.glyph);
        let title = row.title.lines().next().unwrap_or_default();
        if row.under.is_empty() {
            b.text([70, y, 250, 42], pen(14, WHITE), title);
        } else {
            b.text([70, y + 3, 262, 20], pen(14, WHITE).bold(), title);
            b.text([70, y + 21, 262, 18], pen(12, GREY), &*row.under);
        }
        let ink = if row.code {
            pen(14, WHITE).bold()
        } else {
            pen(12, GREY)
        };
        b.text([336, y, 78, 42], ink.right(), &*row.note);
        b.spot([18, y + 1, 404, 40], CHIP, row.act);
    }
    let feed = &s.inbox.feed;
    let about_windows = matches!(k.tab, 1 | MAIL);
    if rows.is_empty() {
        let (glyph, line) = match k.tab {
            0 => ("\u{e8c8}", "Khay tạm đang trống"),
            1 | MAIL if !feed.connected() => {
                ("\u{e8d7}", "Gom thư và mã xác minh từ thông báo Windows")
            }
            1 => ("\u{ea8f}", "Không có thông báo mới"),
            MAIL => ("\u{e715}", "Chưa có thư mới"),
            _ => ("\u{e737}", "Chưa mở cửa sổ nào"),
        };
        b.text([16, 312, 408, 40], pen(26, 0x878787).glyph(), glyph);
        b.text([16, 352, 408, 26], pen(14, GREY).mid(), line);
        if about_windows && !feed.connected() {
            b.chip([130, 384, 180, 34], feed.status(), true, Act::Link);
        }
    }
    if k.tab == MAIL {
        b.chip([24, 428, 192, 34], "\u{e70f}", false, Act::Open("mailto:"));
        let (glyph, act) = rows
            .first()
            .map_or(("\u{e713}", Act::Open("ms-settings:defaultapps")), |r| {
                ("\u{e8a7}", r.act)
            });
        b.chip([224, 428, 192, 34], glyph, false, act);
    }

    // One week of the calendar.
    let n = day_number(k.today);
    let monday = n - (n + 3).rem_euclid(7) + k.week * 7;
    let [year, month, _] = date_of(monday + 3);
    b.text(
        [22, 476, 200, 26],
        pen(14, WHITE).bold(),
        format!("Tháng {month}, {year}"),
    );
    for (x, glyph, act) in [
        (348, "\u{e76b}", Act::Week(-1)),
        (384, "\u{e76c}", Act::Week(1)),
    ] {
        b.text([x, 474, 32, 30], pen(12, WHITE).glyph(), glyph);
        b.spot([x, 474, 32, 30], CHIP, act);
    }
    for i in 0..7 {
        let x = 18 + i * 58;
        let name = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"][i as usize];
        b.text([x, 506, 56, 18], pen(12, GREY).mid(), name);
        let day = monday + i;
        let [_, m, d] = date_of(day);
        let on = day == n;
        if on {
            b.fill([x + 9, 526, 38, 38], CHIP, WHITE, 0.96);
        }
        let ink = match (on, m == month) {
            (true, _) => DARK,
            (_, true) => WHITE,
            _ => 0x878787,
        };
        b.text([x, 526, 56, 38], pen(14, ink).bold().mid(), d.to_string());
    }
    b
}

// ---------------------------------------------------------------- start --
const COLUMNS: usize = 6;
/// Something that is not a program: an icon from the list, or a glyph instead.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Find {
    pub name: String,
    pub note: String,
    pub glyph: Option<&'static str>,
}
/// Rows of programs, and rows of what else was found under them.
fn tiers(k: &Look) -> [usize; 2] {
    if k.finds.is_empty() {
        let less = k.query.is_empty() && k.pins > 0 || k.answer.is_some();
        return [if less { 3 } else { 4 }, 0];
    }
    match (k.apps.is_empty(), k.answer.is_some()) {
        (true, true) => [0, 7],
        (true, false) => [0, 9],
        (false, true) => [1, 5],
        (false, false) => [1, 6],
    }
}
pub(super) fn start_pages(k: &Look) -> usize {
    let [apps, finds] = tiers(k).map(|n| n.max(1));
    // A search finds the pinned ones like any other.
    let pins = if k.query.is_empty() { k.pins } else { 0 };
    let list = k.apps.len() - pins;
    let all = list
        .div_ceil(apps * COLUMNS)
        .max(k.finds.len().div_ceil(finds * 2));
    all.max(1)
}
pub(super) fn start(k: &Look) -> Board {
    let mut b = Board {
        size: [616, 526],
        ..Default::default()
    };
    b.fill([18, 18, 580, 46], CARD, LIGHT, 0.10);
    b.text([28, 18, 34, 46], pen(16, GREY).glyph(), "\u{e721}");
    let blank = k.query.is_empty();
    b.text(
        [68, 18, 500, 46],
        pen(14, if blank { GREY } else { WHITE }),
        if blank { "Tìm" } else { &k.query },
    );
    let tile = |b: &mut Board, i: usize, slot: usize, top: i32| {
        let x = 18 + (slot % COLUMNS) as i32 * 97;
        let y = top + (slot / COLUMNS) as i32 * 94;
        b.marks
            .push(Mark::Icon(i, x + 28, y + 11, 40, k.lit == Some(i)));
        b.text(
            [x + 4, y + 58, 88, 20],
            pen(12, WHITE).mid(),
            own(&k.apps[i]),
        );
        b.spot([x + 2, y, 92, 88], CARD, Act::App(i));
    };
    let (pins, top) = if blank && k.pins > 0 {
        for i in 0..k.pins.min(COLUMNS) {
            tile(&mut b, i, i, 78);
        }
        b.fill([26, 174, 564, 1], 0, LIGHT, 0.16);
        (k.pins, 184)
    } else if let Some((glyph, title, note)) = &k.answer {
        let at = [18, 76, 580, 54];
        b.pane(at, CARD);
        b.fill([27, 85, 36, 36], CHIP, LIGHT, 0.96);
        b.text([27, 85, 36, 36], pen(16, DARK).glyph(), *glyph);
        b.text([76, 76, 390, 54], pen(20, WHITE).bold(), &**title);
        b.text([470, 76, 112, 54], pen(12, GREY).right(), *note);
        b.spot(at, CARD, Act::Answer);
        (0, 144)
    } else {
        (0, 82)
    };
    let list = pins..k.apps.len();
    let [high, low] = tiers(k);
    let size = high * COLUMNS;
    let pages = start_pages(k);
    let page = k.page.min(pages - 1);
    for (slot, i) in list.clone().skip(page * size).take(size).enumerate() {
        tile(&mut b, i, slot, top);
    }
    let top_of = top + if high == 0 { 0 } else { 94 };
    for (slot, (j, it)) in k
        .finds
        .iter()
        .enumerate()
        .skip(page * low * 2)
        .take(low * 2)
        .enumerate()
    {
        let (x, y) = (18 + slot as i32 % 2 * 293, top_of + slot as i32 / 2 * 42);
        let i = k.apps.len() + j;
        match it.glyph {
            Some(glyph) => {
                b.fill([x + 6, y + 4, 34, 34], CHIP, LIGHT, 0.11);
                b.text([x + 6, y + 4, 34, 34], pen(16, WHITE).glyph(), glyph);
            }
            None => b
                .marks
                .push(Mark::Icon(i, x + 9, y + 7, 28, k.lit == Some(i))),
        }
        let note = !it.note.is_empty();
        let wide = if note { 158 } else { 232 };
        b.text([x + 50, y, wide, 42], pen(14, WHITE), own(&it.name));
        if note {
            b.text([x + 210, y, 72, 42], pen(12, GREY).right(), &*it.note);
        }
        b.spot([x, y + 1, 287, 40], CHIP, Act::App(i));
    }
    if list.is_empty() && k.answer.is_none() && k.finds.is_empty() {
        let line = if k.loading {
            "Đang tải ứng dụng"
        } else {
            "Không tìm thấy gì"
        };
        b.text([18, top + 100, 580, 40], pen(14, GREY).mid(), line);
    }
    for (x, glyph, act) in [
        (18, "\u{e8b7}", Act::Page(13)),
        (58, "\u{e8a9}", Act::Page(DESKS)),
        (98, "\u{e713}", Act::Page(18)),
    ] {
        b.text([x, 478, 36, 36], pen(16, GREY).glyph(), glyph);
        b.spot([x, 478, 36, 36], CHIP, act);
    }
    b.text([146, 478, 300, 36], pen(14, GREY), &*k.hint);
    if pages > 1 {
        let label = format!("{} / {pages}", page + 1);
        b.text([500, 478, 60, 36], pen(14, GREY).mid(), label);
        for (x, glyph, act) in [
            (466, "\u{e76b}", Act::Turn(-1)),
            (562, "\u{e76c}", Act::Turn(1)),
        ] {
            b.text([x, 478, 34, 36], pen(12, WHITE).glyph(), glyph);
            b.spot([x, 478, 34, 36], CHIP, act);
        }
    }
    b
}

// ----------------------------------------------------------------- menu --
/// The page about one program or one file, in the panel where it was found.
pub(super) fn about(k: &Look, size: [i32; 2]) -> Board {
    let mut b = Board {
        size,
        ..Default::default()
    };
    let Some(it) = &k.about else { return b };
    let [w, h] = size;
    b.text([18, 18, 36, 36], pen(16, WHITE).glyph(), "\u{e76b}");
    b.spot([18, 18, 36, 36], CHIP, Act::Sub(0));
    let wide = if w < 500 || it.items.len() == 4 { 2 } else { 3 };
    let rows = it.items.len().div_ceil(wide as usize) as i32;
    let above = if it.places { 60 } else { 0 };
    // Picture, name and tiles stand in the middle as one thing.
    let y = (h - 100 - above - rows * 108 + 10) / 2;
    if let Some(i) = k.face {
        b.marks.push(Mark::Icon(i, w / 2 - 24, y, 48, true));
    } else {
        b.text([w / 2 - 30, y, 60, 48], pen(32, WHITE).glyph(), it.sign);
    }
    b.text(
        [60, y + 60, w - 120, 30],
        pen(20, WHITE).bold().mid(),
        own(&it.title),
    );
    if it.places {
        let left = w / 2 - 2 * (CELL + 8) + 4;
        b.places(|i| [left + i * (CELL + 8), y + 100, CELL, 46]);
    }
    let y = y + above;
    for (i, Item(glyph, word, deed)) in it.items.iter().enumerate() {
        let (col, row) = (i as i32 % wide, i as i32 / wide);
        // A row that is not full stands in the middle as well.
        let full = (it.items.len() as i32 - row * wide).min(wide);
        let x = (w - full * 168 + 10) / 2 + col * 168;
        let at = [x, y + 100 + row * 108, 158, 98];
        let act = Act::Do(*deed);
        let sure = k.sure == Some(act);
        if sure {
            b.fill(at, CARD, LIGHT, 0.96);
        } else {
            b.pane(at, CARD);
        }
        let ink = if sure { DARK } else { WHITE };
        b.text([x, at[1] + 16, 158, 36], pen(20, ink).glyph(), *glyph);
        let word = if sure { "Nhấn lần nữa" } else { word };
        b.text(
            [x + 6, at[1] + 58, 146, 24],
            pen(14, ink).bold().mid(),
            word,
        );
        b.spot(at, CARD, act);
    }
    b
}
/// Width of the menu, and of the four things in a row of it.
const MENU: i32 = 292;
const CELL: i32 = 60;
impl Board {
    fn row(&mut self, y: i32, glyph: &str, name: &str, act: Act) {
        self.text([16, y, 32, 36], pen(16, GREY).glyph(), glyph);
        self.text([56, y, MENU - 116, 36], pen(14, WHITE), name);
        self.spot([8, y, MENU - 16, 36], CHIP, act);
    }
    /// Each button is a small screen with the window where it will be.
    fn places(&mut self, cell: impl Fn(i32) -> Cell) {
        for (i, part) in [
            [2, 2, 14, 18],
            [2, 2, 30, 18],
            [18, 2, 14, 18],
            [10, 17, 14, 3],
        ]
        .into_iter()
        .enumerate()
        {
            let at = cell(i as i32);
            self.pane(at, CHIP);
            self.screen([at[0] + 13, at[1] + at[3] / 2 - 11, 34, 22], part);
            self.spot(at, CHIP, Act::Do(menu::Deed::Place(i as u8)));
        }
    }
    /// A screen, and the part of it that a window will take.
    fn screen(&mut self, [x, y, w, h]: Cell, part: Cell) {
        self.fill([x, y, w, h], 5, LIGHT, 0.20);
        let [l, t, dx, dy] = part;
        self.fill([x + l, y + t, dx, dy], 3, WHITE, 0.94);
    }
}
pub(super) fn menu(s: &State, k: &Look) -> Board {
    let mut b = Board::default();
    let empty = About::default();
    let it = k.about.as_ref().unwrap_or(&empty);
    let cell = |i: i32, y: i32, h: i32| [14 + i % 4 * (CELL + 8), y, CELL, h];
    let mut y;
    if it.desk {
        for i in 0..5 {
            let at = [14 + i * 54, 14, 48, 42];
            let on = i == k.scene as i32;
            let alpha = if on { 0.96 } else { 0.10 };
            b.fill(at, CHIP, if on { WHITE } else { LIGHT }, alpha);
            let [x, y, w, h] = at;
            let view = [x + 2, y + 2, w - 4, h - 4];
            b.marks.push(Mark::View(view, CHIP - 2, i as u8));
            b.spot(at, CHIP, Act::Scene(i as u8));
            b.is(Is::Choice(on));
        }
        for (i, (glyph, id)) in [
            ("\u{e8b7}", 13),
            ("\u{e8a9}", DESKS),
            ("\u{e7c4}", 19),
            ("\u{e77f}", KEEP),
            ("\u{e722}", 11),
            ("\u{e91b}", SHOTS),
            ("\u{e7b8}", HELD),
            ("\u{e9d2}", 23),
        ]
        .into_iter()
        .enumerate()
        {
            let i = i as i32;
            let at = cell(i, 64 + i / 4 * 48, 40);
            b.pane(at, CHIP);
            b.text(at, pen(16, WHITE).glyph(), glyph);
            b.spot(at, CHIP, Act::Page(id));
        }
        y = 154;
    } else {
        b.text(
            [18, 8, MENU - 36, 36],
            pen(14, WHITE).bold(),
            own(&it.title),
        );
        y = 46;
        if it.places {
            b.places(|i| cell(i, y, 42));
            y += 46;
        }
    }
    if it.desk || it.places {
        let words = pen(12, GREY).mid();
        b.text([14, y, MENU - 28, 20], words, &*k.hint);
        y += 24;
    }
    for Item(glyph, word, deed) in &it.items {
        b.row(y, glyph, word, Act::Do(*deed));
        y += 36;
    }
    if it.desk {
        let next = [MENU - 48, y, 32, 36];
        b.row(y, "\u{e771}", "Diện mạo", Act::Page(LOOKS));
        b.text(next, pen(12, GREY).glyph(), "\u{e76c}");
        y += 36;
        b.row(y, "\u{e8a0}", "Chỉ hiện dock", Act::Style(139));
        b.is(Is::Switch(k.style.alone));
        b.switch([MENU - 62, y + 6], k.style.alone);
        y += 36;
        if s.history.available() {
            let undo = Act::Do(menu::Deed::Undo);
            b.row(y, "\u{e7a7}", "Hoàn tác bố cục", undo);
            y += 36;
        }
        if k.bridge {
            b.row(y, "\u{e8bb}", "Về Windows", Act::Exit);
            y += 36;
        }
    }
    b.size = [MENU, y + 8];
    b
}

// -------------------------------------------------------------- windows --
/// Windows on one page of the switcher.
pub(super) const TILES: usize = 6;
pub(super) const PICTURE: [i32; 2] = [162, 88];
/// The place of one window of `all` in the switcher. A single one stands in the
/// middle, two and more fill the panel.
pub(super) fn tile(i: usize, all: usize) -> [i32; 4] {
    let (col, row) = (i as i32 % 3, i as i32 / 3);
    let left = if all == 1 { 115 } else { 20 };
    [left + col * 190, 62 + row * 144, 178, 132]
}
pub(super) fn switch(k: &Look) -> Board {
    let (names, chosen, [page, pages]) = &k.windows;
    let full = if *pages > 1 { TILES } else { names.len() };
    let high = if full > 3 { 358 } else { 214 };
    let wide = 28 + 190 * full.clamp(2, 3) as i32;
    let mut b = Board {
        size: [wide, high],
        ..Default::default()
    };
    let title = names.get(*chosen).map_or("", |n| &n.0);
    let room = wide - if *pages > 1 { 158 } else { 52 };
    b.text([26, 14, room, 40], pen(20, WHITE).bold(), title);
    if *pages > 1 {
        let label = format!("{} / {pages}", page + 1);
        b.text([478, 14, 94, 40], pen(12, GREY).right(), label);
    }
    if names.is_empty() {
        b.text(
            [26, 88, wide - 52, 40],
            pen(14, GREY).mid(),
            "Chưa mở cửa sổ nào",
        );
    }
    for (i, (name, icon)) in names.iter().enumerate() {
        let at = tile(i, full);
        let [x, y, w, _] = at;
        let on = i == *chosen;
        b.fill(at, CARD, LIGHT, if on { 0.20 } else { 0.06 });
        if *icon {
            b.marks
                .push(Mark::Icon(page * TILES + i, x + 10, y + 102, 22, true));
        } else {
            b.text([x + 10, y + 96, 22, 34], pen(16, GREY).glyph(), "\u{e737}");
        }
        let ink = pen(14, if on { WHITE } else { GREY });
        b.text(
            [x + 40, y + 96, w - 48, 34],
            if on { ink.bold() } else { ink },
            own(name),
        );
        b.spot(at, CARD, Act::App(i));
    }
    b
}

// ---------------------------------------------------------------- files --
/// Rows of a folder on one page.
pub(super) const LISTED: usize = 9;
pub(super) fn files(k: &Look) -> Board {
    let mut b = Board {
        size: [760, 496],
        ..Default::default()
    };
    let f = &k.files;
    let mut y = 16;
    for (i, p) in f.places.iter().enumerate().take(10) {
        let high = if p.room.is_some() { 48 } else { 38 };
        let at = [14, y, 176, high];
        let on = f.place == Some(i);
        if on {
            b.fill(at, CHIP, LIGHT, 0.96);
        }
        let ink = if on { DARK } else { WHITE };
        b.text([20, y, 34, 38], pen(16, ink).glyph(), p.glyph);
        b.text([60, y, 126, 38], pen(14, ink).bold(), &*p.name);
        if let Some((used, left)) = &p.room {
            b.text(
                [96, y, 86, 38],
                pen(12, if on { DARK } else { GREY }).right(),
                &**left,
            );
            b.fill([26, y + 38, 154, 4], 2, if on { DARK } else { LIGHT }, 0.18);
            let part = (154 * i32::from(*used) / 100).max(4);
            b.fill([26, y + 38, part, 4], 2, ink, 0.9);
        }
        b.spot(at, CHIP, Act::Place(i as u8));
        b.is(Is::Choice(on));
        y += high + 4;
    }
    b.fill([202, 18, 1, 460], 0, LIGHT, 0.12);
    if !f.top {
        b.text([212, 14, 36, 40], pen(16, WHITE).glyph(), "\u{e76b}");
        b.spot([212, 16, 36, 36], CHIP, Act::Up);
    }
    let left = if f.top { 222 } else { 252 };
    b.text([left, 14, 526 - left, 40], pen(20, WHITE).bold(), &*f.title);
    let typed = !k.query.is_empty();
    b.fill([540, 16, 204, 36], CHIP, LIGHT, 0.10);
    b.text([544, 16, 32, 36], pen(14, GREY).glyph(), "\u{e721}");
    let (word, ink) = if typed {
        (&*k.query, WHITE)
    } else {
        ("Tìm ở đây", GREY)
    };
    b.text([578, 16, 160, 36], pen(14, ink), word);
    let pages = f.rows.len().div_ceil(LISTED).max(1);
    let page = k.page.min(pages - 1);
    let rows = f.rows.iter().enumerate().skip(page * LISTED).take(LISTED);
    for (slot, (i, row)) in rows.enumerate() {
        let y = 62 + slot as i32 * 42;
        if row.marked {
            b.fill([212, y, 532, 40], CHIP, LIGHT, 0.13);
            b.fill([222, y + 7, 26, 26], 13, WHITE, 0.96);
            b.text([222, y + 7, 26, 26], pen(14, DARK).glyph(), "\u{e73e}");
        } else {
            b.marks.push(Mark::Icon(i, 222, y + 7, 26, !row.faint));
        }
        let ink = pen(14, if row.faint { GREY } else { WHITE });
        b.text(
            [260, y, 300, 40],
            if row.folder { ink.bold() } else { ink },
            own(&row.name),
        );
        b.text([564, y, 170, 40], pen(12, GREY).right(), &*row.note);
        b.spot([212, y, 532, 40], CHIP, Act::App(i));
        b.spot([214, y + 2, 40, 36], CHIP, Act::Mark(i));
        b.is(Is::Switch(row.marked));
    }
    if f.rows.is_empty() {
        let line = match f.ready {
            None => "Đang đọc",
            Some(false) => "Windows không cho mở thư mục này",
            _ if typed => "Không có gì khớp",
            _ => "Thư mục trống",
        };
        b.text([212, 210, 532, 40], pen(14, GREY).mid(), line);
    }
    if let Some(name) = &f.naming {
        b.naming(name);
        return b;
    }
    let mut left = 708;
    let mut tool = |b: &mut Board, glyph: &str, act| {
        b.text([left, 446, 36, 36], pen(16, GREY).glyph(), glyph);
        b.spot([left, 446, 36, 36], CHIP, act);
        left -= 38;
    };
    if f.marked > 0 {
        tool(&mut b, "\u{e711}", Act::Tool(Tool::Clear));
        tool(&mut b, "\u{e74d}", Act::Tool(Tool::Throw));
        tool(&mut b, "\u{e7b8}", Act::Tool(Tool::Keep));
        if f.marked == 1 {
            tool(&mut b, "\u{e8ac}", Act::Tool(Tool::Name));
        }
        tool(&mut b, "\u{e8c6}", Act::Tool(Tool::Cut));
        tool(&mut b, "\u{e8c8}", Act::Tool(Tool::Copy));
    } else {
        tool(&mut b, "\u{e8a7}", Act::Explorer);
        tool(&mut b, "\u{e8f4}", Act::Tool(Tool::New));
        if f.undo {
            tool(&mut b, "\u{e7a7}", Act::Tool(Tool::Undo));
        }
        if f.paste {
            tool(&mut b, "\u{e77f}", Act::Tool(Tool::Paste));
        }
    }
    let line = if !k.hint.is_empty() {
        k.hint.clone()
    } else if f.busy {
        "Đang chép".into()
    } else if f.marked > 0 {
        format!("{} đã chọn", f.marked)
    } else {
        format!("{} mục", f.rows.len())
    };
    let wide = if pages > 1 { 142 } else { 280 };
    b.text([222, 446, wide, 36], pen(12, GREY), line);
    if pages > 1 {
        let label = format!("{} / {pages}", page + 1);
        b.text([398, 446, 66, 36], pen(12, GREY).mid(), label);
        for (x, glyph, act) in [
            (364, "\u{e76b}", Act::Turn(-1)),
            (464, "\u{e76c}", Act::Turn(1)),
        ] {
            b.text([x, 446, 34, 36], pen(12, WHITE).glyph(), glyph);
            b.spot([x, 446, 34, 36], CHIP, act);
        }
    }
    b
}
impl Board {
    /// A line to write a name in, where the tools are otherwise.
    fn naming(&mut self, name: &Naming) {
        const LEFT: i32 = 256;
        const WIDE: i32 = 396;
        self.fill([212, 444, 456, 40], CHIP, LIGHT, 0.12);
        let sign = if name.new { "\u{e8f4}" } else { "\u{e8ac}" };
        self.text([216, 444, 36, 40], pen(16, GREY).glyph(), sign);
        let end = LEFT + name.wide.min(WIDE);
        if name.whole && !name.stem.is_empty() {
            self.fill([LEFT - 3, 452, end - LEFT + 6, 24], 5, WHITE, 0.94);
        }
        let ink = pen(14, if name.whole { DARK } else { WHITE }).bold();
        // Of a long name the end is seen, where the writing is.
        if name.wide > WIDE {
            self.text([LEFT, 444, WIDE, 40], ink.right(), own(&name.stem));
        } else {
            self.text([LEFT, 444, WIDE + 8, 40], ink, own(&name.stem));
        }
        if !name.whole {
            self.fill([end + 1, 454, 2, 20], 1, WHITE, 0.94);
        }
        let rest = LEFT + WIDE - end - 8;
        if rest > 24 {
            self.text(
                [end + 6, 444, rest, 40],
                pen(14, GREY).bold(),
                own(&name.ending),
            );
        }
        for (x, glyph, tool) in [
            (672, "\u{e73e}", Tool::Fine),
            (708, "\u{e711}", Tool::Clear),
        ] {
            self.text([x, 446, 36, 36], pen(16, WHITE).glyph(), glyph);
            self.spot([x, 446, 36, 36], CHIP, Act::Tool(tool));
        }
    }
}

// ---------------------------------------------------------------- usage --
const OTHERS: usize = 6;
fn plan(name: &str) -> String {
    let mut c = name.chars();
    let first = c.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + c.as_str()
}
/// Pages of the accounts that are not in use.
pub(super) fn account_pages(s: &State) -> usize {
    s.usage
        .codex
        .iter()
        .filter(|a| !a.active)
        .count()
        .div_ceil(OTHERS)
        .max(1)
}
pub(super) fn usage(s: &State, k: &Look) -> Board {
    let mut b = Board::default();
    let u = &s.usage;
    let ago = |at: i64| match k.now - at {
        n if n < 90 => "vừa xong".to_owned(),
        n => format!("{} trước", crate::usage::until(n - n % 60, 0)),
    };
    let known = |i: usize, name: &str| {
        if s.share {
            format!("Tài khoản {}", i + 1)
        } else {
            name.to_owned()
        }
    };
    let mut y = 16;
    let active = u.codex.iter().find(|a| a.active);
    for tool in 0..2 {
        let reading = if tool == 0 {
            active.and_then(|a| a.reading)
        } else {
            u.claude
        };
        let limits = reading.map_or([None; 2], |r| r.limits);
        let count = limits.iter().flatten().count() as i32;
        let high = 58 + if count > 0 { 38 * count + 4 } else { 0 };
        b.pane([16, y, 348, high], CARD);
        b.marks.push(Mark::Brand(tool, 30, y + 17, 24, WHITE));
        let (title, mut under) = match active.filter(|_| tool == 0) {
            Some(a) => (known(0, &a.name), plan(&a.plan)),
            None => (["Codex", "Claude"][tool].into(), String::new()),
        };
        if let Some(r) = reading {
            let gap = if under.is_empty() { "" } else { " · " };
            under += &format!("{gap}{}", ago(r.at));
        } else {
            under = "Chưa có số liệu trên máy".into();
        }
        b.text([68, y + 10, 208, 20], pen(14, WHITE).bold(), title);
        b.text([68, y + 29, 208, 18], pen(12, GREY), under);
        let head = u.headline(tool, k.now);
        let label = head.map_or("–".into(), |n| format!("{n}%"));
        b.text([280, y + 6, 70, 46], pen(20, WHITE).bold().right(), label);
        let mut line = y + 56;
        for (i, limit) in limits.iter().enumerate() {
            let Some(l) = limit else { continue };
            let left = match (tool, active) {
                (0, Some(a)) => a.left(i, k.now),
                _ => u.claude_left(i, k.now),
            };
            b.text([30, line, 98, 20], pen(12, GREY), l.name());
            let note = match left {
                Some(n) if l.resets > k.now => {
                    format!("{n}%, đầy lại sau {}", crate::usage::until(l.resets, k.now))
                }
                Some(_) => "Đã đầy lại".into(),
                None => "Chưa có số mới".into(),
            };
            b.text([130, line, 220, 20], pen(12, GREY).right(), note);
            b.gauge([30, line + 22, 320, 6], left);
            line += 38;
        }
        y += high + 8;
    }
    if u.gravity {
        b.pane([16, y, 348, 48], CARD);
        b.marks.push(Mark::Brand(2, 31, y + 13, 22, GREY));
        b.text([68, y, 120, 48], pen(14, WHITE).bold(), "Antigravity");
        b.text(
            [180, y, 170, 48],
            pen(12, GREY).right(),
            "Không ghi số ra máy",
        );
        y += 56;
    }
    let others: Vec<_> = u
        .codex
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.active)
        .collect();
    if !others.is_empty() {
        let pages = account_pages(s);
        let page = k.page.min(pages - 1);
        // The panel keeps its size while the pages turn.
        let rows = others.len().min(OTHERS) as i32;
        for (i, a) in others.iter().skip(page * OTHERS).take(OTHERS) {
            let left = a.lowest(k.now);
            let ink = if left.is_some() { WHITE } else { GREY };
            b.text([30, y, 146, 32], pen(14, ink), known(*i, &a.name));
            b.text([180, y, 46, 32], pen(12, GREY), plan(&a.plan));
            b.gauge([230, y + 14, 72, 4], left);
            let label = left.map_or("–".into(), |n| format!("{n}%"));
            b.text([302, y, 48, 32], pen(14, ink).bold().right(), label);
            b.spot([20, y, 340, 32], CHIP, Act::Switcher);
            y += 32;
        }
        y += (rows - (others.len() - page * OTHERS).min(OTHERS) as i32) * 32;
        if pages > 1 {
            let label = format!("{} / {pages}", page + 1);
            b.text([160, y + 4, 60, 32], pen(12, GREY).mid(), label);
            for (x, glyph, d) in [(124, "\u{e76b}", -1), (222, "\u{e76c}", 1)] {
                b.text([x, y + 4, 34, 32], pen(12, WHITE).glyph(), glyph);
                b.spot([x, y + 4, 34, 32], CHIP, Act::Turn(d));
            }
            y += 36;
        }
        y += 4;
    }
    b.size = [380, y + 8];
    b
}

#[cfg(test)]
mod tests {
    use super::super::{MENU as LIST, TODAY as DAY};
    use super::*;
    fn look() -> Look {
        Look {
            level: Some(56),
            apps: (0..40).map(|i| format!("Ứng dụng {i}")).collect(),
            pins: 5,
            today: [2026, 12, 29],
            tasks: vec!["Một".into(), "Hai".into()],
            ..Default::default()
        }
    }
    /// Every page of the control panel, as full as it gets.
    fn settings() -> Vec<Look> {
        use crate::system::*;
        let machine = Machine {
            wifi: Some(true),
            reach: Reach::Ready,
            nets: (0..9)
                .map(|i| Net {
                    name: format!("Mạng {i}"),
                    on: i == 0,
                    known: i < 3,
                    locked: i > 4,
                    ..Default::default()
                })
                .collect(),
            blue: Some(true),
            gadgets: (0..9)
                .map(|i| Gadget {
                    name: format!("Tai nghe {i}"),
                    sound: true,
                    paired: i < 5,
                    ..Default::default()
                })
                .collect(),
            outputs: (0..5)
                .map(|i| Output {
                    name: format!("Loa {i}"),
                    ..Default::default()
                })
                .collect(),
            light: Some(40),
            mode: Some(1),
            rates: vec![60, 120, 144, 165],
            rate: 165,
            sizes: vec![[3840, 2160], [2560, 1440], [1920, 1080]],
            size: [2560, 1440],
            ..Default::default()
        };
        let mut all: Vec<_> = (0..7)
            .map(|sub| Look {
                sub,
                machine: machine.clone(),
                voices: vec![("Nhạc".into(), 97, false); 6],
                bridge: true,
                ..look()
            })
            .collect();
        for trial in [None, Some(9)] {
            all.push(Look {
                screens: vec![false, true, false, false],
                trial,
                ..all[4].clone()
            });
        }
        all.push(Look {
            secret: Some(("Mạng 7".into(), 9)),
            ..all[1].clone()
        });
        for n in [0, 1, 7, 30, 31, 80] {
            all.push(Look {
                sub: 10,
                guests: (0..n).map(|i| (i, format!("Ứng dụng {i}"))).collect(),
                page: 1,
                ..all[1].clone()
            });
        }
        let mut plain = all[0].clone();
        plain.machine.light = None;
        all.push(plain);
        all
    }
    /// The menu of everything that can be under the right button.
    fn menus() -> Vec<Look> {
        use menu::Deed::*;
        let item = |deed| Item("\u{e8a7}", format!("{deed:?}"), deed);
        let page = |desk, places, deeds: &[menu::Deed]| Look {
            about: Some(About {
                title: "Bản đồ ký tự".into(),
                desk,
                places,
                items: deeds.iter().copied().map(item).collect(),
                sign: "",
            }),
            bridge: true,
            face: Some(0),
            ..look()
        };
        vec![
            page(true, false, &[]),
            page(false, true, &[Another, Pin, Screen, Close]),
            page(
                false,
                false,
                &[Front(0), Front(1), Front(2), Another, Admin, Where, Pin],
            ),
            page(false, false, &[Open]),
        ]
    }
    #[test]
    fn a_page_about_a_window_has_room_for_everything() {
        for k in menus()
            .iter()
            .filter(|k| k.about.as_ref().is_some_and(|a| !a.desk))
        {
            for size in [TODAY, [616, 526], [760, 496]] {
                let b = about(k, size);
                for (i, s) in b.spots.iter().enumerate() {
                    let [x, y, w, h] = s.at;
                    assert!(x >= 0 && y >= 0 && x + w <= size[0] && y + h <= size[1]);
                    for o in &b.spots[..i] {
                        let [l, t, dx, dy] = o.at;
                        let apart = x + w <= l || l + dx <= x || y + h <= t || t + dy <= y;
                        assert!(apart, "{:?} lies over {:?}", s.at, o.at);
                    }
                }
                let places = b
                    .spots
                    .iter()
                    .filter(|s| matches!(s.act, Act::Do(menu::Deed::Place(_))))
                    .count();
                assert_eq!(
                    places,
                    if k.about.as_ref().unwrap().places {
                        4
                    } else {
                        0
                    }
                );
            }
        }
    }
    #[test]
    fn every_page_of_the_settings_has_one_size_and_a_way_back() {
        let s = State::default();
        for k in settings() {
            let b = controls(&s, &k);
            assert_eq!(b.size, CONTROL);
            assert!(k.sub == 0 || b.spots.iter().any(|s| s.act == Act::Sub(0)));
        }
    }
    fn full() -> State {
        let account = |i: i32| crate::usage::Account {
            name: format!("tai.khoan.{i}"),
            plan: "team".into(),
            active: i == 0,
            reading: (i < 9).then(|| crate::usage::Reading {
                at: 0,
                limits: [300, 10_080].map(|minutes| {
                    Some(crate::usage::Limit {
                        used: 12.,
                        resets: 9000,
                        minutes,
                    })
                }),
            }),
            ..Default::default()
        };
        let mut s = State::default();
        s.usage.codex = (0..12).map(account).collect();
        s.usage.claude = s.usage.codex[1].reading;
        s.usage.gravity = true;
        s
    }
    #[test]
    fn pages_of_accounts_keep_the_panel_as_it_is() {
        let (s, mut k) = (full(), look());
        let first = usage(&s, &k);
        k.page = 1;
        let second = usage(&s, &k);
        assert_eq!((first.size, account_pages(&s)), (second.size, 2));
        let count = |b: &Board| b.spots.iter().filter(|s| s.act == Act::Switcher).count();
        assert_eq!((count(&first), count(&second)), (6, 5));
    }
    /// The tray with little and much in it, and the places in every state.
    fn shelves() -> Vec<Look> {
        let mut all = vec![];
        for tab in [WORDS, PAPERS, PICTURES] {
            for n in [0, 1, 40] {
                let mut k = Look { tab, ..look() };
                let thing = |i: usize| Thing {
                    name: format!("Dòng {i}"),
                    note: "Văn bản".into(),
                    glyph: "\u{e8d2}",
                    stuck: i.is_multiple_of(2),
                };
                k.kept.rows = (0..n).map(thing).collect();
                k.kept.counts = [n, 99, 0];
                all.push(k);
            }
        }
        let pane = |i: usize| Pane {
            at: [i as f32 / 5., 1., 0.9, 0.01],
            icon: Some(i),
            live: i > 2,
        };
        for n in [0, 3, 40] {
            let mut k = look();
            let desk = |i: usize| Desk {
                name: format!("Bàn {i}"),
                windows: (0..n * i).map(pane).take(6).collect(),
                items: i,
                here: i == 1,
                busy: (i == 2 && n == 3).then(|| "Đang mở 2/6".into()),
            };
            k.places.desks = (0..3).map(desk).collect();
            let row = |i: usize| (format!("Cửa sổ {i}"), i < 3);
            k.places.rows = (0..n).map(row).collect();
            k.places.undo = n > 0;
            k.places.naming = (n > 3).then(|| (1, "Khói".into(), true));
            all.push(k);
        }
        all
    }
    /// Every board with whatever makes it fuller: what it is, what it shows, and whether
    /// the state behind it is a full one.
    fn every() -> Vec<(usize, Look, bool, Board)> {
        let (s, rich) = (State::default(), full());
        let mut all = vec![];
        let mut add = |kind, k: &Look, full: bool| {
            let board = compose(kind, k, if full { &rich } else { &s });
            all.push((kind, k.clone(), full, board));
        };
        let mut k = look();
        add(STATUS, &k, false);
        add(START, &k, false);
        add(USAGE, &k, false);
        add(USAGE, &k, true);
        for tab in 0..4 {
            k.tab = tab;
            add(DAY, &k, false);
            add(DAY, &k, true);
        }
        for k in settings() {
            add(STATUS, &k, false);
        }
        let mut busy = look();
        busy.vitals.tasks = vec![Default::default(); 5];
        busy.vitals.lines = std::array::from_fn(|_| vec![50; crate::vitals::SPAN]);
        add(VITALS, &busy, false);
        busy.vitals.apps = vec![Default::default(); 30];
        for first in [None, Some(Default::default())] {
            busy.vitals.first = first;
            busy.sub = 7;
            add(VITALS, &busy, false);
        }
        let item = |i: u32| crate::startup::Item {
            place: crate::startup::Place::Own,
            key: i.to_string(),
            name: format!("Ứng dụng {i}"),
            app: String::new(),
            on: i.is_multiple_of(2),
            fixed: (i.is_multiple_of(3)).then_some("Cần quyền quản trị"),
            gone: i.is_multiple_of(5),
            line: String::new(),
        };
        for (n, undo) in [(0, 0), (3, 1), (20, 4)] {
            (busy.sub, busy.undo) = (8, undo);
            busy.boot = (0..n).map(item).collect();
            add(VITALS, &busy, false);
        }
        (busy.sub, busy.services) = (9, vec![]);
        for _ in 0..6 {
            let (name, loses, runs) = ("Tìm kiếm", "Chậm hơn", true);
            let one = crate::startup::Service { name, loses, runs };
            busy.services.push(one);
        }
        add(VITALS, &busy, false);
        busy.sub = 0;
        let place = |n: u8| folders::Place {
            glyph: "",
            name: format!("Nơi {n}"),
            room: (n > 5).then(|| (50, "1 GB".into())),
            path: Default::default(),
        };
        busy.files.places = (0..9).map(place).collect();
        add(FILES, &busy, false);
        let row = Lying {
            name: "Tệp".into(),
            note: "1 KB   01/01/2026".into(),
            ..Default::default()
        };
        busy.files.rows = vec![row; 30];
        add(FILES, &busy, false);
        for n in 0..=TILES {
            let pages = if n == TILES { 3 } else { 1 };
            busy.windows = (vec![("Cửa sổ".into(), n % 2 == 0); n], 0, [0, pages]);
            add(SWITCH, &busy, false);
        }
        for k in menus() {
            add(LIST, &k, false);
        }
        let mut pages = menus();
        for k in pages.iter_mut().filter(|k| !k.about.as_ref().unwrap().desk) {
            k.about.as_mut().unwrap().items.truncate(6);
            add(START, k, false);
            add(FILES, k, false);
        }
        for k in shelves() {
            add(
                if k.places.desks.is_empty() {
                    KEEP
                } else {
                    DESKS
                },
                &k,
                false,
            );
        }
        k.query = "a".into();
        add(START, &k, false);
        for n in [1, 9, 40] {
            let find = Find {
                name: "Bản thảo".into(),
                note: "Studio".into(),
                glyph: (n == 9).then_some("\u{e8a9}"),
            };
            let mut k = k.clone();
            k.finds = vec![find; n];
            add(START, &k, false);
            k.apps.clear();
            add(START, &k, false);
        }
        k.answer = Some(("", "1".into(), "Chép"));
        add(START, &k, false);
        all
    }
    #[test]
    fn nothing_leaves_its_panel_and_no_two_controls_overlap() {
        for (n, (.., b)) in every().iter().enumerate() {
            let [w, h] = b.size;
            for m in &b.marks {
                let [x, y, dx, dy] = m.bounds();
                assert!(
                    x >= 8 && y >= 8 && x + dx <= w - 8 && y + dy <= h - 8,
                    "{n} {m:?}"
                );
            }
            for (i, a) in b.spots.iter().enumerate() {
                let [x, y, dx, dy] = a.at;
                assert_eq!(b.hit(x + dx / 2, y + dy / 2), Some(i));
                for c in &b.spots[i + 1..] {
                    let [u, v, du, dv] = c.at;
                    // The icon of a row means it. It lies in this row, whole, and on top.
                    // So does what the card of a place says about it.
                    if matches!((a.act, c.act), (Act::Desk(m), Act::More(n)) if m == n) {
                        assert!(u >= x && v >= y && u + du <= x + dx && v + dv <= y + dy);
                        assert_eq!(
                            b.hit(u + du / 2, v + dv / 2).map(|i| b.spots[i].act),
                            Some(c.act)
                        );
                        continue;
                    }
                    if matches!((a.act, c.act), (Act::App(m), Act::Mark(n)) if m == n) {
                        assert!(u >= x && v >= y && u + du < x + dx / 2 && v + dv <= y + dy);
                        assert_eq!(
                            b.hit(u + du / 2, v + dv / 2).map(|i| b.spots[i].act),
                            Some(c.act)
                        );
                        continue;
                    }
                    assert!(
                        x + dx <= u || u + du <= x || y + dy <= v || v + dv <= y,
                        "{n}: {a:?} {c:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn every_control_can_be_reached_with_the_arrows() {
        let s = State::default();
        let k = look();
        for b in [
            controls(&s, &k),
            today(&s, &k),
            start(&k),
            usage(&full(), &k),
        ]
        .into_iter()
        .chain(settings().iter().map(|k| controls(&s, k)))
        .chain(menus().iter().map(|k| menu(&s, k)))
        .chain(shelves().iter().map(|k| match k.places.desks.len() {
            0 => keep(k),
            _ => desks(k),
        })) {
            let mut seen = vec![false; b.spots.len()];
            let mut open = vec![0];
            while let Some(i) = open.pop() {
                if std::mem::replace(&mut seen[i], true) {
                    continue;
                }
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    open.extend(b.toward(i, dx, dy));
                }
            }
            assert!(seen.iter().all(|v| *v), "{seen:?}");
        }
    }
    #[test]
    fn a_drag_of_the_volume_only_touches_the_slider() {
        let s = State::default();
        let mut k = look();
        let old = controls(&s, &k);
        k.level = Some(57);
        let bar = old.spots.iter().find(|s| s.act == Act::Level).unwrap().at;
        let [x, y, w, h] = bar;
        let [l, t, r, b] = controls(&s, &k).damage(&old).unwrap();
        assert!(l >= x && t >= y && r <= x + w && b <= y + h);
        assert!(l < r && t < b);
        // Nothing changed, nothing to draw.
        let [l, _, r, _] = old.damage(&old).unwrap();
        assert!(l > r);
        assert_eq!(start(&k).damage(&old), None);
        // The same marks in another language are another picture everywhere.
        let other = Board {
            english: true,
            ..old.clone()
        };
        assert_eq!(other.damage(&old), None);
    }
    #[test]
    fn the_calendar_agrees_with_known_days() {
        assert_eq!(day_number([1970, 1, 1]), 0);
        assert_eq!(day_number([2000, 3, 1]), 11_017);
        // 29 December 2026 is a Tuesday.
        assert_eq!((day_number([2026, 12, 29]) + 3).rem_euclid(7), 1);
        for n in (-200_000..200_000).step_by(37) {
            assert_eq!(day_number(date_of(n)), n);
        }
    }
    #[test]
    fn the_slider_covers_the_whole_range() {
        let at = [16, 132, 336, 38];
        assert_eq!((gain(at, 0), gain(at, 400)), (0, 100));
        assert!((49..=50).contains(&gain(at, 16 + 168)));
    }
    /// Whoever cannot see an icon still has to be told what it does, and must be able
    /// to tell two buttons apart.
    #[test]
    fn every_button_has_a_name_of_its_own() {
        use crate::reader::Role;
        let (s, rich) = (State::default(), full());
        for (kind, k, full, b) in every() {
            let parts = spoken::parts(&b, kind, &k, if full { &rich } else { &s });
            let mut keys = std::collections::HashSet::new();
            let mut spots: Vec<usize> = vec![];
            for (p, spot) in &parts {
                let known = p.name.chars().any(char::is_alphanumeric);
                assert!(known, "{kind} {} {p:?}", k.sub);
                let glyph = |c: char| ('\u{e000}'..='\u{f8ff}').contains(&c);
                assert!(!p.name.contains(glyph) && !p.hint.contains(glyph), "{p:?}");
                assert!(!p.name.contains('\u{2060}'), "{p:?}");
                assert!(keys.insert(p.key), "twice {kind}: {p:?}");
                assert_eq!(
                    spot.is_some(),
                    matches!(p.role, Role::Button(_) | Role::Slider(_))
                );
                spots.extend(spot);
            }
            spots.sort_unstable();
            assert!(spots.into_iter().eq(0..b.spots.len()));
        }
    }
    /// With `--nocapture` this prints what a reader hears, to be read by a person.
    #[test]
    fn a_panel_reads_like_a_sentence() {
        let (s, k) = (full(), look());
        let hear = |kind, k: &Look| {
            let b = compose(kind, k, &s);
            let parts = spoken::parts(&b, kind, k, &s);
            for (p, _) in &parts {
                println!("  {:?} | {} | {}", p.role, p.name, p.hint);
            }
            parts.into_iter().map(|p| p.0).collect::<Vec<_>>()
        };
        for (kind, k) in [(STATUS, &k), (DAY, &k), (USAGE, &k)] {
            println!("{}", spoken::title(kind, k));
            hear(kind, k);
        }
        for k in &settings()[1..7] {
            println!("{}", spoken::title(STATUS, k));
            hear(STATUS, k);
        }
        for k in menus().iter().take(2) {
            println!("{}", spoken::title(LIST, k));
            hear(LIST, k);
        }
        let first = hear(STATUS, &k);
        let find = |name: &str| first.iter().find(|p| p.name.starts_with(name)).unwrap();
        assert_eq!(find("Âm lượng").role, crate::reader::Role::Slider(56));
        let quiet = crate::reader::State::Switch(false);
        assert_eq!(find("Yên lặng").role, crate::reader::Role::Button(quiet));
    }
}
