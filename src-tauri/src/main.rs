// Without this, a console window would open next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod platform;

fn main() {
    app::run();
}
