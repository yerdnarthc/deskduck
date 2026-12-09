#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use deskduck_audio as _;

fn main() {
    let _settings = deskduck_core::AppSettings::load_default();
}
