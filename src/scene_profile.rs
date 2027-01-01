//! Per-user desktop preferences. No commands or file paths are accepted.
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Profile {
    pub preset: u8,
    pub motion: u8,
    pub widgets: bool,
    pub magnify: bool,
    pub compact: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dock_only: bool,
    pub dock_style: u8,
    /// 0 hardly moves the smoke, 1 is a breeze, 2 is strong.
    #[serde(skip_serializing_if = "usual")]
    pub wind: u8,
    /// The time at the top edge while windows cover the desktop.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub clock: bool,
    /// The smoke goes on to the other screens.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub rooms: bool,
    /// The key of Windows opens the Start of the shell.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub key: bool,
    /// Programs that nobody sees make room for the others.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub yields: bool,
    /// The screen with the strip, by a number made from its name. 0 is the main one.
    #[serde(skip_serializing_if = "none")]
    pub home: u32,
    /// How far the light of each scene was carried, in ten-thousandths of the screen.
    #[serde(skip_serializing_if = "untouched")]
    pub light: [[i16; 2]; 5],
}
fn untouched(light: &[[i16; 2]; 5]) -> bool {
    *light == [[0; 2]; 5]
}
fn none(home: &u32) -> bool {
    *home == 0
}
fn usual(wind: &u8) -> bool {
    *wind == 1
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            preset: 0,
            motion: 1,
            widgets: true,
            magnify: true,
            compact: false,
            dock_only: false,
            dock_style: 0,
            wind: 1,
            clock: true,
            rooms: true,
            key: true,
            yields: false,
            home: 0,
            light: Default::default(),
        }
    }
}
impl Profile {
    pub fn select(&mut self, preset: u8) {
        self.preset = preset.min(4);
        self.compact = self.preset == 1;
        self.magnify = self.preset != 1;
    }
    pub fn spots(&self) -> [[f32; 2]; 5] {
        self.light.map(|p| p.map(|v| v as f32 * 1e-4))
    }
    /// True when that is something new.
    pub fn put(&mut self, spots: [[f32; 2]; 5]) -> bool {
        let old = self.light;
        self.light = spots.map(|p| p.map(|v| (v * 1e4).round() as i16));
        self.light != old
    }
    fn path() -> std::io::Result<PathBuf> {
        let root = std::env::var_os("LOCALAPPDATA").ok_or(std::io::ErrorKind::NotFound)?;
        Ok(PathBuf::from(root).join("AetherSmoke/desktop-v1.json"))
    }
    /// True once for every user, and never for somebody who had a desktop before.
    pub fn first() -> bool {
        let Ok(desk) = Self::path() else {
            return false;
        };
        let mark = desk.with_file_name("hello-v1");
        if desk.exists() || mark.exists() {
            return false;
        }
        let _ = fs::create_dir_all(desk.parent().unwrap());
        // If this cannot be kept it would come back every time.
        fs::File::create_new(mark).is_ok()
    }
    pub fn read() -> Self {
        let value = Self::path()
            .ok()
            .and_then(|p| {
                if fs::metadata(&p).ok()?.len() > 4096 {
                    return None;
                }
                serde_json::from_slice::<Self>(&fs::read(p).ok()?).ok()
            })
            .filter(|v| v.preset < 5 && v.motion < 3 && v.dock_style < 3 && v.wind < 3);
        value.unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        use std::io::Write;
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec(&self)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_desktops_stay_visible_and_minimal_mode_survives_profile_changes() {
        let mut p: Profile = serde_json::from_str(
            r#"{"preset":0,"motion":2,"widgets":true,"magnify":true,"compact":false}"#,
        )
        .unwrap();
        assert!(!p.dock_only);
        assert_eq!(p.dock_style, 0);
        assert_eq!(p.wind, 1);
        assert!(!serde_json::to_string(&p).unwrap().contains("dock_only"));
        assert!(!serde_json::to_string(&p).unwrap().contains("wind"));
        assert!(p.rooms && p.key && p.home == 0);
        assert!(!serde_json::to_string(&p).unwrap().contains("home"));
        assert!(!serde_json::to_string(&p).unwrap().contains("light"));
        assert!(!p.put([[0.; 2]; 5]));
        let mut spots = [[0.; 2]; 5];
        spots[4] = [-0.25, 0.125];
        assert!(p.put(spots) && !p.put(spots));
        let kept: Profile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(kept.spots(), spots);
        p.dock_only = true;
        p.select(2);
        assert!(
            serde_json::from_str::<Profile>(&serde_json::to_string(&p).unwrap())
                .unwrap()
                .dock_only
        );
    }
    #[test]
    fn dock_finish_is_independent_of_motion_and_scene() {
        for style in 0..=2 {
            let mut p = Profile {
                dock_style: style,
                ..Profile::default()
            };
            for scene in [1, 2, 0] {
                p.select(scene);
                let roundtrip: Profile =
                    serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
                assert_eq!(roundtrip.dock_style, style);
            }
        }
    }
    #[test]
    fn presets_preserve_the_user_motion_budget() {
        for motion in 0..3 {
            let mut p = Profile {
                motion,
                ..Profile::default()
            };
            for preset in [1, 2, 0] {
                p.select(preset);
                assert_eq!(motion, p.motion);
                assert_eq!(p.compact, preset == 1);
                assert_eq!(
                    p,
                    serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap()
                );
            }
        }
    }
}
