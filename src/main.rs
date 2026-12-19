#![cfg_attr(not(test), windows_subsystem = "windows")]
mod apps;
mod cleanup;
mod downloads;
mod draw;
mod effects;
mod events;
mod glass;
mod host;
mod icons;
mod index;
mod machine;
mod media;
mod model;
mod motion;
mod optimize;
mod os;
mod pacer;
mod panels;
mod power;
mod progress;
mod render;
mod screens;
mod strips;
mod system;
mod temporary;
mod transfer;
mod ui;
fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}
#[cfg(feature = "checks")]
mod checks;

mod window;
fn main() {
    #[cfg(feature = "checks")]
    if std::env::args().any(|x| x == "--visual") {
        checks::visual();
        return;
    }

    if let Err(e) = unsafe { window::run() } {
        host::alert(&e.to_string())
    }
}
