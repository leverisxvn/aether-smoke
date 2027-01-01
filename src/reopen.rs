//! A workspace file is data, not a command line. Only a receipt created from
//! a live window of this Windows user can authorize a no-argument activation.
use super::*;
use std::os::windows::process::CommandExt;
use windows::Win32::{Security::Cryptography::*, Storage::FileSystem::GetDriveTypeW};
use windows::core::HSTRING;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub(in super::super::super) enum Launch {
    Package(String),
    /// One of the apps of Aether, by its name.
    Own(String),
    Desktop {
        path: String,
        bytes: u64,
        modified: u128,
    },
}
fn fixed(path: &str) -> bool {
    let b = path.as_bytes();
    if b.len() < 7
        || !b[0].is_ascii_alphabetic()
        || &b[1..3] != b":\\"
        || path[3..].contains([':', '/', '"', '\0'])
        || path[3..]
            .split('\\')
            .any(|s| s.is_empty() || s.ends_with([' ', '.']))
        || !path.to_ascii_lowercase().ends_with(".exe")
    {
        return false;
    }
    unsafe { GetDriveTypeW(&HSTRING::from(&path[..3])) == 3 }
}
fn desktop(path: &str) -> Option<Launch> {
    if !fixed(path) {
        return None;
    }
    let exe = Path::new(path);
    let name = exe.file_stem()?.to_str()?.to_ascii_lowercase();
    if matches!(
        name.as_str(),
        "cmd"
            | "powershell"
            | "pwsh"
            | "conhost"
            | "rundll32"
            | "regsvr32"
            | "wscript"
            | "cscript"
            | "mshta"
            | "applicationframehost"
            | "shellexperiencehost"
            | "searchhost"
            | "startmenuexperiencehost"
            | "explorer"
            | "python"
            | "pythonw"
            | "node"
            | "msiexec"
            | "setup"
            | "uninstall"
            | "dllhost"
            | "taskhostw"
            | "svchost"
            | "consent"
            | "aether bar"
            | "aether lab"
            | "aether-lab"
    ) {
        return None;
    }
    let m = exe.metadata().ok()?;
    if !m.is_file() {
        return None;
    }
    Some(Launch::Desktop {
        path: path.to_owned(),
        bytes: m.len(),
        modified: m
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    })
}
pub(crate) fn protect(data: &[u8], seal: bool) -> Option<Vec<u8>> {
    if data.is_empty() || data.len() > 32768 {
        return None;
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if seal {
            CryptProtectData(
                &input,
                w!("Aether workspace v1"),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
        .ok()?;
        if out.pbData.is_null() {
            return None;
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData.cast()));
        Some(result)
    }
}
pub(in super::super::super) fn receipt(key: &Key) -> Option<Vec<u8>> {
    let launch = match key.app_id.as_deref() {
        Some(id) if id.contains('!') => Launch::Package(id.to_owned()),
        Some(id) if crate::suite::which(id).is_some() => Launch::Own(id.to_owned()),
        _ => desktop(&key.exe)?,
    };
    let mut bytes = protect(
        &serde_json::to_vec(&("Aether.Restore.v1", key, &launch)).ok()?,
        true,
    )?;
    // Detect accidental file corruption anywhere in the serialized envelope.
    // Only the Windows-protected payload authorizes a launch.
    bytes.extend_from_slice(&crc32fast::hash(&bytes).to_le_bytes());
    Some(bytes)
}
pub(in super::super::super) fn decode(key: &Key, seal: &[u8]) -> Option<Launch> {
    let (protected, checksum) = seal.split_last_chunk::<4>()?;
    if crc32fast::hash(protected) != u32::from_le_bytes(*checksum) {
        return None;
    }
    let bytes = protect(protected, false)?;
    let (tag, owner, item): (String, Key, Launch) = serde_json::from_slice(&bytes).ok()?;
    (tag == "Aether.Restore.v1" && owner == *key).then_some(item)
}
impl Launch {
    pub(in super::super::super) fn run(&self) -> bool {
        self.start(&[])
    }
    /// The same after it was sent away. A browser brings its pages back with it.
    pub(in super::super::super) fn again(&self) -> bool {
        const PAGES: [&str; 5] = ["chrome", "msedge", "brave", "vivaldi", "opera"];
        let pages = match self {
            Self::Desktop { path, .. } => Path::new(path)
                .file_stem()
                .and_then(|n| n.to_str())
                .is_some_and(|n| PAGES.iter().any(|p| p.eq_ignore_ascii_case(n))),
            Self::Package(_) | Self::Own(_) => false,
        };
        self.start(if pages {
            &["--restore-last-session"]
        } else {
            &[]
        })
    }
    fn start(&self, words: &[&str]) -> bool {
        match self {
            Self::Package(id) => crate::actions::activate_package(id),
            Self::Own(id) => crate::actions::activate(&crate::actions::Action::Open(id.clone())),
            Self::Desktop { path, .. } if desktop(path).as_ref() == Some(self) => {
                // No shell, foreign arguments, inherited stdin, profile command or
                // elevation.
                let mut cmd = std::process::Command::new(path);
                cmd.args(words);
                if let Some(dir) = Path::new(path).parent() {
                    cmd.current_dir(dir);
                }
                cmd.creation_flags(0x08000000)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .is_ok()
            }
            _ => false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_is_bound_to_captured_program() {
        for path in [
            r"\\server\share\run.exe",
            r"C:\a\..\b.exe",
            "https://example.com",
            r"C:\a.exe:other.exe",
            r"C:\a.bat",
            r"C:\a.exe /test",
            r"C:\Windows\System32\cmd.exe",
        ] {
            assert!(desktop(path).is_none())
        }
        let mut key = Key {
            exe: "app.exe".into(),
            class: "a".into(),
            caption: 1,
            app_id: Some("Fixture!Demo".into()),
        };
        let mut seal = receipt(&key).unwrap();
        assert_eq!(
            decode(&key, &seal),
            Some(Launch::Package("Fixture!Demo".into()))
        );
        key.exe = "other.exe".into();
        assert!(decode(&key, &seal).is_none());
        key.exe = "app.exe".into();
        seal[10] ^= 1;
        assert!(decode(&key, &seal).is_none());
        assert!(decode(&key, &[]).is_none());
    }
}
