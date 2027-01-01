//! Network and Bluetooth, for display only. Windows may take its time to
//! answer, so the question is asked on a thread of its own.
use std::time::{Duration, Instant};
use windows::{
    Devices::Radios::{Radio, RadioKind, RadioState},
    Networking::Connectivity::NetworkInformation,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Links {
    /// Name of the connection that leads to the internet.
    pub net: Option<String>,
    /// Signal of a wireless connection, 0 to 4 bars. A cable has none.
    pub bars: Option<u8>,
    /// None on a machine without a Bluetooth radio.
    pub bluetooth: Option<bool>,
}
impl Links {
    pub fn glyph(&self) -> &'static str {
        match (&self.net, self.bars) {
            (None, _) => "\u{f384}",
            (_, None) => "\u{e839}",
            (_, Some(0 | 1)) => "\u{e872}",
            (_, Some(2)) => "\u{e873}",
            (_, Some(3)) => "\u{e874}",
            _ => "\u{e701}",
        }
    }
}
fn probe() -> Links {
    let mut out = Links::default();
    if let Ok(p) = NetworkInformation::GetInternetConnectionProfile() {
        out.net = p.ProfileName().ok().map(|n| n.to_string());
        if p.IsWlanConnectionProfile().unwrap_or(false) {
            let bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4);
            out.bars = Some(bars.min(4));
        }
    }
    if let Ok(list) = Radio::GetRadiosAsync().and_then(|w| w.get()) {
        out.bluetooth = list
            .into_iter()
            .find(|r| r.Kind() == Ok(RadioKind::Bluetooth))
            .map(|r| r.State() == Ok(RadioState::On));
    }
    out
}
#[derive(Default)]
pub struct Reader {
    pub now: Links,
    work: Option<std::thread::JoinHandle<Links>>,
    due: Option<Instant>,
}
impl Reader {
    /// Somebody may be switching these things right now.
    pub fn hurry(&mut self, now: Instant) {
        let soon = now + Duration::from_secs(2);
        self.due = self.due.map(|t| t.min(soon));
    }
    /// True when something has changed since the last call.
    pub fn poll(&mut self, now: Instant) -> bool {
        if self.work.as_ref().is_some_and(|w| w.is_finished()) {
            let fresh = self.work.take().unwrap().join().unwrap_or_default();
            let changed = fresh != self.now;
            self.now = fresh;
            return changed;
        }
        if self.work.is_none() && self.due.is_none_or(|t| now >= t) {
            self.due = Some(now + Duration::from_secs(12));
            self.work = std::thread::Builder::new()
                .name("Links".into())
                .spawn(probe)
                .ok();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_state_has_a_glyph_of_its_own() {
        let mut l = Links::default();
        assert_eq!(l.glyph(), "\u{f384}");
        l.net = Some("Cable".into());
        assert_eq!(l.glyph(), "\u{e839}");
        let bars: Vec<_> = (1..=4)
            .map(|n| {
                l.bars = Some(n);
                l.glyph()
            })
            .collect();
        assert!(bars.windows(2).all(|w| w[0] != w[1]));
    }
}
