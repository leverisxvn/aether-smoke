//! The settings of Windows that the shell changes by itself: Wi-Fi, Bluetooth,
//! where sound goes, how bright the screen is, how much power is spent. All of
//! it is slow or may block, so it happens on one thread that lives as long as
//! the panel that shows it.
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, RecvTimeoutError, Sender},
};
use std::time::{Duration, Instant};
use windows::{
    Devices::{
        Enumeration::{
            DeviceInformation, DeviceInformationKind, DeviceInformationUpdate,
            DevicePairingResultStatus, DeviceWatcher,
        },
        Radios::{Radio, RadioAccessStatus, RadioKind, RadioState},
    },
    Foundation::{IPropertyValue, TypedEventHandler},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Media::{
            Audio::*,
            KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0},
        },
        NetworkManagement::WiFi::*,
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        },
        System::{
            Com::*,
            IO::DeviceIoControl,
            LibraryLoader::{GetProcAddress, LoadLibraryW},
        },
        UI::Shell::PropertiesSystem::PROPERTYKEY,
    },
    core::{GUID, HRESULT, HSTRING, IInspectable, IUnknown, Interface, PCWSTR, PWSTR, s, w},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Reach {
    #[default]
    Asking,
    Ready,
    /// Windows shows networks only to programs that may know the location.
    Denied,
    Missing,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub name: String,
    pub profile: String,
    /// 0 to 4.
    pub bars: u8,
    pub locked: bool,
    pub known: bool,
    pub on: bool,
    /// Signs in with more than a password.
    pub office: bool,
    pub auth: i32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gadget {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub paired: bool,
    /// Sound can be sent to it, which is what connecting means here.
    pub sound: bool,
    pub group: String,
    pub busy: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub head: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    pub wifi: Option<bool>,
    pub reach: Reach,
    pub nets: Vec<Net>,
    /// The network that is being joined, and what went wrong with the last one.
    pub joining: Option<String>,
    pub refused: Option<String>,
    pub blue: Option<bool>,
    pub gadgets: Vec<Gadget>,
    pub seeking: bool,
    pub outputs: Vec<Output>,
    pub light: Option<u8>,
    /// 0 saves, 1 balances, 2 is fast.
    pub mode: Option<u8>,
    /// Refresh rates of the screen at its present size, and the one in use.
    pub rates: Vec<u32>,
    pub rate: u32,
    /// Its sizes, the largest one first, and the one in use.
    pub sizes: Vec<[u32; 2]>,
    pub size: [u32; 2],
}
pub enum Ask {
    /// What the panel shows now. 0 is the first page.
    Look(u8),
    Wifi(bool),
    Join(String, Option<Secret>),
    Leave,
    Blue(bool),
    Seek,
    Gadget(usize),
    Output(usize),
    Light(u8),
    Mode(u8),
    Rate(u32),
    Size([u32; 2]),
    /// The size on trial stays, or it goes.
    Hold(bool),
    /// Windows no longer knows this network, or this device.
    Forget(String),
    Unpair(String),
}
/// A password on its way from the keyboard to Windows. It is never written
/// down here, and its memory is wiped behind it.
#[derive(Default)]
pub struct Secret(String);
impl Secret {
    pub fn push(&mut self, c: char) {
        // Never grows in place: a reallocation would leave a copy behind.
        if self.0.capacity() < 256 {
            let mut room = String::with_capacity(256);
            room.push_str(&self.0);
            self.wipe();
            self.0 = room;
        }
        if self.0.len() < 64 {
            self.0.push(c);
        }
    }
    pub fn pop(&mut self) {
        self.0.pop();
    }
    pub fn len(&self) -> usize {
        self.0.chars().count()
    }
    fn wipe(&mut self) {
        let mut raw = std::mem::take(&mut self.0).into_bytes();
        raw.resize(raw.capacity(), 0);
        raw.fill(0);
        std::hint::black_box(&raw);
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        self.wipe();
    }
}

pub struct System {
    shared: Arc<Mutex<Machine>>,
    asks: Sender<Ask>,
}
impl System {
    pub fn start() -> Self {
        let shared = Arc::new(Mutex::new(Machine {
            light: match stand() {
                s if s.inside => near_light(),
                s => s.light,
            },
            mode: mode(),
            ..Default::default()
        }));
        let (asks, inbox) = mpsc::channel();
        let out = shared.clone();
        let _ = std::thread::Builder::new()
            .name("System".into())
            .spawn(move || unsafe {
                let ready = CoInitializeEx(None, COINIT_MULTITHREADED);
                Worker::new(out).run(&inbox);
                if ready.is_ok() {
                    CoUninitialize();
                }
            });
        Self { shared, asks }
    }
    pub fn now(&self) -> Machine {
        self.shared.lock().map(|m| m.clone()).unwrap_or_default()
    }
    pub fn ask(&self, ask: Ask) {
        let _ = self.asks.send(ask);
    }
}
struct Worker {
    out: Arc<Mutex<Machine>>,
    air: Option<Air>,
    page: u8,
    seek: Option<(Search, Instant)>,
}
impl Worker {
    fn new(out: Arc<Mutex<Machine>>) -> Self {
        Self {
            out,
            air: Air::open(),
            page: 0,
            seek: None,
        }
    }
    fn set(&self, change: impl FnOnce(&mut Machine)) {
        if let Ok(mut m) = self.out.lock() {
            change(&mut m)
        }
    }
    fn get<T>(&self, read: impl FnOnce(&Machine) -> T) -> Option<T> {
        self.out.lock().ok().map(|m| read(&m))
    }
    fn run(mut self, inbox: &Receiver<Ask>) {
        self.refresh();
        loop {
            // Nothing on the first page changes by itself.
            let wait = match self.page {
                0 => Duration::from_secs(6),
                _ if self.seek.is_some() => Duration::from_millis(400),
                _ => Duration::from_millis(2500),
            };
            let mut ask = match inbox.recv_timeout(wait) {
                Ok(ask) => Some(ask),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            // A hand on a slider is faster than some screens.
            while matches!(ask, Some(Ask::Light(_))) {
                match inbox.try_recv() {
                    Ok(next @ Ask::Light(_)) => ask = Some(next),
                    Ok(next) => {
                        self.act(ask.take().unwrap());
                        ask = Some(next);
                    }
                    Err(_) => break,
                }
            }
            match ask {
                Some(ask) => self.act(ask),
                None => self.refresh(),
            }
        }
        self.quiet();
    }
    fn act(&mut self, ask: Ask) {
        match ask {
            Ask::Look(page) => {
                self.page = page;
                if page != 2 {
                    self.quiet();
                }
                if page == 1
                    && let Some(air) = &self.air
                {
                    air.scan();
                }
            }
            Ask::Light(n) => {
                if set_light(n) {
                    self.set(|m| m.light = Some(n));
                }
                return;
            }
            Ask::Wifi(on) => {
                if radio(RadioKind::WiFi, on) {
                    self.set(|m| {
                        m.wifi = Some(on);
                        m.nets.clear();
                    });
                    std::thread::sleep(Duration::from_millis(600));
                    if let Some(air) = self.air.as_ref().filter(|_| on) {
                        air.scan();
                    }
                }
            }
            Ask::Blue(on) => {
                if radio(RadioKind::Bluetooth, on) {
                    self.set(|m| m.blue = Some(on));
                }
            }
            Ask::Leave => {
                if let Some(air) = &self.air {
                    air.leave();
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
            Ask::Join(name, secret) => self.join(name, secret),
            Ask::Seek => self.look_around(),
            Ask::Gadget(i) => self.gadget(i),
            Ask::Output(i) => {
                if let Some(Some(id)) = self.get(|m| m.outputs.get(i).map(|o| o.id.clone())) {
                    send_sound_to(&id);
                }
            }
            Ask::Mode(n) => {
                set_mode(n);
            }
            Ask::Rate(n) => set_rate(n),
            Ask::Size(size) => try_size(size),
            Ask::Hold(keep) => end_trial(keep),
            Ask::Forget(name) => {
                let known = |n: &&Net| n.known && n.name == name;
                let profile = self.get(|m| m.nets.iter().find(known).map(|n| n.profile.clone()));
                if let (Some(Some(profile)), Some(air)) = (profile, &self.air) {
                    air.forget(&profile);
                    std::thread::sleep(Duration::from_millis(300));
                }
            }
            Ask::Unpair(id) => {
                let _ = DeviceInformation::CreateFromIdAsync(&HSTRING::from(&id))
                    .and_then(|w| w.get())
                    .and_then(|d| d.Pairing())
                    .and_then(|p| p.UnpairAsync())
                    .and_then(|w| w.get());
            }
        }
        self.refresh();
    }
    fn refresh(&mut self) {
        match self.page {
            1 => {
                let on = state(RadioKind::WiFi);
                let (reach, nets) = self
                    .air
                    .as_ref()
                    .map_or((Reach::Missing, vec![]), Air::list);
                self.set(|m| {
                    m.wifi = on;
                    m.reach = if on.is_none() { Reach::Missing } else { reach };
                    m.nets = nets;
                });
            }
            2 => {
                let on = state(RadioKind::Bluetooth);
                let mut list = if on == Some(true) { gadgets() } else { vec![] };
                let ended = self.seek.as_ref().is_some_and(|s| Instant::now() >= s.1);
                if ended || on != Some(true) {
                    self.quiet();
                }
                let old = self.get(|m| m.gadgets.clone()).unwrap_or_default();
                if let Some((search, _)) = &self.seek {
                    list.extend(old.into_iter().filter(|g| !g.paired));
                    for d in search.found.try_iter().flatten() {
                        if let Some(g) = gadget(&d, false).filter(|g| !g.name.is_empty())
                            && !list.iter().any(|o| o.id == g.id || o.name == g.name)
                        {
                            list.push(g);
                        }
                    }
                }
                let seeking = self.seek.is_some();
                self.set(|m| {
                    m.blue = on;
                    m.gadgets = list;
                    m.seeking = seeking;
                });
            }
            3 => {
                let list = outputs();
                self.set(|m| m.outputs = list);
            }
            4 => {
                let (rates, rate) = rates();
                let (sizes, size) = sizes();
                let (light, mode) = (light(), mode());
                self.set(|m| {
                    (m.rates, m.rate) = (rates, rate);
                    (m.sizes, m.size) = (sizes, size);
                    (m.light, m.mode) = (light, mode);
                });
            }
            _ => {
                let all = [RadioKind::WiFi, RadioKind::Bluetooth].map(state);
                let light = light();
                self.set(|m| {
                    [m.wifi, m.blue] = all;
                    m.light = light;
                });
            }
        }
    }
    fn join(&mut self, name: String, secret: Option<Secret>) {
        let net = self.get(|m| m.nets.iter().find(|n| n.name == name).cloned());
        let (Some(Some(net)), Some(air)) = (net, &self.air) else {
            return;
        };
        self.set(|m| {
            m.joining = Some(name.clone());
            m.refused = None;
        });
        let made = !net.known;
        let good = (!made || air.learn(&net, secret.as_ref())) && {
            drop(secret);
            air.join(if made { &net.name } else { &net.profile })
                && (0..40).any(|_| {
                    std::thread::sleep(Duration::from_millis(400));
                    air.current().as_deref() == Some(&*net.name)
                })
        };
        // A wrong password must not stay behind as a network one knows.
        if !good && made {
            air.forget(&net.name);
        }
        self.set(|m| {
            m.joining = None;
            m.refused = (!good).then_some(name);
        });
    }
    fn gadget(&mut self, i: usize) {
        let Some(Some(g)) = self.get(|m| m.gadgets.get(i).cloned()) else {
            return;
        };
        self.set(|m| m.gadgets[i].busy = true);
        if g.paired {
            if !talk(&g.group, !g.on) {
                self.set(|m| m.gadgets[i].busy = false);
                return;
            }
            // Headphones need a moment to answer.
            for _ in 0..12 {
                std::thread::sleep(Duration::from_millis(350));
                if gadgets().iter().any(|n| n.id == g.id && n.on != g.on) {
                    break;
                }
            }
        } else {
            self.quiet();
            // Windows itself asks for the number when a device wants one.
            let done = DeviceInformation::CreateFromIdAsync(&HSTRING::from(&g.id))
                .and_then(|w| w.get())
                .and_then(|d| d.Pairing())
                .and_then(|p| p.PairAsync())
                .and_then(|w| w.get())
                .and_then(|r| r.Status());
            let good = matches!(
                done,
                Ok(DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired)
            );
            self.set(|m| {
                m.refused = (!good).then_some(g.name);
                m.gadgets.retain(|n| n.id != g.id);
            });
        }
    }
    fn look_around(&mut self) {
        self.quiet();
        let end = Instant::now() + Duration::from_secs(25);
        self.seek = Some((Search::start(false), end));
        self.set(|m| m.refused = None);
    }
    fn quiet(&mut self) {
        self.seek = None;
    }
}

// ---------------------------------------------------------------- radios --
fn find(kind: RadioKind) -> Option<Radio> {
    let list = Radio::GetRadiosAsync().and_then(|w| w.get()).ok()?;
    list.into_iter().find(|r| r.Kind() == Ok(kind))
}
fn state(kind: RadioKind) -> Option<bool> {
    Some(find(kind)?.State().ok()? == RadioState::On)
}
fn radio(kind: RadioKind, on: bool) -> bool {
    let may = Radio::RequestAccessAsync().and_then(|w| w.get());
    let to = if on { RadioState::On } else { RadioState::Off };
    may == Ok(RadioAccessStatus::Allowed)
        && find(kind)
            .and_then(|r| r.SetStateAsync(to).and_then(|w| w.get()).ok())
            .is_some_and(|s| s == RadioAccessStatus::Allowed)
}

// ----------------------------------------------------------------- wi-fi --
struct Air(HANDLE, GUID);
fn wide(v: &str) -> Vec<u16> {
    v.encode_utf16().chain([0]).collect()
}
fn narrow(v: &[u16]) -> String {
    String::from_utf16_lossy(v.split(|c| *c == 0).next().unwrap_or_default())
}
fn ssid(v: &DOT11_SSID) -> String {
    let n = (v.uSSIDLength as usize).min(32);
    String::from_utf8_lossy(&v.ucSSID[..n]).into_owned()
}
fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len() * 6);
    for c in v.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}
/// Name of a way to sign in, as profiles spell it, and its cipher.
fn method(auth: i32) -> Option<(&'static str, &'static str)> {
    Some(match auth {
        1 => ("open", "none"),
        4 => ("WPAPSK", "TKIP"),
        7 => ("WPA2PSK", "AES"),
        9 => ("WPA3SAE", "AES"),
        10 => ("OWE", "AES"),
        _ => return None,
    })
}
fn profile(net: &Net, secret: Option<&Secret>) -> Option<Secret> {
    let (auth, cipher) = method(net.auth)?;
    let name = escape(&net.name);
    let hex: String = net.name.bytes().map(|b| format!("{b:02X}")).collect();
    // All of it is built in one piece of memory that is wiped afterwards.
    let mut xml = Secret(String::with_capacity(4096));
    xml.0 += "<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>";
    xml.0 += &name;
    xml.0 += "</name><SSIDConfig><SSID><hex>";
    xml.0 += &hex;
    xml.0 += "</hex><name>";
    xml.0 += &name;
    xml.0 += "</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>";
    xml.0 += auth;
    xml.0 += "</authentication><encryption>";
    xml.0 += cipher;
    xml.0 += "</encryption><useOneX>false</useOneX></authEncryption>";
    if net.locked {
        let key = Secret(escape(&secret?.0));
        xml.0 +=
            "<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>";
        xml.0 += &key.0;
        xml.0 += "</keyMaterial></sharedKey>";
    }
    xml.0 += "</security></MSM></WLANProfile>";
    Some(xml)
}
impl Air {
    fn open() -> Option<Self> {
        unsafe {
            let (mut version, mut handle) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut version, &mut handle) != 0 {
                return None;
            }
            let mut this = Self(handle, GUID::zeroed());
            let mut list = std::ptr::null_mut();
            if WlanEnumInterfaces(handle, None, &mut list) != 0 {
                return None;
            }
            let found = (*list).dwNumberOfItems > 0;
            if found {
                this.1 = (*list).InterfaceInfo[0].InterfaceGuid;
            }
            WlanFreeMemory(list.cast());
            found.then_some(this)
        }
    }
    fn scan(&self) {
        unsafe { WlanScan(self.0, &self.1, None, None, None) };
    }
    fn list(&self) -> (Reach, Vec<Net>) {
        let mut raw = std::ptr::null_mut();
        let state = unsafe { WlanGetAvailableNetworkList(self.0, &self.1, 0, None, &mut raw) };
        if state == ERROR_ACCESS_DENIED.0 {
            return (Reach::Denied, vec![]);
        }
        if state != 0 || raw.is_null() {
            return (Reach::Ready, vec![]);
        }
        let mut out: Vec<Net> = vec![];
        unsafe {
            let n = (*raw).dwNumberOfItems as usize;
            for v in std::slice::from_raw_parts((*raw).Network.as_ptr(), n) {
                let name = ssid(&v.dot11Ssid);
                if name.trim().is_empty() {
                    continue;
                }
                let auth = v.dot11DefaultAuthAlgorithm.0;
                let known = v.dwFlags & 2 != 0;
                let net = Net {
                    profile: narrow(&v.strProfileName),
                    bars: (v.wlanSignalQuality.min(100) as u8).div_ceil(25),
                    locked: v.bSecurityEnabled.as_bool() && !matches!(auth, 1 | 10),
                    known,
                    on: v.dwFlags & 1 != 0,
                    office: !known && method(auth).is_none(),
                    auth,
                    name,
                };
                // One name may come twice, with and without a profile.
                match out.iter_mut().find(|o| o.name == net.name) {
                    Some(old) if (net.on, net.known) > (old.on, old.known) => *old = net,
                    Some(_) => {}
                    None => out.push(net),
                }
            }
            WlanFreeMemory(raw.cast());
        }
        out.sort_by(|a, b| {
            let key = |n: &Net| (n.on, n.known, n.bars);
            key(b).cmp(&key(a)).then(a.name.cmp(&b.name))
        });
        (Reach::Ready, out)
    }
    /// The network this machine is on.
    fn current(&self) -> Option<String> {
        unsafe {
            let (mut size, mut raw) = (0, std::ptr::null_mut());
            let what = wlan_intf_opcode_current_connection;
            if WlanQueryInterface(self.0, &self.1, what, None, &mut size, &mut raw, None) != 0 {
                return None;
            }
            let at = &*raw.cast::<WLAN_CONNECTION_ATTRIBUTES>();
            let name = (at.isState == wlan_interface_state_connected)
                .then(|| ssid(&at.wlanAssociationAttributes.dot11Ssid));
            WlanFreeMemory(raw);
            name
        }
    }
    fn learn(&self, net: &Net, secret: Option<&Secret>) -> bool {
        let Some(xml) = profile(net, secret) else {
            return false;
        };
        let mut raw = wide(&xml.0);
        drop(xml);
        let mut why = 0;
        // For this user alone, as nobody else has asked for it.
        const USER: u32 = 2;
        let at = PCWSTR(raw.as_ptr());
        let state =
            unsafe { WlanSetProfile(self.0, &self.1, USER, at, None, TRUE, None, &mut why) };
        raw.fill(0);
        std::hint::black_box(&raw);
        state == 0
    }
    fn join(&self, profile: &str) -> bool {
        let name = wide(profile);
        let want = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(name.as_ptr()),
            dot11BssType: dot11_BSS_type_any,
            ..Default::default()
        };
        unsafe { WlanConnect(self.0, &self.1, &want, None) == 0 }
    }
    fn leave(&self) {
        unsafe { WlanDisconnect(self.0, &self.1, None) };
    }
    fn forget(&self, profile: &str) {
        let name = wide(profile);
        unsafe { WlanDeleteProfile(self.0, &self.1, PCWSTR(name.as_ptr()), None) };
    }
}
impl Drop for Air {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

// ------------------------------------------------------------- bluetooth --
const LINKED: &str = "System.Devices.Aep.IsConnected";
const GROUP: &str = "System.Devices.Aep.ContainerId";
fn wanted() -> windows::core::Result<windows::Foundation::Collections::IIterable<HSTRING>> {
    [LINKED, GROUP].map(HSTRING::from).to_vec().try_into()
}
const CLASSIC: &str = "e0cbf06c-cd8b-4647-bb8a-263b43f0f974";
const FRUGAL: &str = "bb7bb05e-5972-42b5-94fc-76eaa7084d49";
/// Devices of one kind. Only the ones that are not paired have to be searched
/// for in the air, and Windows is told so.
fn selector(kind: &str, paired: bool) -> String {
    let word = |v| if v { "True" } else { "False" };
    let is = "System.StructuredQueryType.Boolean#";
    format!(
        "System.Devices.DevObjectType:=5 AND System.Devices.Aep.ProtocolId:=\"{{{kind}}}\" AND \
         (System.Devices.Aep.IsPaired:={is}{} OR \
         System.Devices.Aep.Bluetooth.IssueInquiry:={is}{})",
        word(paired),
        word(!paired)
    )
}
/// Devices as they are found, and an empty message when all are there.
type Found = Receiver<Option<DeviceInformation>>;
struct Search {
    watchers: Vec<DeviceWatcher>,
    found: Found,
}
impl Search {
    fn start(paired: bool) -> Self {
        let (send, found) = mpsc::channel();
        let watch = |kind| -> windows::core::Result<DeviceWatcher> {
            let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
                &HSTRING::from(selector(kind, paired)),
                &wanted()?,
                DeviceInformationKind::AssociationEndpoint,
            )?;
            let one = send.clone();
            watcher.Added(&TypedEventHandler::new(
                move |_, d: &Option<DeviceInformation>| {
                    if d.is_some() {
                        let _ = one.send(d.clone());
                    }
                    Ok(())
                },
            ))?;
            // Without somebody who listens to updates, additions stop as well.
            watcher.Updated(&TypedEventHandler::new(
                |_, _: &Option<DeviceInformationUpdate>| Ok(()),
            ))?;
            let all = send.clone();
            watcher.EnumerationCompleted(&TypedEventHandler::new(
                move |_, _: &Option<IInspectable>| {
                    let _ = all.send(None);
                    Ok(())
                },
            ))?;
            watcher.Start()?;
            Ok(watcher)
        };
        let watchers = [CLASSIC, FRUGAL].into_iter();
        Self {
            watchers: watchers.filter_map(|k| watch(k).ok()).collect(),
            found,
        }
    }
}
impl Drop for Search {
    fn drop(&mut self) {
        for w in &self.watchers {
            let _ = w.Stop();
        }
    }
}
fn gadget(d: &DeviceInformation, paired: bool) -> Option<Gadget> {
    let value = |key: &str| {
        let v = d.Properties().ok()?.Lookup(&HSTRING::from(key)).ok()?;
        v.cast::<IPropertyValue>().ok()
    };
    Some(Gadget {
        id: d.Id().ok()?.to_string(),
        name: d.Name().ok()?.to_string(),
        on: value(LINKED).is_some_and(|v| v.GetBoolean() == Ok(true)),
        group: value(GROUP)
            .and_then(|v| v.GetGuid().ok())
            .map_or(String::new(), |g| format!("{g:?}")),
        paired,
        ..Default::default()
    })
}
fn gadgets() -> Vec<Gadget> {
    let search = Search::start(true);
    let mut found = vec![];
    let mut open = search.watchers.len();
    // A question to a radio that is busy may never be answered.
    let end = Instant::now() + Duration::from_millis(1500);
    while open > 0
        && let Ok(d) = search
            .found
            .recv_timeout(end.saturating_duration_since(Instant::now()))
    {
        match d {
            Some(d) => found.push(d),
            None => open -= 1,
        }
    }
    drop(search);
    let speakers: Vec<_> = endpoints(DEVICE_STATE(
        DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0,
    ))
    .into_iter()
    .filter_map(|d| container(&d))
    .collect();
    let mut out: Vec<Gadget> = vec![];
    for d in found {
        let Some(mut g) = gadget(&d, true).filter(|g| !g.name.is_empty()) else {
            continue;
        };
        g.sound = speakers.contains(&g.group);
        // A headset may be both classic and of low energy.
        match out
            .iter_mut()
            .find(|o| o.group == g.group && !g.group.is_empty())
        {
            Some(old) => {
                old.on |= g.on;
                old.sound |= g.sound;
            }
            None => out.push(g),
        }
    }
    out.sort_by(|a, b| {
        (b.on, b.sound)
            .cmp(&(a.on, a.sound))
            .then(a.name.cmp(&b.name))
    });
    out
}

