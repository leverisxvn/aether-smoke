//! The apps of Aether in one program: files, the machine, papers, pictures, films and
//! recordings. Each window is a process of its own, so none can take another along.
#![windows_subsystem = "windows"]
#[path = "../app/mod.rs"]
mod app;
#[allow(dead_code)]
#[path = "../emblem.rs"]
mod emblem;
#[path = "../flow.rs"]
mod flow;
#[allow(dead_code)]
#[path = "../haul.rs"]
mod haul;
#[allow(dead_code)]
#[path = "../journal.rs"]
mod journal;
#[allow(dead_code)]
#[path = "../ledger.rs"]
mod ledger;
#[allow(dead_code)]
#[path = "../reader.rs"]
mod reader;
#[allow(dead_code)]
#[path = "../startup.rs"]
mod startup;
#[allow(dead_code)]
#[path = "../suite.rs"]
mod suite;
#[allow(dead_code)]
#[path = "../vitals.rs"]
mod vitals;
#[allow(dead_code)]
#[path = "../words.rs"]
mod words;

fn main() {
    journal::watch("App");
    words::begin();
    if let Err(e) = app::main() {
        journal::note(&format!("app: {e:#}"));
        std::process::exit(1);
    }
}
