use crate::{
    errors::AppResult,
    services::{native_countdown, native_flip_clock, notification},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

pub fn create_tray(app: &AppHandle) -> AppResult<()> {
    let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &quit])?;

    let mut builder = TrayIconBuilder::with_id("timekeeper")
        .tooltip("TimeKeeper")
        .menu(&menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "settings" => show_settings_view(app),
            "quit" => quit_app(app),
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn show_main_window(app: &AppHandle) {
    show_window(app);
    let _ = app.emit_to("main", "timekeeper-open-main", ());
}

pub fn show_settings_view(app: &AppHandle) {
    show_window(app);
    let _ = app.emit_to("main", "timekeeper-open-settings", ());
}

pub fn show_settings_window(app: &AppHandle) {
    show_main_window(app);
}

fn quit_app(app: &AppHandle) {
    notification::cancel_background_tasks();
    native_flip_clock::close();
    native_countdown::close();
    app.exit(0);
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
