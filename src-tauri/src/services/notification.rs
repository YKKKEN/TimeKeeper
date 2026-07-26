use crate::{
    errors::AppResult,
    services::{
        aumid,
        scheduler::SchedulerCommand,
        settings::{Reminder, ReminderType},
    },
};
use chrono::{Datelike, NaiveDate};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};
use tauri_winrt_notification::{Duration, Progress, Scenario, Sound, Toast};
use tokio::sync::mpsc;

const SNOOZE_ACTION: &str = "snooze";
const DISMISS_ACTION: &str = "dismiss";
const COUNTDOWN_TAG: &str = "timekeeper-countdown";
static BACKGROUND_EPOCH: AtomicU64 = AtomicU64::new(0);
static COUNTDOWN_GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn show_reminder(
    reminder: Reminder,
    countdown_seconds: u64,
    sender: mpsc::UnboundedSender<SchedulerCommand>,
) -> AppResult<()> {
    aumid::register_aumid()?;
    let body = reminder_body(&reminder, countdown_seconds);
    let mut progress = (countdown_seconds > 0).then(|| Progress {
        tag: format!("timekeeper-{}", reminder.id),
        title: "动态倒计时".to_string(),
        status: "距离正式提醒时间".to_string(),
        value: 1.0,
        value_string: format!("{countdown_seconds} 秒"),
    });

    let mut toast = Toast::new(aumid::APP_ID)
        .title(&reminder.title)
        .text1(&body)
        .text2(&format!("「{}」", reminder.title))
        .duration(Duration::Long)
        .scenario(Scenario::Reminder)
        .sound(Some(Sound::Reminder))
        .add_button("稍后提醒", SNOOZE_ACTION)
        .add_button("确认收到", DISMISS_ACTION);
    let cancelled = Arc::new(AtomicBool::new(false));

    if let Some(progress) = &progress {
        toast = toast.progress(progress);
    }

    let activated_cancelled = cancelled.clone();
    let dismissed_cancelled = cancelled.clone();
    toast
        .on_activated(move |action| {
            activated_cancelled.store(true, Ordering::Relaxed);
            match action.as_deref() {
                Some(SNOOZE_ACTION) => {
                    let _ = sender.send(SchedulerCommand::Snooze(reminder.clone()));
                }
                Some(DISMISS_ACTION) => {
                    let _ = sender.send(SchedulerCommand::Complete(reminder.clone()));
                }
                _ => {}
            }
            Ok(())
        })
        .on_dismissed(move |_| {
            dismissed_cancelled.store(true, Ordering::Relaxed);
            Ok(())
        })
        .show()?;

    if let Some(mut progress) = progress.take() {
        let epoch = BACKGROUND_EPOCH.load(Ordering::Relaxed);
        tauri::async_runtime::spawn(async move {
            for remaining in (0..countdown_seconds).rev() {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                if BACKGROUND_EPOCH.load(Ordering::Relaxed) != epoch {
                    return;
                }
                if cancelled.load(Ordering::Relaxed) {
                    return;
                }
                progress.value = remaining as f32 / countdown_seconds as f32;
                progress.value_string = format!("{remaining} 秒");
                if remaining == 0 {
                    progress.status = "已到提醒时间".to_string();
                }
                let _ = Toast::new(aumid::APP_ID).set_progress(&progress);
            }
        });
    }

    Ok(())
}

pub fn show_snoozed_reminder(
    reminder: Reminder,
    sender: mpsc::UnboundedSender<SchedulerCommand>,
) -> AppResult<()> {
    aumid::register_aumid()?;
    Toast::new(aumid::APP_ID)
        .title(&reminder.title)
        .text1("稍后提醒时间已到，请准备处理：")
        .text2(&format!("「{}」", reminder.title))
        .duration(Duration::Long)
        .scenario(Scenario::Reminder)
        .sound(Some(Sound::Reminder))
        .add_button("稍后提醒", SNOOZE_ACTION)
        .add_button("确认收到", DISMISS_ACTION)
        .on_activated(move |action| {
            match action.as_deref() {
                Some(SNOOZE_ACTION) => {
                    let _ = sender.send(SchedulerCommand::Snooze(reminder.clone()));
                }
                Some(DISMISS_ACTION) => {
                    let _ = sender.send(SchedulerCommand::Complete(reminder.clone()));
                }
                _ => {}
            }
            Ok(())
        })
        .show()?;
    Ok(())
}

fn reminder_target_label(reminder: &Reminder) -> String {
    if reminder.reminder_type == ReminderType::Daily {
        return reminder.time.clone();
    }

    let date = reminder
        .date
        .as_deref()
        .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
        .map(|value| format!("{}月{}日", value.month(), value.day()))
        .or_else(|| reminder.date.clone())
        .unwrap_or_else(|| "今天".to_string());

    if reminder.time.trim().is_empty() {
        date
    } else {
        format!("{} {}", date, reminder.time)
    }
}