// ----------------------------------------------------------------- sound --
const CONTAINER: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c),
    pid: 2,
};
const NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 2,
};
const FORM: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
    pid: 0,
};
fn devices() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn endpoints(state: DEVICE_STATE) -> Vec<IMMDevice> {
    let list = || unsafe { devices()?.EnumAudioEndpoints(eRender, state) };
    let Ok(list) = list() else { return vec![] };
    let n = unsafe { list.GetCount() }.unwrap_or(0);
    (0..n)
        .filter_map(|i| unsafe { list.Item(i) }.ok())
        .collect()
}
fn property(d: &IMMDevice, key: &PROPERTYKEY) -> Option<windows::core::PROPVARIANT> {
    unsafe { d.OpenPropertyStore(STGM_READ).ok()?.GetValue(key).ok() }
}
fn container(d: &IMMDevice) -> Option<String> {
    let v = property(d, &CONTAINER)?;
    let raw = v.as_raw();
    // VT_CLSID holds a pointer to the number.
    unsafe {
        let v = &raw.Anonymous.Anonymous;
        let at = v.Anonymous.puuid.cast::<GUID>();
        (v.vt == 72 && !at.is_null()).then(|| format!("{:?}", *at))
    }
}
fn take(v: PWSTR) -> Option<String> {
    unsafe {
        let out = v.to_string().ok();
        CoTaskMemFree(Some(v.0.cast()));
        out
    }
}
fn outputs() -> Vec<Output> {
    let now = devices()
        .and_then(|e| unsafe { e.GetDefaultAudioEndpoint(eRender, eMultimedia) })
        .and_then(|d| unsafe { d.GetId() })
        .ok()
        .and_then(take);
    endpoints(DEVICE_STATE_ACTIVE)
        .into_iter()
        .filter_map(|d| {
            let id = unsafe { d.GetId() }.ok().and_then(take)?;
            let form = property(&d, &FORM).and_then(|v| u32::try_from(&v).ok());
            Some(Output {
                on: now.as_ref() == Some(&id),
                name: property(&d, &NAME)?.to_string(),
                head: matches!(form, Some(3 | 5)),
                id,
            })
        })
        .collect()
}
/// Windows has no public way to choose the output. Its own panel uses this
/// one, and has since Windows 7.
fn send_sound_to(id: &str) -> bool {
    const CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bcc);
    const POLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    type Set = unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT;
    let name = wide(id);
    unsafe {
        let Ok(client) = CoCreateInstance::<_, IUnknown>(&CLIENT, None, CLSCTX_ALL) else {
            return false;
        };
        let mut raw = std::ptr::null_mut();
        if client.query(&POLICY, &mut raw).is_err() || raw.is_null() {
            return false;
        }
        // Owned from here on, so that it is released.
        let policy = IUnknown::from_raw(raw);
        // SetDefaultEndpoint is the eleventh method after the three of IUnknown.
        let table = *raw.cast::<*const *const std::ffi::c_void>();
        let set: Set = std::mem::transmute(*table.add(13));
        let good = [eConsole, eMultimedia, eCommunications]
            .into_iter()
            .all(|role| set(raw, PCWSTR(name.as_ptr()), role).is_ok());
        drop(policy);
        good
    }
}
/// Connects or disconnects the sound of a paired device.
fn talk(group: &str, on: bool) -> bool {
    const AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
    let ask = |d: &IMMDevice| -> windows::core::Result<()> {
        unsafe {
            let shape: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?;
            let far = shape.GetConnector(0)?.GetDeviceIdConnectedTo()?;
            let far = take(far).unwrap_or_default();
            let far = devices()?.GetDevice(&HSTRING::from(far))?;
            let control: IKsControl = far.Activate(CLSCTX_ALL, None)?;
            // KSPROPERTY_ONESHOT_RECONNECT and _DISCONNECT, both "get".
            let what = KSIDENTIFIER {
                Anonymous: KSIDENTIFIER_0 {
                    Anonymous: KSIDENTIFIER_0_0 {
                        Set: AUDIO,
                        Id: u32::from(!on),
                        Flags: 1,
                    },
                },
            };
            let mut n = 0;
            let size = size_of::<KSIDENTIFIER>() as u32;
            control.KsProperty(&what, size, std::ptr::null_mut(), 0, &mut n)
        }
    };
    let state = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0);
    let own = endpoints(state)
        .into_iter()
        .filter(|d| container(d).as_deref() == Some(group));
    own.map(|d| ask(&d).is_ok()).fold(false, |a, b| a | b)
}

