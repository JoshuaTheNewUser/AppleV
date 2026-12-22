//! AppleV — video editor.

// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // A separate AppleV process describes OFX plug-ins; a crash there
    // cannot take down the main editor.
    if let Some(code) = bv_ui_egui::plugin_scan_child() {
        std::process::exit(code);
    }
    // The command line and MCP for AI agents: no window.
    if let Some(code) = bv_ui_egui::command_line() {
        std::process::exit(code);
    }
    if let Err(e) = bv_ui_egui::run() {
        eprintln!("AppleV: {e}");
        std::process::exit(1);
    }
}
