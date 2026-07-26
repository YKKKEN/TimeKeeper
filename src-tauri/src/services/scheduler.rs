use crate::{
    errors::{AppError, AppResult},
    services::{
        notification,
        settings::{self, HistoryEvent, Reminder, ReminderType},
    },
};
use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

const TRIGGER_GRACE_SECONDS: i64 = 5;

#[derive(Debug)]
pub enum SchedulerCommand {
    Reschedule,
    Snooze(Reminder),
    Complete(Reminder),
    Stop,
}

pub struct Scheduler {
    sender: mpsc::UnboundedSender<SchedulerCommand>,
    task: Mutex<Option<JoinHandle<()>>>,
}

impl Scheduler {
    pub fn start(app: AppHandle) -> AppResult<Self> {
        let (sender, mut receiver) = mpsc::unbounded_channel::<SchedulerCommand>();
        let loop_sender = sender.clone();
        let loop_app = app.clone();

        let task = tauri::async_runtime::spawn(async move {
            let mut fired: HashMap<(String, i64), i64> = HashMap::new();
            let mut snoozes: HashMap<String, Instant> = HashMap::new();
            loop {
                let now = Local::now();
                fired.retain(|_, retain_until| *retain_until > now.timestamp());
                let (scheduled_delay, scheduled) = match next_due_reminder(&fired) {
                    Ok(Some(next)) => next,
                    Ok(None) => (Duration::from_secs(60 * 60), None),
                    Err(err) => {
                        log::error!("计算下一次提醒时间失败：{err}");
                        (Duration::from_secs(60), None)
                    }
                };
                let snoozed = snoozes
                    .iter()
                    .min_by_key(|(_, due)| *due)
                    .map(|(id, due)| (id.clone(), due.saturating_duration_since(Instant::now())));
                let (delay, snoozed_id) = match snoozed {
                    Some((id, snooze_delay)) if snooze_delay <= scheduled_delay => {
                        (snooze_delay, Some(id))
                    }
                    _ => (scheduled_delay, None),
                };

                tokio::select! {
                    _ = tokio::time::sleep(delay) => {
                        if let Some(id) = snoozed_id {
                            snoozes.remove(&id);
                            match settings::load_settings() {
                                Ok(app_settings) => {
                                    if let Some(reminder) = app_settings
                                        .reminders
                                        .into_iter()
                                        .find(|item| item.id == id && item.enabled)
                                    {
                                        if let Err(err) = notification::show_snoozed_reminder(
                                            reminder.clone(),
                                            loop_sender.clone(),
                                        ) {
                                            log::error!("显示稍后提醒失败：{err}");
                                        } else if let Err(err) = record_history(
                                            &reminder,
                                            HistoryEvent::Triggered,
                                            false,
                                            &loop_app,
                                        ) {
                                            log::error!("记录稍后提醒历史失败：{err}");
                                        }
                                    }
                                }
                                Err(err) => log::error!("读取稍后提醒设置失败：{err}"),
                            }
                        } else if let Some(scheduled) = scheduled {
                            let countdown_seconds = (scheduled.target - Local::now())
                                .num_seconds()
                                .max(0) as u64;
                            fired.insert(scheduled.key, scheduled.retain_until.timestamp());
                            if let Err(err) = notification::show_reminder(
                                scheduled.reminder.clone(),
                                countdown_seconds,
                                loop_sender.clone(),
                            ) {
                                log::error!("显示提醒失败：{err}");
                            } else if let Err(err) = record_history(
                                &scheduled.reminder,
                                HistoryEvent::Triggered,
                                false,
                                &loop_app,
                            ) {
                                log::error!("记录提醒历史失败：{err}");
                            }
                        }
                    }
                    command = receiver.recv() => {
                        match command {
                            Some(SchedulerCommand::Reschedule) => continue,
                            Some(SchedulerCommand::Snooze(reminder)) => {
                                let snooze_minutes = settings::load_settings()
                                    .map(|settings| settings.snooze_minutes)
                                    .unwrap_or_else(|_| settings::default_snooze_minutes());
                                snoozes.insert(
                                    reminder.id.clone(),
                                    Instant::now() + Duration::from_secs(snooze_minutes * 60),
                                );
                                if let Err(err) = record_history(
                                    &reminder,
                                    HistoryEvent::Snoozed,
                                    false,
                                    &loop_app,
                                ) {
                                    log::error!("记录稍后操作失败：{err}");
                                }
                            }
                            Some(SchedulerCommand::Complete(reminder)) => {
                                snoozes.remove(&reminder.id);
                                if let Err(err) = record_history(
                                    &reminder,
                                    HistoryEvent::Completed,
                                    reminder.reminder_type == ReminderType::Date,
                                    &loop_app,
                                ) {
                                    log::error!("记录提醒完成失败：{err}");
                                }
                            }
                            Some(SchedulerCommand::Stop) | None => break,
                        }
                    }
                }
            }
        });

        Ok(Self {
            sender,
            task: Mutex::new(Some(task)),
        })
    }