// ------------------------------------------------------ screen and power --
#[repr(C)]
#[derive(Default)]
struct Brightness {
    /// 1 on batteries, 2 on mains, 3 for both.
    policy: u8,
    mains: u8,
    cell: u8,
}
fn panel<T>(run: impl FnOnce(HANDLE) -> Option<T>) -> Option<T> {
    unsafe {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let flags = FILE_FLAGS_AND_ATTRIBUTES(0);
        let h = CreateFileW(
            w!(r"\\.\LCD"),
            0x8000_0000,
            share,
            None,
            OPEN_EXISTING,
            flags,
            None,
        );
        let h = h.ok()?;
        let out = run(h);
        let _ = CloseHandle(h);
        out
    }
}
fn near_light() -> Option<u8> {
    panel(|h| unsafe {
        let (mut b, mut n) = (Brightness::default(), 0);
        let at = std::ptr::from_mut(&mut b).cast();
        DeviceIoControl(h, 0x230498, None, 0, Some(at), 3, Some(&mut n), None).ok()?;
        (n == 3).then(|| if b.policy == 1 { b.cell } else { b.mains }.min(100))
    })
}
fn set_near_light(n: u8) -> bool {
    panel(|h| unsafe {
        let b = Brightness {
            policy: 3,
            mains: n,
            cell: n,
        };
        let at = std::ptr::from_ref(&b).cast();
        let mut done = 0;
        DeviceIoControl(h, 0x23049c, Some(at), 3, None, 0, Some(&mut done), None).ok()
    })
    .is_some()
}
/// The screen of the strip, which is the one that is meant here.
#[derive(Clone, Copy)]
struct Stand {
    monitor: isize,
    device: [u16; 32],
    /// Part of a laptop. Others are asked over their cable, which takes a while.
    inside: bool,
    /// What a screen on a cable said last.
    light: Option<u8>,
}
static STAND: Mutex<Stand> = Mutex::new(Stand {
    monitor: 0,
    device: [0; 32],
    inside: true,
    light: None,
});
fn stand() -> Stand {
    *STAND.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn stand_on(monitor: HMONITOR, device: [u16; 32]) {
    let now = Stand {
        monitor: monitor.0,
        device,
        inside: crate::cadence::inside(&device),
        light: None,
    };
    if let Ok(mut s) = STAND.lock()
        && (s.monitor, s.device) != (now.monitor, now.device)
    {
        *s = now;
    }
}
/// Brightness of a screen on a cable, after setting it when there is a wish.
fn far_light(at: Stand, wish: Option<u8>) -> Option<u8> {
    use windows::Win32::Devices::Display::*;
    let mut list = [PHYSICAL_MONITOR::default()];
    unsafe {
        GetPhysicalMonitorsFromHMONITOR(HMONITOR(at.monitor), &mut list).ok()?;
        let h = list[0].hPhysicalMonitor;
        let (mut low, mut now, mut high) = (0, 0, 0);
        let known = GetMonitorBrightness(h, &mut low, &mut now, &mut high) != 0 && high > low;
        let span = high.saturating_sub(low);
        let out = match wish {
            _ if !known => None,
            Some(n) => (SetMonitorBrightness(h, low + span * n as u32 / 100) != 0).then_some(n),
            None => Some((now.saturating_sub(low) * 100).div_ceil(span).min(100) as u8),
        };
        let _ = DestroyPhysicalMonitors(&list);
        out
    }
}
fn light() -> Option<u8> {
    let at = stand();
    if at.inside {
        return near_light();
    }
    let now = far_light(at, None);
    if let Ok(mut s) = STAND.lock()
        && s.monitor == at.monitor
    {
        s.light = now;
    }
    now
}
fn set_light(n: u8) -> bool {
    // Never quite dark, or one could not find the way back.
    let (at, n) = (stand(), n.clamp(3, 100));
    if at.inside {
        set_near_light(n)
    } else {
        far_light(at, Some(n)).is_some()
    }
}
const MODES: [GUID; 3] = [
    GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a),
    GUID::from_u128(0),
    GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238),
];
fn overlay(name: windows::core::PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe { GetProcAddress(LoadLibraryW(w!("powrprof.dll")).ok()?, name) }
}
/// The slider of the settings of Windows. None where there is no such thing.
pub fn mode() -> Option<u8> {
    type Get = unsafe extern "system" fn(*mut GUID) -> u32;
    let get = overlay(s!("PowerGetEffectiveOverlayScheme"))?;
    let mut now = GUID::zeroed();
    unsafe {
        let get: Get = std::mem::transmute(get);
        (get(&mut now) == 0).then_some(())?;
    }
    // Between balanced and best lies one that Windows 11 no longer shows.
    Some(MODES.iter().position(|m| *m == now).unwrap_or(2) as u8)
}
fn set_mode(n: u8) -> bool {
    type Set = unsafe extern "system" fn(GUID) -> u32;
    let Some(set) = overlay(s!("PowerSetActiveOverlayScheme")) else {
        return false;
    };
    unsafe {
        let set: Set = std::mem::transmute(set);
        set(MODES[n.min(2) as usize]) == 0
    }
}
fn screen(i: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    screen_of(&stand().device, i)
}
fn screen_of(at: &[u16; 32], i: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut m = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe { EnumDisplaySettingsW(name(at), i, &mut m) }
        .as_bool()
        .then_some(m)
}
/// The main screen, as long as nobody has said which one is meant.
fn name(device: &[u16; 32]) -> PCWSTR {
    if device[0] == 0 {
        PCWSTR::null()
    } else {
        PCWSTR(device.as_ptr())
    }
}
fn modes() -> impl Iterator<Item = DEVMODEW> {
    (0..).map_while(|i| screen(ENUM_DISPLAY_SETTINGS_MODE(i)))
}
fn put(at: &[u16; 32], m: Option<&DEVMODEW>, how: CDS_TYPE) -> bool {
    let m = m.map(std::ptr::from_ref);
    unsafe { ChangeDisplaySettingsExW(name(at), m, None, how, None) == DISP_CHANGE_SUCCESSFUL }
}
fn rates() -> (Vec<u32>, u32) {
    let Some(now) = screen(ENUM_CURRENT_SETTINGS) else {
        return Default::default();
    };
    let mut out: Vec<u32> = modes()
        .filter(|m| {
            (m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel)
                == (now.dmPelsWidth, now.dmPelsHeight, now.dmBitsPerPel)
        })
        .map(|m| m.dmDisplayFrequency)
        .collect();
    out.sort_unstable();
    out.dedup();
    // 59 and 60 are the same to everybody but a television.
    let all = out.clone();
    out.retain(|n| !all.contains(&(n + 1)));
    if out.len() > 4 {
        out.drain(..out.len() - 4);
    }
    (out, now.dmDisplayFrequency)
}
fn set_rate(n: u32) {
    if let Some(mut m) = screen(ENUM_CURRENT_SETTINGS)
        && rates().0.contains(&n)
    {
        m.dmDisplayFrequency = n;
        m.dmFields = DM_DISPLAYFREQUENCY;
        put(&stand().device, Some(&m), CDS_UPDATEREGISTRY);
    }
}
/// The three sizes worth a choice, with the largest one first: they have its
/// shape, and there is room for the shell on them.
fn worthy(mut all: Vec<[u32; 2]>, now: [u32; 2]) -> Vec<[u32; 2]> {
    all.sort_unstable_by_key(|[w, h]| std::cmp::Reverse(w * h));
    all.dedup();
    let Some(&[w, h]) = all.first() else {
        return vec![];
    };
    let shape = |s: &[u32; 2]| (s[0] * h).abs_diff(s[1] * w) * 50 < w * h;
    all.retain(|s| *s == now || shape(s) && s[0] >= 1200 && s[1] >= 700);
    if let Some(i) = all.iter().position(|s| *s == now).filter(|i| *i > 2) {
        all.swap(2, i);
    }
    all.truncate(3);
    all
}
fn sizes() -> (Vec<[u32; 2]>, [u32; 2]) {
    let Some(now) = screen(ENUM_CURRENT_SETTINGS) else {
        return Default::default();
    };
    let size = |m: &DEVMODEW| [m.dmPelsWidth, m.dmPelsHeight];
    let deep = |m: &DEVMODEW| m.dmBitsPerPel == now.dmBitsPerPel;
    // A screen that stands on its side says so in the size that is in use only.
    let all = modes().filter(deep).map(|m| size(&m)).collect();
    (worthy(all, size(&now)), size(&now))
}
/// How long a new size is on trial.
const TRIAL: Duration = Duration::from_secs(15);
/// Since when, and which screen.
static TRYING: Mutex<Option<(Instant, [u16; 32])>> = Mutex::new(None);
fn trying() -> std::sync::MutexGuard<'static, Option<(Instant, [u16; 32])>> {
    TRYING.lock().unwrap_or_else(|e| e.into_inner())
}
/// Seconds that are left to say that the new size is a good one.
pub fn trial() -> Option<u8> {
    let left = TRIAL.saturating_sub(trying().as_ref()?.0.elapsed());
    Some(left.as_secs_f32().ceil() as u8)
}
/// Puts another size on the screen. Windows does not write it down, so that a
/// screen that stays dark has its old size back when nobody answers.
fn try_size([w, h]: [u32; 2]) {
    let at = stand().device;
    let Some(now) = screen(ENUM_CURRENT_SETTINGS) else {
        return;
    };
    let fits =
        |m: &DEVMODEW| (m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel) == (w, h, now.dmBitsPerPel);
    // The same rate where the size has it, or the fastest one.
    let best = modes().filter(fits).max_by_key(|m| {
        let same = m.dmDisplayFrequency == now.dmDisplayFrequency;
        (same, m.dmDisplayFrequency)
    });
    let Some(mut m) = best else { return };
    m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
    // The panel is built again while the screen changes, and has to know why.
    *trying() = Some((Instant::now(), at));
    let done = put(&at, Some(&m), CDS_TYPE(0));
    let since = Instant::now();
    *trying() = done.then_some((since, at));
    let watch = move || {
        std::thread::sleep(TRIAL);
        if trying().is_some_and(|t| t.0 == since) {
            end_trial(false);
        }
    };
    if done && std::thread::Builder::new().spawn(watch).is_err() {
        end_trial(false);
    }
}
/// The size stays, or the one that is written down comes back. Does nothing when
/// none is on trial.
pub fn end_trial(keep: bool) {
    let Some((_, at)) = trying().take() else {
        return;
    };
    match screen_of(&at, ENUM_CURRENT_SETTINGS).filter(|_| keep) {
        Some(mut m) => {
            m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
            put(&at, Some(&m), CDS_UPDATEREGISTRY);
        }
        None => {
            put(&at, None, CDS_TYPE(0));
        }
    }
}

