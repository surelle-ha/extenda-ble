#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../desktop/mod.rs"]
mod desktop;

fn main() -> iced::Result {
    desktop::run()
}