    pub fn reschedule(&self) -> AppResult<()> {
        self.sender
            .send(SchedulerCommand::Reschedule)
            .map_err(|err| AppError::Message(err.to_string()))
    }

    pub async fn stop(&self) -> AppResult<()> {
        self.sender
            .send(SchedulerCommand::Stop)
            .map_err(|err| AppError::Message(err.to_string()))?;
        let task = self
            .task
            .lock()
            .map_err(|_| AppError::Message("调度器状态锁已损坏".to_string()))?
            .take();
        if let Some(task) = task {
            task.await
                .map_err(|err| AppError::Message(format!("停止调度器失败：{err}")))?;
        }
        Ok(())
    }
}

fn record_history(
    reminder: &Reminder,
    event: HistoryEvent,
    remove_date: bool,
    app: &AppHandle,
) -> AppResult<()> {
    let reminder = reminder.clone();
    settings::update_settings(move |app_settings| {
        settings::append_history(app_settings, &reminder, event);
        if remove_date {
            app_settings.reminders.retain(|item| item.id != reminder.id);
        }
        Ok(())
    })?;
    let _ = app.emit("timekeeper-settings-changed", ());
    Ok(())
}

struct ScheduledReminder {
    reminder: Reminder,
    target: DateTime<Local>,
    key: (String, i64),
    retain_until: DateTime<Local>,
}

fn next_due_reminder(
    fired: &HashMap<(String, i64), i64>,
) -> AppResult<Option<(Duration, Option<ScheduledReminder>)>> {
    let app_settings = settings::load_settings()?;
    let now = Local::now();
    let lead_seconds = app_settings.notification_lead_seconds.min(i64::MAX as u64) as i64;
    let mut next: Option<(DateTime<Local>, Option<ScheduledReminder>)> = None;

    for reminder in app_settings
        .reminders
        .into_iter()
        .filter(|item| item.enabled)
    {
        let Some(target) = next_target_for_reminder(&reminder, now)? else {
            continue;
        };
        let key = (reminder.id.clone(), target.key_timestamp);
        let (event_time, scheduled) = if fired.contains_key(&key) {
            (target.retain_until, None)
        } else {
            let notify_at = if target.use_lead {
                target.at - chrono::Duration::seconds(lead_seconds)
            } else {
                target.at
            };
            (
                notify_at.max(now),
                Some(ScheduledReminder {
                    reminder,
                    target: target.at,
                    key,
                    retain_until: target.retain_until,
                }),
            )
        };

        if next
            .as_ref()
            .map(|(current, _)| event_time < *current)
            .unwrap_or(true)
        {
            next = Some((event_time, scheduled));
        }
    }

    let Some((event_time, scheduled)) = next else {
        return Ok(None);
    };

    let delay = (event_time - now)
        .to_std()
        .map_err(|err| AppError::Message(err.to_string()))?;
    Ok(Some((delay, scheduled)))
}