fn reminder_body(reminder: &Reminder, countdown_seconds: u64) -> String {
    let target = reminder_target_label(reminder);
    if countdown_seconds > 0 {
        format!(
            "将在 {} 秒后到达 {}，请准备处理：",
            countdown_seconds, target
        )
    } else {
        format!("现在是 {}，请准备处理：", target)
    }
}

pub fn show_countdown(total_seconds: u64) -> AppResult<()> {
    aumid::register_aumid()?;
    let total_seconds = total_seconds.clamp(1, 86_400);
    let generation = COUNTDOWN_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let epoch = BACKGROUND_EPOCH.load(Ordering::Relaxed);
    let cancelled = Arc::new(AtomicBool::new(false));
    let dismissed_cancelled = cancelled.clone();
    let mut progress = Progress {
        tag: COUNTDOWN_TAG.to_string(),
        title: "倒计时".to_string(),
        status: "剩余时间".to_string(),
        value: 1.0,
        value_string: format_duration(total_seconds),
    };

    Toast::new(aumid::APP_ID)
        .title("TimeKeeper 倒计时")
        .text1("倒计时已开始")
        .text2(&format!("剩余 {}", format_duration(total_seconds)))
        .progress(&progress)
        .duration(Duration::Long)
        .scenario(Scenario::Reminder)
        .sound(None)
        .on_dismissed(move |_| {
            dismissed_cancelled.store(true, Ordering::Relaxed);
            Ok(())
        })
        .show()?;

    tauri::async_runtime::spawn(async move {
        for remaining in (0..total_seconds).rev() {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if BACKGROUND_EPOCH.load(Ordering::Relaxed) != epoch
                || COUNTDOWN_GENERATION.load(Ordering::Relaxed) != generation
                || cancelled.load(Ordering::Relaxed)
            {
                return;
            }
            progress.value = remaining as f32 / total_seconds as f32;
            progress.value_string = format_duration(remaining);
            progress.status = if remaining == 0 {
                "倒计时结束".to_string()
            } else {
                "剩余时间".to_string()
            };
            let _ = Toast::new(aumid::APP_ID).set_progress(&progress);
        }

        let _ = show_countdown_finished_with_tag(Some(COUNTDOWN_TAG));
    });

    Ok(())
}

pub fn show_countdown_finished() -> AppResult<()> {
    show_countdown_finished_with_tag(None)
}

fn show_countdown_finished_with_tag(tag: Option<&str>) -> AppResult<()> {
    aumid::register_aumid()?;
    let mut toast = Toast::new(aumid::APP_ID)
        .title("TimeKeeper 倒计时")
        .text1("倒计时结束")
        .duration(Duration::Long)
        .scenario(Scenario::Reminder)
        .sound(Some(Sound::Reminder));
    if let Some(tag) = tag {
        let completed = Progress {
            tag: tag.to_string(),
            title: "倒计时".to_string(),
            status: "倒计时结束".to_string(),
            value: 0.0,
            value_string: "00:00".to_string(),
        };
        toast = toast.progress(&completed);
    }
    toast.show()?;
    Ok(())
}

pub fn cancel_background_tasks() {
    BACKGROUND_EPOCH.fetch_add(1, Ordering::Relaxed);
    COUNTDOWN_GENERATION.fetch_add(1, Ordering::Relaxed);
}

fn format_duration(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::reminder_body;
    use crate::services::settings::{Reminder, ReminderType};

    fn reminder(reminder_type: ReminderType, time: &str, date: Option<&str>) -> Reminder {
        Reminder {
            id: "test-reminder".to_string(),
            title: "测试事项".to_string(),
            time: time.to_string(),
            enabled: true,
            weekdays: vec![1, 2, 3, 4, 5, 6, 7],
            sort_order: 0,
            reminder_type,
            date: date.map(str::to_string),
        }
    }

    #[test]
    fn daily_reminder_body_uses_time_only() {
        let reminder = reminder(ReminderType::Daily, "09:30", None);
        assert_eq!(reminder_body(&reminder, 0), "现在是 09:30，请准备处理：");
    }

    #[test]
    fn dated_reminder_body_includes_month_day_and_time() {
        let reminder = reminder(ReminderType::Date, "09:30", Some("2026-07-15"));
        assert_eq!(
            reminder_body(&reminder, 0),
            "现在是 7月15日 09:30，请准备处理："
        );
    }

    #[test]
    fn dated_reminder_without_time_includes_month_and_day() {
        let reminder = reminder(ReminderType::Date, "", Some("2026-07-15"));
        assert_eq!(reminder_body(&reminder, 0), "现在是 7月15日，请准备处理：");
    }

    #[test]
    fn dated_early_notification_includes_month_day_and_time() {
        let reminder = reminder(ReminderType::Date, "09:30", Some("2026-07-15"));
        assert_eq!(
            reminder_body(&reminder, 10),
            "将在 10 秒后到达 7月15日 09:30，请准备处理："
        );
    }
}
