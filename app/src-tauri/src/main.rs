//! Lumen Next on a computer: the program. Everything is in the library (`lib.rs`), which a phone's app loads too.
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

fn main() {
    lumen_next_lib::run();
}
