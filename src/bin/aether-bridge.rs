//! Chrome/Edge Native Messaging. No URLs, titles or page data cross this port.
#[path = "../browser_link.rs"]
mod link;
use link::*;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    path::PathBuf,
};
fn receive() -> Option<Value> {
    let mut input = io::stdin().lock();
    let mut header = [0; 4];
    input.read_exact(&mut header).ok()?;
    let n = u32::from_le_bytes(header) as usize;
    if !(1..=4096).contains(&n) {
        return None;
    }
    let mut data = vec![0; n];
    input.read_exact(&mut data).ok()?;
    serde_json::from_slice(&data).ok()
}
fn send(v: Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(&v)?;
    let mut output = io::stdout().lock();
    output.write_all(&(bytes.len() as u32).to_le_bytes())?;
    output.write_all(&bytes)?;
    output.flush()
}
fn main() -> io::Result<()> {
    if std::env::args().nth(1) != Some(format!("chrome-extension://{EXT}/")) {
        return Ok(());
    }
    let Some(dir) = std::env::var_os("LOCALAPPDATA") else {
        return Ok(());
    };
    let root = PathBuf::from(dir).join("AetherSmoke/workspaces");
    let Some(first) = receive() else {
        return Ok(());
    };
    let Ok(r) = serde_json::from_value::<Route>(first["route"].clone()) else {
        return Ok(());
    };
    if !r.valid() {
        return send(json!({"error":"invalid"}));
    }
    let path = r.path(&root, "json");
    match first["op"].as_str() {
        Some("bind") => {
            if !root.join(format!("desk-{}-v1.json", r.desk)).is_file() {
                return send(json!({"error":"desk"}));
            }
            if routes(&root, r.desk)
                .iter()
                .any(|p| p.browser == r.browser && p.profile == r.profile && p.id != r.id)
            {
                return send(json!({"error":"conflict"}));
            }
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&tmp, serde_json::to_vec(&r)?)?;
            fs::rename(tmp, path)?;
            return send(json!({"ok":true}));
        }
        Some("unbind") => {
            if r.registered(&root) {
                fs::remove_file(path)?
            }
            return send(json!({"ok":true}));
        }
        Some("restore") if r.registered(&root) => {}
        _ => return send(json!({"error":"unlinked"})),
    }
    let request = r.path(&root, "request");
    let Some(id) = first["nonce"].as_str().and_then(|n| n.parse::<u64>().ok()) else {
        return Ok(());
    };
    let ticket = fs::read_to_string(&request).unwrap_or_default();
    let auto = ticket == format!("eco {} {id}", r.desk);
    let checkpoint = auto || ticket == format!("save {} {id}", r.desk);
    if !recent(&request)
        || (!checkpoint && ticket != format!("{} {id}", r.desk))
        || fs::remove_file(&request).is_err()
    {
        return send(json!({"error":"expired"}));
    }
    if checkpoint {
        send(json!({"checkpoint":id,"auto":auto}))?;
    } else {
        send(json!({"restore":id}))?;
    }
    if let Some(msg) = receive()
        && msg["id"].as_u64() == Some(id)
        && r.registered(&root)
    {
        let tmp = r.path(&root, &format!("{id}.tmp"));
        let status = if msg["ok"] != true {
            "false"
        } else if msg["eco"] == true {
            "eco"
        } else {
            "true"
        };
        fs::write(&tmp, format!("{id} {status}"))?;
        fs::rename(tmp, r.path(&root, "reply"))?;
        send(json!({"done":true}))?;
    }
    Ok(())
}
