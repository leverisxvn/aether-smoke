//! What a screen reader is told about the strip and the panels.
//!
//! A window hands over a plain list of its parts: everything that can be pressed, and
//! every line that can only be read. The calls of a reader arrive on threads of their
//! own. They see that list and nothing else, and what they ask for is done by the
//! window itself, the way a key would do it.
#![allow(non_snake_case, non_upper_case_globals)]
use std::{
    cell::RefCell,
    collections::VecDeque,
    hash::{Hash, Hasher},
    ptr::null_mut,
    sync::{Arc, Mutex, MutexGuard},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::ClientToScreen,
        System::{Com::SAFEARRAY, Ole::*, Variant::VT_I4},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::{BSTR, Error, HRESULT, IUnknown, Interface, PCWSTR, Result, VARIANT, implement},
};

/// Posted to the window when somebody wants to know, or wants something done.
pub(super) const ASKED: u32 = WM_APP + 71;
/// More than one hand could ask for before the window has a moment.
const PATIENCE: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum State {
    #[default]
    Plain,
    /// It is on or off.
    Switch(bool),
    /// One of several, and whether it is the one.
    Choice(bool),
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Role {
    Button(State),
    Slider(u8),
    /// What is written in it. None when nobody may hear that.
    Edit(Option<String>),
    Text,
}
/// `key` says what a part is, not where. A list that moves keeps its keys, and with
/// them the reader keeps its place.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part {
    pub key: u64,
    pub name: String,
    pub hint: String,
    pub role: Role,
    /// Left, top, width and height in pixels of the window.
    pub at: [i32; 4],
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Wish {
    Press,
    Focus,
    Write(String),
    Slide(u8),
}
pub(super) fn key(of: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}
/// The second of two that are called the same is another one.
pub(super) fn tell_apart(parts: &mut [Part]) {
    let mut seen = std::collections::HashMap::<u64, u64>::new();
    for p in parts {
        let n = seen.entry(p.key).or_default();
        *n += 1;
        if *n > 1 {
            p.key = key((p.key, *n));
        }
    }
}

struct Model {
    hwnd: HWND,
    name: String,
    asked: bool,
    parts: Vec<(i32, Part)>,
    focus: Option<i32>,
    last: i32,
    wishes: VecDeque<(u64, Wish)>,
}
type Shared = Arc<Mutex<Model>>;
fn open(m: &Shared) -> MutexGuard<'_, Model> {
    // A list is whole at every moment, also after somebody has failed while reading it.
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn gone() -> Error {
    Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))
}
// This version of the bindings has no word for "S_OK and nothing".
fn nothing<T>() -> Result<T> {
    Err(Error::from_hresult(S_OK))
}

