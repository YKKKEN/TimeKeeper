#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--native-countdown-window") {
        timekeeper_lib::run_native_countdown();
        return;
    }

    if std::env::args().any(|arg| arg == "--native-clock-window") {
        timekeeper_lib::run_native_clock();
        return;
    }

    timekeeper_lib::run();
}
