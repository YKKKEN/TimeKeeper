use crate::errors::{AppError, AppResult};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

const APP_DIR_NAME: &str = "TimeKeeper";
const SETTINGS_FILE: &str = "settings.json";
static SETTINGS_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub reminders: Vec<Reminder>,
    #[serde(default = "default_snooze_minutes")]
    pub snooze_minutes: u64,
    #[serde(default = "default_notification_lead_seconds")]
    pub notification_lead_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notification_time: Option<String>,
    #[serde(default)]
    pub history: Vec<HistoryRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    #[serde(default = "default_reminder_type")]
    pub reminder_type: ReminderType,
    pub title: String,
    pub time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_weekdays")]
    pub weekdays: Vec<u8>,
    #[serde(default)]
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    pub id: String,
    pub reminder_id: String,
    pub reminder_type: ReminderType,
    pub title: String,
    pub event: HistoryEvent,
    pub occurred_at: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum HistoryEvent {
    Triggered,
    Snoozed,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReminderType {
    Daily,
    Date,
}

fn default_reminder_type() -> ReminderType {
    ReminderType::Daily
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            reminders: Vec::new(),
            snooze_minutes: default_snooze_minutes(),
            notification_lead_seconds: default_notification_lead_seconds(),
            notification_time: None,
            history: Vec::new(),
        }
    }
}

fn default_enabled() -> bool {
    true
}

fn default_weekdays() -> Vec<u8> {
    vec![1, 2, 3, 4, 5, 6, 7]
}

pub fn default_snooze_minutes() -> u64 {
    10
}

pub fn normalize_snooze_minutes(value: u64) -> u64 {
    match value {
        5 | 10 | 20 | 30 => value,
        _ => default_snooze_minutes(),
    }
}

pub fn default_notification_lead_seconds() -> u64 {
    10
}

pub fn normalize_notification_lead_seconds(value: u64) -> u64 {
    value.min(3600)
}

pub fn app_data_dir() -> AppResult<PathBuf> {
    let base = dirs::data_dir()
        .or_else(dirs::config_dir)
        .ok_or_else(|| AppError::Message("无法定位 AppData 目录".to_string()))?;
    Ok(base.join(APP_DIR_NAME))
}

pub fn settings_path() -> AppResult<PathBuf> {
    Ok(app_data_dir()?.join(SETTINGS_FILE))
}

pub fn load_settings() -> AppResult<Settings> {
    let _guard = settings_lock()
        .lock()
        .map_err(|_| AppError::Message("设置存储锁已损坏".to_string()))?;
    load_settings_unlocked()
}

pub fn update_settings<T>(update: impl FnOnce(&mut Settings) -> AppResult<T>) -> AppResult<T> {
    let _guard = settings_lock()
        .lock()
        .map_err(|_| AppError::Message("设置存储锁已损坏".to_string()))?;
    let mut settings = load_settings_unlocked()?;
    let result = update(&mut settings)?;
    save_settings_unlocked(&settings)?;
    Ok(result)
}

pub fn remove_app_data() -> AppResult<()> {
    let _guard = settings_lock()
        .lock()
        .map_err(|_| AppError::Message("设置存储锁已损坏".to_string()))?;
    let dir = app_data_dir()?;
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

fn settings_lock() -> &'static Mutex<()> {
    SETTINGS_LOCK.get_or_init(|| Mutex::new(()))
}

fn load_settings_unlocked() -> AppResult<Settings> {
    let path = settings_path()?;
    if !path.exists() {
        let settings = Settings::default();
        save_settings_unlocked(&settings)?;
        return Ok(settings);
    }

    let raw = fs::read_to_string(&path)?;
    let (mut parsed, recovered) = match serde_json::from_str::<Settings>(&raw) {
        Ok(settings) => (settings, false),
        Err(error) => {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|value| value.as_secs())
                .unwrap_or_default();
            let backup = path.with_file_name(format!("settings.corrupt-{timestamp}.json"));
            fs::copy(&path, &backup)?;
            log::error!("设置文件无法解析，已备份至 {}：{}", backup.display(), error);
            (Settings::default(), true)
        }
    };
    migrate_legacy_settings(&mut parsed);
    let history_count_before_normalize = parsed.history.len();
    normalize_settings(&mut parsed);
    if recovered || parsed.history.len() != history_count_before_normalize {
        save_settings_unlocked(&parsed)?;
    }
    Ok(parsed)
}