/// Zero is the window itself.
#[derive(Clone)]
struct Node(Shared, i32);
impl Node {
    fn part<T>(&self, f: impl FnOnce(&Part, bool) -> T) -> Result<T> {
        let m = open(&self.0);
        let (_, p) = m.parts.iter().find(|p| p.0 == self.1).ok_or_else(gone)?;
        Ok(f(p, m.focus == Some(self.1)))
    }
    fn alive(&self) -> Result<HWND> {
        let m = open(&self.0);
        let here = self.1 == 0 || m.parts.iter().any(|p| p.0 == self.1);
        if here && m.hwnd.0 != 0 {
            Ok(m.hwnd)
        } else {
            Err(gone())
        }
    }
    fn wish(&self, wish: Wish) -> Result<()> {
        let key = self.part(|p, _| p.key)?;
        let mut m = open(&self.0);
        if m.wishes.len() >= PATIENCE {
            return Err(gone());
        }
        m.wishes.push_back((key, wish));
        if let Err(e) = unsafe { PostMessageW(m.hwnd, ASKED, WPARAM(0), LPARAM(0)) } {
            m.wishes.pop_back();
            return Err(e);
        }
        Ok(())
    }
    fn simple(&self) -> IRawElementProviderSimple {
        if self.1 == 0 {
            Root(self.clone()).into()
        } else {
            Leaf(self.clone()).into()
        }
    }
    fn fragment(&self, id: Option<i32>) -> Result<IRawElementProviderFragment> {
        match id {
            Some(id) => Node(self.0.clone(), id).simple().cast(),
            None => nothing(),
        }
    }
    fn bounds(&self) -> Result<UiaRect> {
        let hwnd = self.alive()?;
        let [x, y, w, h] = if self.1 == 0 {
            let mut r = RECT::default();
            unsafe { GetClientRect(hwnd, &mut r)? }
            [0, 0, r.right, r.bottom]
        } else {
            self.part(|p, _| p.at)?
        };
        let mut at = POINT { x, y };
        unsafe { ClientToScreen(hwnd, &mut at).ok()? }
        Ok(UiaRect {
            left: at.x as f64,
            top: at.y as f64,
            width: w as f64,
            height: h as f64,
        })
    }
    fn root_property(&self, k: UIA_PROPERTY_ID) -> VARIANT {
        let m = open(&self.0);
        match k {
            UIA_ControlTypePropertyId => VARIANT::from(UIA_PaneControlTypeId.0),
            UIA_NamePropertyId => m.name.as_str().into(),
            UIA_FrameworkIdPropertyId => "Aether".into(),
            UIA_IsControlElementPropertyId
            | UIA_IsContentElementPropertyId
            | UIA_IsEnabledPropertyId
            | UIA_IsKeyboardFocusablePropertyId => true.into(),
            _ => VARIANT::default(),
        }
    }
    fn property(&self, k: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if self.1 == 0 {
            self.alive()?;
            return Ok(self.root_property(k));
        }
        self.part(|p, focus| {
            let live = !matches!(p.role, Role::Text);
            match k {
                UIA_ControlTypePropertyId => VARIANT::from(
                    match p.role {
                        Role::Button(State::Plain) => UIA_ButtonControlTypeId,
                        Role::Button(State::Switch(_)) => UIA_CheckBoxControlTypeId,
                        Role::Button(State::Choice(_)) => UIA_RadioButtonControlTypeId,
                        Role::Slider(_) => UIA_SliderControlTypeId,
                        Role::Edit(_) => UIA_EditControlTypeId,
                        Role::Text => UIA_TextControlTypeId,
                    }
                    .0,
                ),
                UIA_AutomationIdPropertyId => format!("{:016x}", p.key).as_str().into(),
                UIA_NamePropertyId => p.name.as_str().into(),
                UIA_HelpTextPropertyId if !p.hint.is_empty() => p.hint.as_str().into(),
                UIA_FrameworkIdPropertyId => "Aether".into(),
                UIA_IsControlElementPropertyId
                | UIA_IsContentElementPropertyId
                | UIA_IsEnabledPropertyId => true.into(),
                UIA_IsKeyboardFocusablePropertyId => live.into(),
                UIA_HasKeyboardFocusPropertyId => focus.into(),
                UIA_IsPasswordPropertyId => matches!(p.role, Role::Edit(None)).into(),
                _ => VARIANT::default(),
            }
        })
    }
    fn pattern(&self, k: UIA_PATTERN_ID) -> Result<IUnknown> {
        if self.1 == 0 {
            return nothing();
        }
        let role = self.part(|p, _| p.role.clone())?;
        let n = self.clone();
        match (k, role) {
            (UIA_InvokePatternId, Role::Button(State::Plain)) => {
                IInvokeProvider::from(Press(n)).cast()
            }
            (UIA_TogglePatternId, Role::Button(State::Switch(_))) => {
                IToggleProvider::from(Switch(n)).cast()
            }
            (UIA_SelectionItemPatternId, Role::Button(State::Choice(_))) => {
                ISelectionItemProvider::from(Choice(n)).cast()
            }
            (UIA_RangeValuePatternId, Role::Slider(_)) => {
                IRangeValueProvider::from(Slider(n)).cast()
            }
            (UIA_ValuePatternId, Role::Edit(Some(_))) => IValueProvider::from(Edit(n)).cast(),
            _ => nothing(),
        }
    }
    fn navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let id = {
            let m = open(&self.0);
            let at = |i: usize| m.parts.get(i).map(|p| p.0);
            if self.1 == 0 {
                match d {
                    NavigateDirection_FirstChild => at(0),
                    NavigateDirection_LastChild => m.parts.last().map(|p| p.0),
                    _ => None,
                }
            } else {
                let i = m.parts.iter().position(|p| p.0 == self.1);
                let i = i.ok_or_else(gone)?;
                match d {
                    NavigateDirection_Parent => Some(0),
                    NavigateDirection_NextSibling => at(i + 1),
                    NavigateDirection_PreviousSibling => i.checked_sub(1).and_then(at),
                    _ => None,
                }
            }
        };
        self.fragment(id)
    }
    fn runtime_id(&self) -> Result<*mut SAFEARRAY> {
        if self.1 == 0 {
            return Ok(null_mut());
        }
        unsafe {
            let array = SafeArrayCreateVector(VT_I4, 0, 2);
            if array.is_null() {
                return Err(Error::from_hresult(E_OUTOFMEMORY));
            }
            for (i, value) in [UiaAppendRuntimeId as i32, self.1].iter().enumerate() {
                let put = SafeArrayPutElement(array, &(i as i32), std::ptr::from_ref(value).cast());
                if let Err(e) = put {
                    let _ = SafeArrayDestroy(array);
                    return Err(e);
                }
            }
            Ok(array)
        }
    }
}
#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
struct Root(Node);
#[implement(IRawElementProviderSimple, IRawElementProviderFragment)]
struct Leaf(Node);
macro_rules! provider {
    ($t:ty) => {
        impl IRawElementProviderSimple_Impl for $t {
            fn ProviderOptions(&self) -> Result<ProviderOptions> {
                Ok(ProviderOptions_ServerSideProvider)
            }
            fn GetPatternProvider(&self, k: UIA_PATTERN_ID) -> Result<IUnknown> {
                self.0.pattern(k)
            }
            fn GetPropertyValue(&self, k: UIA_PROPERTY_ID) -> Result<VARIANT> {
                self.0.property(k)
            }
            fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
                if self.0.1 != 0 {
                    return nothing();
                }
                unsafe { UiaHostProviderFromHwnd(self.0.alive()?) }
            }
        }
        impl IRawElementProviderFragment_Impl for $t {
            fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
                self.0.navigate(d)
            }
            fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
                self.0.runtime_id()
            }
            fn BoundingRectangle(&self) -> Result<UiaRect> {
                self.0.bounds()
            }
            fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
                Ok(null_mut())
            }
            fn SetFocus(&self) -> Result<()> {
                if self.0.1 == 0 {
                    return Ok(());
                }
                self.0.wish(Wish::Focus)
            }
            fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
                Ok(Root(Node(self.0.0.clone(), 0)).into())
            }
        }
    };
}
provider!(Root);
provider!(Leaf);
impl IRawElementProviderFragmentRoot_Impl for Root {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let r = self.0.bounds()?;
        let (x, y) = ((x - r.left) as i32, (y - r.top) as i32);
        let under = |p: &&(i32, Part)| {
            let [l, t, w, h] = p.1.at;
            (l..l + w).contains(&x) && (t..t + h).contains(&y)
        };
        // What can be pressed lies above what can be read.
        let id = {
            let m = open(&self.0.0);
            let live = |p: &&(i32, Part)| !matches!(p.1.role, Role::Text);
            let hit = m.parts.iter().rev().filter(live).find(under);
            hit.or_else(|| m.parts.iter().rev().find(under))
                .map_or(0, |p| p.0)
        };
        self.0.fragment(Some(id))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let id = open(&self.0.0).focus;
        self.0.fragment(id)
    }
}
#[implement(IInvokeProvider)]
struct Press(Node);
impl IInvokeProvider_Impl for Press {
    fn Invoke(&self) -> Result<()> {
        self.0.wish(Wish::Press)
    }
}
#[implement(IToggleProvider)]
struct Switch(Node);
impl IToggleProvider_Impl for Switch {
    fn Toggle(&self) -> Result<()> {
        self.0.wish(Wish::Press)
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        self.0.part(|p, _| match p.role {
            Role::Button(State::Switch(true)) => ToggleState_On,
            _ => ToggleState_Off,
        })
    }
}
#[implement(ISelectionItemProvider)]
struct Choice(Node);
impl ISelectionItemProvider_Impl for Choice {
    fn Select(&self) -> Result<()> {
        self.0.wish(Wish::Press)
    }
    fn AddToSelection(&self) -> Result<()> {
        self.Select()
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        Err(Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32)))
    }
    fn IsSelected(&self) -> Result<BOOL> {
        self.0
            .part(|p, _| (p.role == Role::Button(State::Choice(true))).into())
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}
#[implement(IValueProvider)]
struct Edit(Node);
impl IValueProvider_Impl for Edit {
    fn SetValue(&self, value: &PCWSTR) -> Result<()> {
        let bad = || Error::from_hresult(E_INVALIDARG);
        if value.is_null() {
            return Err(bad());
        }
        let text = unsafe { value.to_string() }.map_err(|_| bad())?;
        if text.len() > 128 || text.chars().any(char::is_control) {
            return Err(bad());
        }
        self.0.wish(Wish::Write(text))
    }
    fn Value(&self) -> Result<BSTR> {
        self.0.part(|p, _| match &p.role {
            Role::Edit(Some(v)) => Ok(v.as_str().into()),
            _ => Err(gone()),
        })?
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(FALSE)
    }
}
#[implement(IRangeValueProvider)]
struct Slider(Node);
impl IRangeValueProvider_Impl for Slider {
    fn SetValue(&self, v: f64) -> Result<()> {
        if !(0.0..=100.0).contains(&v) {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        self.0.wish(Wish::Slide(v.round() as u8))
    }
    fn Value(&self) -> Result<f64> {
        self.0.part(|p, _| match p.role {
            Role::Slider(n) => Ok(n as f64),
            _ => Err(gone()),
        })?
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(FALSE)
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(0.)
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(100.)
    }
    fn LargeChange(&self) -> Result<f64> {
        Ok(10.)
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(1.)
    }
}

thread_local! {static HOSTS: RefCell<Vec<(HWND, Shared)>> = const { RefCell::new(vec![]) };}
/// The answer of a window to WM_GETOBJECT, if it is one that speaks.
pub(super) fn object(h: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    if l.0 as i32 != UiaRootObjectId {
        return None;
    }
    let find = |v: &Vec<(HWND, Shared)>| v.iter().find(|m| m.0 == h).map(|m| m.1.clone());
    let shared = HOSTS.with(|v| v.try_borrow().ok().and_then(|v| find(&v)))?;
    let first = !std::mem::replace(&mut open(&shared).asked, true);
    if first {
        unsafe {
            let _ = PostMessageW(h, ASKED, WPARAM(0), LPARAM(0));
        }
    }
    let root = Node(shared, 0).simple();
    Some(unsafe { UiaReturnRawElementProvider(h, w, l, &root) })
}
/// One window that speaks, as long as this is kept.
pub(super) struct Reader(Shared);
impl Reader {
    pub fn new(hwnd: HWND, name: &str) -> Self {
        let shared = Arc::new(Mutex::new(Model {
            hwnd,
            name: crate::words::say(name).into_owned(),
            asked: false,
            parts: vec![],
            focus: None,
            last: 0,
            wishes: VecDeque::new(),
        }));
        HOSTS.with_borrow_mut(|v| v.push((hwnd, shared.clone())));
        Self(shared)
    }
    /// Whether anybody would hear it. Without a reader nothing is copied or compared.
    pub fn heard(&self) -> bool {
        open(&self.0).asked || unsafe { UiaClientsAreListening() }.as_bool()
    }
    /// The parts as they are now, and the one the keys are on.
    pub fn tell(&self, name: &str, mut parts: Vec<Part>, focus: Option<u64>) {
        tell_apart(&mut parts);
        let root = Node(self.0.clone(), 0);
        let mut m = open(&self.0);
        let mut old = std::mem::take(&mut m.parts);
        let before: Vec<i32> = old.iter().map(|p| p.0).collect();
        let mut news = vec![];
        for part in parts {
            // Another kind of thing is another thing, though it stands for the same.
            let kind = |p: &Part| std::mem::discriminant(&p.role);
            let known = old
                .iter()
                .position(|(_, p)| p.key == part.key && kind(p) == kind(&part));
            let id = match known.map(|i| old.swap_remove(i)) {
                Some((id, p)) => {
                    if p.name != part.name || p.role != part.role {
                        news.push((id, p, part.clone()));
                    }
                    id
                }
                None => {
                    m.last += 1;
                    m.last
                }
            };
            m.parts.push((id, part));
        }
        let other = !before.iter().eq(m.parts.iter().map(|p| &p.0));
        let focus = focus.and_then(|k| m.parts.iter().find(|p| p.1.key == k).map(|p| p.0));
        let moved = focus != m.focus;
        m.focus = focus;
        let name = crate::words::say(name);
        if m.name != name {
            m.name = name.into_owned();
        }
        drop(m);
        if !(other || moved || !news.is_empty()) || !unsafe { UiaClientsAreListening() }.as_bool() {
            return;
        }
        let node = |id| Node(root.0.clone(), id).simple();
        unsafe {
            if other {
                let how = StructureChangeType_ChildrenInvalidated;
                let _ = UiaRaiseStructureChangedEvent(&root.simple(), how, null_mut(), 0);
            }
            for (id, a, b) in news {
                let change = |what, a: VARIANT, b: VARIANT| {
                    let _ = UiaRaiseAutomationPropertyChangedEvent(&node(id), what, &a, &b);
                };
                if a.name != b.name {
                    change(
                        UIA_NamePropertyId,
                        a.name.as_str().into(),
                        b.name.as_str().into(),
                    );
                }
                match (a.role, b.role) {
                    (Role::Slider(a), Role::Slider(b)) if a != b => change(
                        UIA_RangeValueValuePropertyId,
                        (a as f64).into(),
                        (b as f64).into(),
                    ),
                    (Role::Edit(Some(a)), Role::Edit(Some(b))) if a != b => change(
                        UIA_ValueValuePropertyId,
                        a.as_str().into(),
                        b.as_str().into(),
                    ),
                    (Role::Button(a), Role::Button(b)) if a != b => match (a, b) {
                        (State::Switch(a), State::Switch(b)) => change(
                            UIA_ToggleToggleStatePropertyId,
                            (a as i32).into(),
                            (b as i32).into(),
                        ),
                        (_, State::Choice(true)) => {
                            let what = UIA_SelectionItem_ElementSelectedEventId;
                            let _ = UiaRaiseAutomationEvent(&node(id), what);
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            if moved && let Some(id) = focus {
                let _ = UiaRaiseAutomationEvent(&node(id), UIA_AutomationFocusChangedEventId);
            }
        }
    }
    /// The next thing somebody has asked for, by the key of the part.
    pub fn wish(&self) -> Option<(u64, Wish)> {
        open(&self.0).wishes.pop_front()
    }
    /// Read aloud once, without anything to move to. A later word replaces an earlier
    /// one that has not been said yet.
    pub fn say(&self, words: &str) {
        if words.is_empty() || !unsafe { UiaClientsAreListening() }.as_bool() {
            return;
        }
        let root = Node(self.0.clone(), 0).simple();
        unsafe {
            let _ = UiaRaiseNotificationEvent(
                &root,
                NotificationKind_Other,
                NotificationProcessing_MostRecent,
                &BSTR::from(&*crate::words::say(words)),
                &BSTR::from("Aether"),
            );
        }
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        let (hwnd, asked) = {
            let mut m = open(&self.0);
            m.parts.clear();
            m.wishes.clear();
            (std::mem::take(&mut m.hwnd), m.asked)
        };
        let _ = HOSTS.try_with(|v| {
            if let Ok(mut v) = v.try_borrow_mut() {
                v.retain(|m| !Arc::ptr_eq(&m.1, &self.0));
            }
        });
        if asked {
            unsafe {
                let _ = UiaDisconnectProvider(&Node(self.0.clone(), 0).simple());
                UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn part(name: &str, role: Role) -> Part {
        Part {
            key: key(name),
            name: name.into(),
            hint: String::new(),
            role,
            at: [0, 0, 10, 10],
        }
    }
    fn id(r: &Reader, name: &str) -> i32 {
        let m = open(&r.0);
        m.parts.iter().find(|p| p.1.name == name).unwrap().0
    }
    /// A list that is sorted anew keeps the place of the reader, and one that has lost
    /// a line does not press the line that came in its place.
    #[test]
    fn a_reader_keeps_its_place_in_a_list_that_moves() {
        let r = Reader::new(HWND(1), "Start");
        let list = |names: &[&str]| -> Vec<Part> {
            let plain = Role::Button(State::Plain);
            names.iter().map(|n| part(n, plain.clone())).collect()
        };
        r.tell("Start", list(&["a", "b", "c"]), Some(key("b")));
        let b = id(&r, "b");
        assert_eq!(open(&r.0).focus, Some(b));
        r.tell("Start", list(&["c", "b", "a"]), Some(key("b")));
        assert_eq!((id(&r, "b"), open(&r.0).focus), (b, Some(b)));
        r.tell("Start", list(&["c", "a"]), None);
        assert!(Node(r.0.clone(), b).part(|_, _| ()).is_err());
        assert!(Node(r.0.clone(), b).wish(Wish::Press).is_err());
        r.tell("Start", list(&["c", "b", "a"]), None);
        assert_ne!(id(&r, "b"), b, "It is another line that is called the same");
    }
    #[test]
    fn two_of_the_same_name_are_two() {
        let r = Reader::new(HWND(1), "Start");
        let two = vec![part("a", Role::Text), part("a", Role::Text)];
        r.tell("Start", two, None);
        let m = open(&r.0);
        assert_ne!(m.parts[0].1.key, m.parts[1].1.key);
        assert_ne!(m.parts[0].0, m.parts[1].0);
    }
    #[test]
    fn a_password_has_no_value() {
        let r = Reader::new(HWND(1), "Wi-Fi");
        r.tell("Wi-Fi", vec![part("p", Role::Edit(None))], None);
        let n = Node(r.0.clone(), id(&r, "p"));
        assert!(n.pattern(UIA_ValuePatternId).is_err());
        assert!(Edit(n).Value().is_err());
    }
    #[test]
    fn nonsense_is_not_taken() {
        let r = Reader::new(HWND(1), "Start");
        r.tell(
            "Start",
            vec![
                part("v", Role::Slider(20)),
                part("q", Role::Edit(Some("x".into()))),
            ],
            None,
        );
        let v = Slider(Node(r.0.clone(), id(&r, "v")));
        assert_eq!(v.Value().unwrap(), 20.);
        assert!(v.SetValue(f64::NAN).is_err() && v.SetValue(101.).is_err());
        let q = Edit(Node(r.0.clone(), id(&r, "q")));
        assert!(q.SetValue(&windows::core::w!("a\nb")).is_err());
        assert!(r.wish().is_none());
    }
}
