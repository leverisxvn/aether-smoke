//! The native host and Bar exchange only routing metadata and short-lived requests.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
pub const EXT: &str = "pbfnfeoencmodlmlmddolegmgaidmdjp";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Route {
    pub id: String,
    pub browser: String,
    pub profile: String,
    pub desk: usize,
}
impl Route {
    pub fn valid(&self) -> bool {
        (1..=3).contains(&self.desk)
            && self.id.len() == 32
            && self.id.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(self.browser.as_str(), "chrome" | "edge")
            && (self.profile == "Default"
                || self.profile.strip_prefix("Profile ").is_some_and(|n| {
                    !n.is_empty() && n.len() <= 6 && n.bytes().all(|c| c.is_ascii_digit())
                }))
    }
    pub fn path(&self, root: &Path, suffix: &str) -> PathBuf {
        root.join(format!("profile-{}.{}", self.id, suffix))
    }
    pub fn registered(&self, root: &Path) -> bool {
        self.valid() && read(&self.path(root, "json")).as_ref() == Some(self)
    }
}
fn read(path: &Path) -> Option<Route> {
    if fs::metadata(path).ok()?.len() > 1024 {
        return None;
    }
    let r: Route = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    r.valid().then_some(r)
}
pub fn routes(root: &Path, desk: usize) -> Vec<Route> {
    let Ok(entries) = fs::read_dir(root) else {
        return vec![];
    };
    entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if !e.file_name().to_str()?.starts_with("profile-") || path.extension()? != "json" {
                return None;
            }
            let r = read(&path)?;
            (r.desk == desk && r.path(root, "json") == path).then_some(r)
        })
        .collect()
}
pub fn recent(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|ts| SystemTime::now().duration_since(ts).ok())
        .is_some_and(|d| d < Duration::from_secs(18))
}