fn next_target_for_reminder(
    reminder: &Reminder,
    now: DateTime<Local>,
) -> AppResult<Option<ReminderTarget>> {
    match reminder.reminder_type {
        ReminderType::Daily => {
            let (hour, minute) = settings::parse_time(&reminder.time)?;
            next_daily_target(reminder, now, hour, minute)
        }
        ReminderType::Date if reminder.time.trim().is_empty() => {
            next_date_target_without_time(reminder, now)
        }
        ReminderType::Date => {
            let (hour, minute) = settings::parse_time(&reminder.time)?;
            next_date_target(reminder, now, hour, minute)
        }
    }
}

struct ReminderTarget {
    at: DateTime<Local>,
    key_timestamp: i64,
    retain_until: DateTime<Local>,
    use_lead: bool,
}

fn next_daily_target(
    reminder: &Reminder,
    now: DateTime<Local>,
    hour: u32,
    minute: u32,
) -> AppResult<Option<ReminderTarget>> {
    if reminder.weekdays.is_empty() {
        return Ok(None);
    }

    for offset in 0..=7 {
        let day = now + chrono::Duration::days(offset);
        let weekday = day.weekday().number_from_monday() as u8;
        if !reminder.weekdays.contains(&weekday) {
            continue;
        }
        let candidate = Local
            .with_ymd_and_hms(day.year(), day.month(), day.day(), hour, minute, 0)
            .single()
            .ok_or_else(|| AppError::Message("无法计算本地提醒时间".to_string()))?;
        if candidate + chrono::Duration::seconds(TRIGGER_GRACE_SECONDS) > now {
            return Ok(Some(ReminderTarget {
                at: candidate,
                key_timestamp: candidate.timestamp(),
                retain_until: candidate + chrono::Duration::seconds(TRIGGER_GRACE_SECONDS),
                use_lead: true,
            }));
        }
    }

    Ok(None)
}

fn next_date_target(
    reminder: &Reminder,
    now: DateTime<Local>,
    hour: u32,
    minute: u32,
) -> AppResult<Option<ReminderTarget>> {
    let Some(date) = reminder.date.as_deref() else {
        return Ok(None);
    };
    let date = settings::parse_date(date)?;
    let candidate = Local
        .with_ymd_and_hms(date.year(), date.month(), date.day(), hour, minute, 0)
        .single()
        .ok_or_else(|| AppError::Message("无法计算本地提醒日期".to_string()))?;

    if candidate + chrono::Duration::seconds(TRIGGER_GRACE_SECONDS) > now {
        Ok(Some(ReminderTarget {
            at: candidate,
            key_timestamp: candidate.timestamp(),
            retain_until: candidate + chrono::Duration::seconds(TRIGGER_GRACE_SECONDS),
            use_lead: true,
        }))
    } else {
        Ok(None)
    }
}

fn next_date_target_without_time(
    reminder: &Reminder,
    now: DateTime<Local>,
) -> AppResult<Option<ReminderTarget>> {
    let Some(date) = reminder.date.as_deref() else {
        return Ok(None);
    };
    let date = settings::parse_date(date)?;
    let today = now.date_naive();
    if date < today {
        return Ok(None);
    }

    let start_of_day = local_start_of_day(date)?;
    let retain_until = local_start_of_day(
        date.succ_opt()
            .ok_or_else(|| AppError::Message("无法计算下一天日期".to_string()))?,
    )?;

    Ok(Some(ReminderTarget {
        at: if date == today { now } else { start_of_day },
        key_timestamp: start_of_day.timestamp(),
        retain_until,
        use_lead: false,
    }))
}

fn local_start_of_day(date: NaiveDate) -> AppResult<DateTime<Local>> {
    Local
        .with_ymd_and_hms(date.year(), date.month(), date.day(), 0, 0, 0)
        .single()
        .ok_or_else(|| AppError::Message("无法计算本地提醒日期".to_string()))
}
