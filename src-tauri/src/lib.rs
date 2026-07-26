mod app_state;
mod commands;
mod errors;
mod services;
mod tray;

use app_state::AppState;
use services::{aumid, scheduler::Scheduler};
use tauri::{AppHandle, Manager, WindowEvent};

pub fn run() {
    std::panic::set_hook(Box::new(|panic_info| {
        log::error!("panic captured: {panic_info}");
    }));

    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !handle_launch_args(app, &args) {
                crate::tray::show_main_window(app);
            }
        }))
        .setup(|app| {
            aumid::register_aumid()?;
            let app_handle = app.handle().clone();
            let scheduler = Scheduler::start(app_handle.clone())?;
            app.manage(AppState::new(scheduler));
            tray::create_tray(app.handle())?;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
            let args = std::env::args().collect::<Vec<_>>();
            let _ = handle_launch_args(app.handle(), &args);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, WindowEvent::CloseRequested { .. }) {
                let WindowEvent::CloseRequested { api, .. } = event else {
                    return;
                };
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::get_settings,
            commands::settings::add_reminder,
            commands::settings::update_reminder,
            commands::settings::delete_reminder,
            commands::settings::reorder_reminders,
            commands::settings::set_snooze_minutes,
            commands::settings::set_notification_lead_seconds,
            commands::settings::start_countdown,
            commands::settings::start_window_countdown,
            commands::settings::open_clock_window,
            commands::settings::set_autostart,
            commands::settings::cleanup_app_data,
            commands::settings::show_settings_window,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run TimeKeeper");
}

pub fn run_native_clock() {
    if let Err(err) = services::native_flip_clock::run_standalone() {
        log::error!("failed to run native clock: {err}");
    }
}

pub fn run_native_countdown() {
    if let Err(err) = services::native_countdown::run_standalone() {
        log::error!("failed to run native countdown: {err}");
    }
}

fn handle_launch_args(app: &AppHandle, args: &[String]) -> bool {
    if args.iter().any(|arg| arg == "--clock") {
        let _ = commands::settings::open_clock_window(app.clone(), "system".to_string());
        return true;
    }

    if args.iter().any(|arg| arg == "--settings") {
        tray::show_settings_view(app);
        return true;
    }

    if args.iter().any(|arg| arg == "--show") {
        tray::show_main_window(app);
        return true;
    }

    false
}