fn save_settings_unlocked(settings: &Settings) -> AppResult<()> {
    let mut next = settings.clone();
    normalize_settings(&mut next);
    for reminder in &mut next.reminders {
        if reminder.enabled && !reminder.time.is_empty() {
            validate_time(&reminder.time)?;
        }
    }
    let dir = app_data_dir()?;
    fs::create_dir_all(&dir)?;
    let path = dir.join(SETTINGS_FILE);
    let temporary = dir.join(format!("{SETTINGS_FILE}.tmp"));
    let backup = dir.join(format!("{SETTINGS_FILE}.bak"));
    fs::write(&temporary, serde_json::to_string_pretty(&next)?)?;
    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        fs::rename(&path, &backup)?;
    }
    if let Err(error) = fs::rename(&temporary, &path) {
        if backup.exists() {
            let _ = fs::rename(&backup, &path);
        }
        return Err(error.into());
    }
    if backup.exists() {
        fs::remove_file(backup)?;
    }
    Ok(())
}

pub fn validate_time(value: &str) -> AppResult<&str> {
    let (hour, minute) = value.split_once(':').ok_or(AppError::InvalidTime)?;
    if hour.len() != 2 || minute.len() != 2 {
        return Err(AppError::InvalidTime);
    }
    let hour = hour.parse::<u8>().map_err(|_| AppError::InvalidTime)?;
    let minute = minute.parse::<u8>().map_err(|_| AppError::InvalidTime)?;
    if hour > 23 || minute > 59 {
        return Err(AppError::InvalidTime);
    }
    Ok(value)
}

pub fn normalize_time(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    let (hour, minute) = trimmed
        .split_once(':')
        .or_else(|| trimmed.split_once('.'))
        .ok_or(AppError::InvalidTime)?;
    if hour.len() > 2 || minute.is_empty() || minute.len() > 2 {
        return Err(AppError::InvalidTime);
    }
    let hour = if hour.is_empty() {
        0
    } else {
        hour.parse::<u8>().map_err(|_| AppError::InvalidTime)?
    };
    let minute = minute.parse::<u8>().map_err(|_| AppError::InvalidTime)?;
    if hour > 23 || minute > 59 {
        return Err(AppError::InvalidTime);
    }
    Ok(format!("{hour:02}:{minute:02}"))
}

pub fn parse_time(value: &str) -> AppResult<(u32, u32)> {
    let normalized = normalize_time(value)?;
    let (hour, minute) = normalized.split_once(':').ok_or(AppError::InvalidTime)?;
    Ok((
        hour.parse::<u32>().map_err(|_| AppError::InvalidTime)?,
        minute.parse::<u32>().map_err(|_| AppError::InvalidTime)?,
    ))
}

pub fn normalize_date(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    let date = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map_err(|_| AppError::Message("日期格式无效，请使用 YYYY-MM-DD".to_string()))?;
    Ok(date.format("%Y-%m-%d").to_string())
}

pub fn parse_date(value: &str) -> AppResult<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| AppError::Message("日期格式无效，请使用 YYYY-MM-DD".to_string()))
}

pub fn new_reminder(
    title: String,
    time: String,
    reminder_type: ReminderType,
    date: Option<String>,
) -> AppResult<Reminder> {
    let time = match reminder_type {
        ReminderType::Daily => normalize_time(&time)?,
        ReminderType::Date if time.trim().is_empty() => String::new(),
        ReminderType::Date => normalize_time(&time)?,
    };
    let normalized_date = match reminder_type {
        ReminderType::Daily => None,
        ReminderType::Date => {
            Some(normalize_date(date.as_deref().ok_or_else(|| {
                AppError::Message("日期不能为空".to_string())
            })?)?)
        }
    };

    Ok(Reminder {
        id: unique_id(),
        reminder_type,
        title: normalize_title(&title),
        time,
        date: normalized_date,
        enabled: true,
        weekdays: default_weekdays(),
        sort_order: 0,
    })
}

