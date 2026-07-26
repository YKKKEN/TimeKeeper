use crate::{
    app_state::AppState,
    errors::{AppError, AppResult},
    services::{
        autostart, cleanup, native_countdown, native_flip_clock, notification,
        settings::{self as settings_service, HistoryEvent, ReminderType},
    },
    tray,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsResponse {
    pub reminders: Vec<ReminderResponse>,
    pub history: Vec<HistoryResponse>,
    pub snooze_minutes: u64,
    pub notification_lead_seconds: u64,
    pub autostart_enabled: bool,
    pub exe_path: String,
    pub app_data_dir: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResponse {
    pub id: String,
    pub reminder_id: String,
    pub reminder_type: ReminderType,
    pub title: String,
    pub event: HistoryEvent,
    pub occurred_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderResponse {
    pub id: String,
    pub reminder_type: ReminderType,
    pub title: String,
    pub time: String,
    pub date: Option<String>,
    pub enabled: bool,
    pub weekdays: Vec<u8>,
    pub sort_order: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResponse {
    pub exe_path: String,
    pub app_data_dir: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderDraft {
    pub title: String,
    pub time: String,
    #[serde(default = "default_reminder_type")]
    pub reminder_type: ReminderType,
    pub date: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderUpdate {
    pub id: String,
    pub title: String,
    pub time: String,
    #[serde(default = "default_reminder_type")]
    pub reminder_type: ReminderType,
    pub date: Option<String>,
    pub enabled: bool,
    #[serde(default)]
    pub weekdays: Option<Vec<u8>>,
}

fn default_reminder_type() -> ReminderType {
    ReminderType::Daily
}

#[tauri::command]
pub fn get_settings() -> AppResult<SettingsResponse> {
    settings_response()
}

#[tauri::command]
pub fn add_reminder(
    draft: ReminderDraft,
    state: State<'_, AppState>,
) -> AppResult<SettingsResponse> {
    let mut reminder =
        settings_service::new_reminder(draft.title, draft.time, draft.reminder_type, draft.date)?;
    settings_service::update_settings(move |settings| {
        reminder.sort_order = settings.reminders.len() as i64;
        settings.reminders.push(reminder);
        Ok(())
    })?;
    state.scheduler.reschedule()?;
    settings_response()
}

#[tauri::command]
pub fn update_reminder(
    reminder: ReminderUpdate,
    state: State<'_, AppState>,
) -> AppResult<SettingsResponse> {
    let (normalized_time, time_valid) = match reminder.reminder_type {
        ReminderType::Daily => match settings_service::normalize_time(&reminder.time) {
            Ok(time) => (time, true),
            Err(_) => (String::new(), false),
        },
        ReminderType::Date if reminder.time.trim().is_empty() => (String::new(), true),
        ReminderType::Date => match settings_service::normalize_time(&reminder.time) {
            Ok(time) => (time, true),
            Err(_) => (String::new(), false),
        },
    };
    settings_service::update_settings(move |settings| {
        let target = settings
            .reminders
            .iter_mut()
            .find(|item| item.id == reminder.id)
            .ok_or_else(|| AppError::Message("提醒不存在".to_string()))?;
        if let Some(weekdays) = reminder.weekdays {
            target.weekdays = weekdays;
        }
        target.reminder_type = reminder.reminder_type;
        target.date = match target.reminder_type {
            ReminderType::Daily => None,
            ReminderType::Date => reminder
                .date
                .as_deref()
                .and_then(|date| settings_service::normalize_date(date).ok()),
        };
        target.title = settings_service::normalize_title(&reminder.title);
        target.enabled = reminder.enabled
            && time_valid
            && match target.reminder_type {
                ReminderType::Daily => !normalized_time.is_empty() && !target.weekdays.is_empty(),
                ReminderType::Date => target.date.is_some(),
            };
        target.time = normalized_time;
        Ok(())
    })?;
    state.scheduler.reschedule()?;
    settings_response()
}

#[tauri::command]
pub fn delete_reminder(id: String, state: State<'_, AppState>) -> AppResult<SettingsResponse> {
    settings_service::update_settings(move |settings| {
        settings.reminders.retain(|item| item.id != id);
        Ok(())
    })?;
    state.scheduler.reschedule()?;
    settings_response()
}

#[tauri::command]
pub fn reorder_reminders(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> AppResult<SettingsResponse> {
    settings_service::update_settings(move |settings| {
        let unique = ids.iter().collect::<std::collections::HashSet<_>>();
        if ids.len() != settings.reminders.len()
            || unique.len() != ids.len()
            || !settings
                .reminders
                .iter()
                .all(|item| unique.contains(&item.id))
        {
            return Err(AppError::Message("排序数据无效".to_string()));
        }
        for reminder in settings.reminders.iter_mut() {
            reminder.sort_order = ids
                .iter()
                .position(|id| id == &reminder.id)
                .ok_or_else(|| AppError::Message("排序数据无效".to_string()))?
                as i64;
        }
        Ok(())
    })?;
    state.scheduler.reschedule()?;
    settings_response()
}

#[tauri::command]
pub fn set_snooze_minutes(minutes: u64) -> AppResult<SettingsResponse> {
    settings_service::update_settings(|settings| {
        settings.snooze_minutes = settings_service::normalize_snooze_minutes(minutes);
        Ok(())
    })?;
    settings_response()
}

#[tauri::command]
pub fn set_notification_lead_seconds(
    seconds: u64,
    state: State<'_, AppState>,
) -> AppResult<SettingsResponse> {
    settings_service::update_settings(|settings| {
        settings.notification_lead_seconds =
            settings_service::normalize_notification_lead_seconds(seconds);
        Ok(())
    })?;
    state.scheduler.reschedule()?;
    settings_response()
}

#[tauri::command]
pub fn start_countdown(seconds: u64) -> AppResult<()> {
    if seconds == 0 {
        return Err(AppError::Message("倒计时时长必须大于 0 秒".to_string()));
    }
    notification::show_countdown(seconds)
}

#[tauri::command]
pub fn start_window_countdown(seconds: u64, theme: String) -> AppResult<()> {
    if seconds == 0 {
        return Err(AppError::Message("倒计时时长必须大于 0 秒".to_string()));
    }
    native_countdown::open(seconds, &theme)
}

#[tauri::command]
pub fn open_clock_window(app: AppHandle, theme: String) -> AppResult<()> {
    if let Some(window) = app.get_webview_window("flip-clock") {
        let _ = window.destroy();
    }
    native_flip_clock::open(&theme)
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> AppResult<SettingsResponse> {
    if enabled {
        autostart::enable()?;
    } else {
        autostart::disable()?;
    }
    settings_response()
}

#[tauri::command]
pub async fn cleanup_app_data(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<CleanupResponse> {
    notification::cancel_background_tasks();
    state.scheduler.stop().await?;
    let result = cleanup::cleanup_all()?;
    let response = CleanupResponse {
        exe_path: result.exe_path,
        app_data_dir: result.app_data_dir,
    };
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        app.exit(0);
    });
    Ok(response)
}

#[tauri::command]
pub fn show_settings_window(app: AppHandle) -> AppResult<()> {
    tray::show_settings_window(&app);
    Ok(())
}

fn settings_response() -> AppResult<SettingsResponse> {
    let settings = settings_service::load_settings()?;
    Ok(SettingsResponse {
        reminders: settings
            .reminders
            .into_iter()
            .map(|item| ReminderResponse {
                id: item.id,
                reminder_type: item.reminder_type,
                title: item.title,
                time: item.time,
                date: item.date,
                enabled: item.enabled,
                weekdays: item.weekdays,
                sort_order: item.sort_order,
            })
            .collect(),
        history: settings
            .history
            .into_iter()
            .map(|item| HistoryResponse {
                id: item.id,
                reminder_id: item.reminder_id,
                reminder_type: item.reminder_type,
                title: item.title,
                event: item.event,
                occurred_at: item.occurred_at,
            })
            .collect(),
        snooze_minutes: settings.snooze_minutes,
        notification_lead_seconds: settings.notification_lead_seconds,
        autostart_enabled: autostart::is_enabled()?,
        exe_path: std::env::current_exe()?.display().to_string(),
        app_data_dir: settings_service::app_data_dir()?.display().to_string(),
    })
}