/// Locks, sends to sleep, signs out, starts again or turns off, by number.
/// Programs may still object: nothing that is not saved is thrown away.
pub fn session(n: u8) -> bool {
    use windows::Win32::{
        Security::*,
        System::{Power::SetSuspendState, Shutdown::*, Threading::*},
    };
    let flags = match n {
        0 => return unsafe { LockWorkStation() }.is_ok(),
        1 => {
            // Returns when the machine is awake again.
            let sleep = || unsafe { SetSuspendState(BOOLEAN(0), BOOLEAN(0), BOOLEAN(0)) };
            return std::thread::Builder::new().spawn(sleep).is_ok();
        }
        2 => EWX_LOGOFF,
        3 => EWX_REBOOT,
        _ => EWX_POWEROFF | EWX_HYBRID_SHUTDOWN,
    };
    unsafe {
        let mut token = HANDLE::default();
        let want = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
        if n > 2 && OpenProcessToken(GetCurrentProcess(), want, &mut token).is_ok() {
            let mut right = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                ..Default::default()
            };
            right.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let name = SE_SHUTDOWN_NAME;
            let _ = LookupPrivilegeValueW(None, name, &mut right.Privileges[0].Luid);
            let _ = AdjustTokenPrivileges(token, FALSE, Some(&right), 0, None, None);
            let _ = CloseHandle(token);
        }
        ExitWindowsEx(flags, SHTDN_REASON_FLAG_PLANNED).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_sizes_of_the_same_shape_are_a_choice() {
        let all = vec![
            [800, 600],
            [1280, 720],
            [1920, 1080],
            [1920, 1080],
            [1600, 900],
            [1280, 1024],
            [1366, 768],
            [1680, 1050],
        ];
        let three = [[1920, 1080], [1600, 900], [1366, 768]];
        assert_eq!(worthy(all.clone(), [1920, 1080]), three);
        // The one in use is always there, whatever its shape.
        assert_eq!(worthy(all.clone(), [800, 600])[2], [800, 600]);
        assert_eq!(worthy(all, [1280, 1024]).len(), 3);
        assert!(worthy(vec![], [0, 0]).is_empty());
        // Nothing is on trial, so nothing happens to the screen.
        end_trial(true);
        end_trial(false);
    }
    #[test]
    fn a_profile_carries_any_name_and_password() {
        let net = Net {
            name: "Quán <A> & \"B\"".into(),
            locked: true,
            auth: 7,
            ..Default::default()
        };
        let mut key = Secret::default();
        for c in "a<b&'c".chars() {
            key.push(c);
        }
        assert_eq!(key.len(), 6);
        let xml = profile(&net, Some(&key)).unwrap();
        assert!(
            xml.0
                .contains("<keyMaterial>a&lt;b&amp;&apos;c</keyMaterial>")
        );
        assert!(
            xml.0
                .contains("<name>Quán &lt;A&gt; &amp; &quot;B&quot;</name>")
        );
        assert!(xml.0.contains("<authentication>WPA2PSK</authentication>"));
        // Without the password there is no profile, nor for an office network.
        assert!(profile(&net, None).is_none());
        assert!(profile(&Net { auth: 6, ..net }, Some(&key)).is_none());
    }
    /// Only reads. Nothing on this machine is changed by a test.
    #[test]
    fn what_is_there_can_be_read() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        eprintln!("sound");
        let list = outputs();
        assert!(list.iter().filter(|o| o.on).count() <= 1);
        assert!(list.iter().all(|o| !o.name.is_empty()));
        assert!(light().is_none_or(|n| n <= 100));
        assert!(mode().is_none_or(|n| n < 3));
        eprintln!("screen");
        let (rates, now) = rates();
        eprintln!("air");
        assert!(rates.is_empty() || now > 0);
        if let Some(air) = Air::open() {
            let (reach, nets) = air.list();
            assert!(reach == Reach::Ready || nets.is_empty());
            assert!(nets.iter().filter(|n| n.on).count() <= 1);
            eprintln!("{reach:?}, {} networks", nets.len());
        }
        eprintln!("radios");
        eprintln!(
            "{} outputs, light {:?}, mode {:?}, {rates:?} at {now}, {} gadgets, radios {:?}",
            list.len(),
            light(),
            mode(),
            gadgets().len(),
            [RadioKind::WiFi, RadioKind::Bluetooth].map(state)
        );
    }
}
