//! What passes through the network and the disks. It is asked where Windows counts it:
//! the card itself, the drive itself, and the process itself. The counters that Windows
//! keeps for its own monitor give the same numbers, and take many times as long.
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        NetworkManagement::IpHelper::{MIB_IF_ROW2, MIB_IF_TABLE2},
        Storage::FileSystem::*,
        System::{IO::DeviceIoControl, LibraryLoader::*, Threading::*},
    },
    core::{HSTRING, PCSTR, PCWSTR, s, w},
};

type Any = unsafe extern "system" fn() -> isize;
/// A door of Windows that is only opened when somebody asks for it, so that programs
/// which never do stay as light as they were.
pub fn door(library: PCWSTR, name: PCSTR) -> Option<Any> {
    unsafe {
        let m = LoadLibraryExW(library, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(m, name)
    }
}
/// The numbers that drives may have.
const DRIVES: std::ops::Range<u32> = 0..16;
/// After this many readings one looks whether other cards and drives are there by now.
const AGAIN: u32 = 12;

type OneCard = unsafe extern "system" fn(*mut MIB_IF_ROW2) -> u32;
type AllCards = unsafe extern "system" fn(*mut *mut MIB_IF_TABLE2) -> u32;
type Free = unsafe extern "system" fn(*const core::ffi::c_void);

/// Bytes received, sent, and read or written on the drives, in a second.
pub struct Flow {
    doors: Option<(OneCard, AllCards, Free)>,
    cards: Vec<MIB_IF_ROW2>,
    drives: Vec<u32>,
    round: u32,
    old: HashMap<u64, u64>,
    when: Instant,
}
impl Default for Flow {
    fn default() -> Self {
        let find = |name| door(w!("iphlpapi.dll"), name);
        let doors = (|| unsafe {
            Some((
                std::mem::transmute::<Any, OneCard>(find(s!("GetIfEntry2"))?),
                std::mem::transmute::<Any, AllCards>(find(s!("GetIfTable2"))?),
                std::mem::transmute::<Any, Free>(find(s!("FreeMibTable"))?),
            ))
        })();
        Self {
            doors,
            cards: vec![],
            drives: vec![],
            round: 0,
            old: HashMap::new(),
            when: Instant::now(),
        }
    }
}
fn luid(r: &MIB_IF_ROW2) -> u64 {
    unsafe { r.InterfaceLuid.Value }
}
/// Every card stands in the table many times, once for each filter that lies on it, and
/// what a tunnel carries passes a real card as well. So the real ones are counted, and
/// only where there is none, what is neither a filter nor the way back into the machine.
fn real(all: &[MIB_IF_ROW2]) -> Vec<MIB_IF_ROW2> {
    let up = |r: &&MIB_IF_ROW2| r.OperStatus.0 == 1;
    let marks = |r: &MIB_IF_ROW2| r.InterfaceAndOperStatusFlags._bitfield;
    let hard: Vec<_> = all
        .iter()
        .filter(up)
        .filter(|r| marks(r) & 3 == 1)
        .copied()
        .collect();
    if !hard.is_empty() {
        return hard;
    }
    let other = |r: &&MIB_IF_ROW2| marks(r) & 2 == 0 && r.Type != 24;
    all.iter().filter(up).filter(other).copied().collect()
}
impl Flow {
    fn cards(&mut self) {
        let Some((one, table, free)) = self.doors else {
            return;
        };
        let mut good = !self.cards.is_empty() && !self.round.is_multiple_of(AGAIN);
        for card in &mut self.cards {
            good = good && unsafe { one(card) } == 0 && card.OperStatus.0 == 1;
        }
        if good {
            return;
        }
        let mut all = std::ptr::null_mut();
        unsafe {
            if table(&mut all) != 0 || all.is_null() {
                return self.cards.clear();
            }
            let first = (&raw const (*all).Table).cast::<MIB_IF_ROW2>();
            let rows = std::slice::from_raw_parts(first, (*all).NumEntries as usize);
            self.cards = real(rows);
            free(all.cast());
        }
    }
    /// Bytes since the last time by what counts them. One that is new has no last time.
    fn since(&mut self, key: u64, now: u64) -> u64 {
        let old = self.old.insert(key, now).unwrap_or(now);
        now.saturating_sub(old)
    }
    pub fn read(&mut self) -> [u64; 3] {
        let gone = std::mem::replace(&mut self.when, Instant::now()).elapsed();
        let gone = gone.as_secs_f64().max(0.02);
        if self.round.is_multiple_of(AGAIN) {
            self.drives = DRIVES.filter(|i| drive(*i).is_some()).collect();
        }
        self.cards();
        self.round += 1;
        let cards: Vec<_> = self
            .cards
            .iter()
            .map(|c| (luid(c), c.InOctets, c.OutOctets))
            .collect();
        let mut sum = [0; 3];
        for (id, down, up) in cards {
            // The lowest bits of such a number are free: they are its reserved part.
            sum[0] += self.since(id << 2, down);
            sum[1] += self.since(id << 2 | 1, up);
        }
        for i in std::mem::take(&mut self.drives) {
            if let Some(n) = drive(i) {
                sum[2] += self.since((i as u64) << 2 | 2, n);
                self.drives.push(i);
            }
        }
        sum.map(|n| (n as f64 / gone) as u64)
    }
}
/// Bytes that a drive has read and written. No right is asked for, so that everybody may,
/// and nothing is kept open, so that it can be pulled out at any time.
fn drive(i: u32) -> Option<u64> {
    const PERFORMANCE: u32 = 0x70020;
    let mut out = [0u64; 11];
    unsafe {
        let h = CreateFileW(
            &HSTRING::from(format!(r"\\.\PhysicalDrive{i}")),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .ok()?;
        let size = std::mem::size_of_val(&out) as u32;
        let to = Some(out.as_mut_ptr().cast());
        let done = DeviceIoControl(h, PERFORMANCE, None, 0, to, size, None, None);
        let _ = CloseHandle(h);
        done.ok()?;
    }
    Some(out[0].wrapping_add(out[1]))
}
/// How much each program has sent and received. Windows says so to everybody about the
/// programs of the same person. Those of the machine keep it to themselves.
#[allow(dead_code)]
pub struct Wire {
    ask: Option<Ask>,
    /// Who did not want to be asked. They will not want to later either.
    shut: HashSet<(u32, u64)>,
}
type Ask = unsafe extern "system" fn(HANDLE, i32, *mut u64, u32, *mut u32) -> i32;
#[allow(dead_code)]
impl Wire {
    pub fn new() -> Self {
        let ask = door(w!("ntdll.dll"), s!("NtQueryInformationProcess"));
        Self {
            ask: ask.map(|f| unsafe { std::mem::transmute::<Any, Ask>(f) }),
            shut: HashSet::new(),
        }
    }
    pub fn of(&mut self, id: u32, born: u64) -> Option<u64> {
        const NETWORK: i32 = 114;
        let ask = self.ask?;
        if self.shut.contains(&(id, born)) {
            return None;
        }
        let mut both = [0u64; 2];
        let done = unsafe {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id)
                .ok()
                .is_some_and(|h| {
                    let done = ask(h, NETWORK, both.as_mut_ptr(), 16, std::ptr::null_mut());
                    let _ = CloseHandle(h);
                    done == 0
                })
        };
        if !done {
            self.shut.insert((id, born));
            return None;
        }
        Some(both[0].wrapping_add(both[1]))
    }
    /// Whoever is gone need not be remembered.
    pub fn keep(&mut self, there: impl Fn(&(u32, u64)) -> bool) {
        self.shut.retain(|k| there(k));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    /// Only times come out of this.
    #[test]
    #[ignore = "a measurement"]
    fn how_quick_it_is() {
        use crate::vitals::{Census, Counters};
        let mut table = vec![];
        let mut time = |name: &'static str, f: &mut dyn FnMut()| {
            let mut all: Vec<_> = (0..40)
                .map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(12));
                    let t = Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1000.
                })
                .collect();
            all.sort_by(f64::total_cmp);
            table.push(format!("{name}: {:.3} ms, most {:.3}", all[20], all[39]));
        };
        let (mut flow, mut wire, mut census) = (Flow::default(), Wire::new(), Census::new());
        time("network and drives", &mut || _ = flow.read());
        time("every process", &mut || drop(census.each()));
        let all = census.each();
        let asked = |w: &mut Wire| {
            let one = |p: &(crate::vitals::Proc, String, bool)| w.of(p.0.id, p.0.born);
            all.iter().filter_map(one).count()
        };
        let mut n = 0;
        time("network of each process", &mut || n = asked(&mut wire));
        let t = Instant::now();
        let counters = Counters::new().unwrap();
        let open = t.elapsed();
        time("graphics of each process", &mut || drop(counters.read()));
        println!("{}", table.join("\n"));
        println!(
            "{n} of {} say what they send, graphics open in {open:?}",
            all.len()
        );
    }
    #[test]
    fn what_i_write_passes_a_drive() {
        let mut f = Flow::default();
        f.read();
        let path = std::env::temp_dir().join(format!("aether-flow-{}", std::process::id()));
        let mut file = std::fs::File::create(&path).unwrap();
        // Nothing that a drive could make smaller.
        let mut n = 1u64;
        let data: Vec<u8> = std::iter::repeat_with(|| {
            n = n
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (n >> 56) as u8
        })
        .take(8 << 20)
        .collect();
        file.write_all(&data).unwrap();
        file.sync_all().unwrap();
        let gone = f.when.elapsed().as_secs_f64().max(0.02);
        let disk = f.read()[2] as f64 * gone;
        drop(file);
        std::fs::remove_file(path).unwrap();
        assert!(disk > 7e6, "{disk}");
    }
    #[test]
    fn what_i_send_is_counted_as_mine() {
        let me = std::process::id();
        let mut wire = Wire::new();
        let before = wire.of(me, 1).expect("one may ask about oneself");
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut a = std::net::TcpStream::connect(door.local_addr().unwrap()).unwrap();
        let mut b = door.accept().unwrap().0;
        let send = std::thread::spawn(move || a.write_all(&vec![7; 1 << 20]).unwrap());
        let mut all = vec![];
        b.read_to_end(&mut all).ok();
        send.join().unwrap();
        assert!(all.len() == 1 << 20 && wire.of(me, 1).unwrap() - before >= 2 << 20);
        // The heart of Windows does not answer, and is asked once.
        assert!(wire.of(4, 2).is_none() && wire.shut.contains(&(4, 2)));
        wire.keep(|k| k.0 != 4);
        assert!(wire.shut.is_empty());
    }
}
