// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--uninstall-cleanup") {
        launcher_lib::installer::run_uninstall_cleanup_cli();
        return;
    }
    launcher_lib::run()
}