pub fn normalize_title(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "时间提醒".to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn normalize_settings(settings: &mut Settings) {
    settings.notification_time = None;
    settings.snooze_minutes = normalize_snooze_minutes(settings.snooze_minutes);
    settings.notification_lead_seconds =
        normalize_notification_lead_seconds(settings.notification_lead_seconds);
    let history_cutoff = chrono::Utc::now().timestamp() - 7 * 24 * 60 * 60;
    settings
        .history
        .retain(|record| record.occurred_at >= history_cutoff);
    settings
        .history
        .sort_by(|left, right| right.occurred_at.cmp(&left.occurred_at));
    settings.reminders.sort_by_key(|item| item.sort_order);
    for (index, reminder) in settings.reminders.iter_mut().enumerate() {
        reminder.title = normalize_title(&reminder.title);
        normalize_weekdays(&mut reminder.weekdays);
        match reminder.reminder_type {
            ReminderType::Daily => {
                match normalize_time(&reminder.time) {
                    Ok(time) => reminder.time = time,
                    Err(_) => {
                        reminder.time.clear();
                        reminder.enabled = false;
                    }
                }
                reminder.date = None;
                if reminder.weekdays.is_empty() || reminder.time.is_empty() {
                    reminder.enabled = false;
                }
            }
            ReminderType::Date => {
                if reminder.time.trim().is_empty() {
                    reminder.time.clear();
                } else {
                    match normalize_time(&reminder.time) {
                        Ok(time) => reminder.time = time,
                        Err(_) => {
                            reminder.time.clear();
                            reminder.enabled = false;
                        }
                    }
                }
                reminder.weekdays.clear();
                match reminder.date.as_deref().map(normalize_date) {
                    Some(Ok(date)) => reminder.date = Some(date),
                    _ => {
                        reminder.date = None;
                        reminder.enabled = false;
                    }
                }
            }
        }
        reminder.sort_order = index as i64;
    }
}

pub fn append_history(settings: &mut Settings, reminder: &Reminder, event: HistoryEvent) {
    let occurred_at = chrono::Utc::now().timestamp();
    settings.history.push(HistoryRecord {
        id: format!("history-{}-{}", unique_id(), occurred_at),
        reminder_id: reminder.id.clone(),
        reminder_type: reminder.reminder_type.clone(),
        title: reminder.title.clone(),
        event,
        occurred_at,
    });
}

fn migrate_legacy_settings(settings: &mut Settings) {
    if !settings.reminders.is_empty() {
        return;
    }
    if let Some(time) = settings.notification_time.clone() {
        if validate_time(&time).is_ok() {
            settings.reminders = vec![Reminder {
                id: "legacy".to_string(),
                reminder_type: ReminderType::Daily,
                title: "每日提醒".to_string(),
                time,
                date: None,
                enabled: true,
                weekdays: default_weekdays(),
                sort_order: 0,
            }];
        }
    }
}

fn normalize_weekdays(weekdays: &mut Vec<u8>) {
    weekdays.retain(|day| (1..=7).contains(day));
    weekdays.sort_unstable();
    weekdays.dedup();
}

fn unique_id() -> String {
    static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let sequence = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("reminder-{nanos}-{sequence}")
}

#[cfg(test)]
mod tests {
    use super::normalize_time;

    #[test]
    fn normalizes_colon_and_dot_time_shortcuts() {
        assert_eq!(normalize_time("3:4").unwrap(), "03:04");
        assert_eq!(normalize_time("3.4").unwrap(), "03:04");
        assert_eq!(normalize_time(".04").unwrap(), "00:04");
        assert_eq!(normalize_time(".4").unwrap(), "00:04");
    }

    #[test]
    fn rejects_invalid_time_shortcuts() {
        assert!(normalize_time("24.00").is_err());
        assert!(normalize_time("3.60").is_err());
        assert!(normalize_time("3.").is_err());
        assert!(normalize_time("304").is_err());
    }
}
