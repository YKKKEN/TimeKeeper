import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  CleanupResult,
  ReminderDraft,
  ReminderUpdate,
} from "@/types/settings";

export function getSettings() {
  return invoke<AppSettings>("get_settings");
}

export function addReminder(draft: ReminderDraft) {
  return invoke<AppSettings>("add_reminder", { draft });
}

export function updateReminder(reminder: ReminderUpdate) {
  return invoke<AppSettings>("update_reminder", { reminder });
}

export function deleteReminder(id: string) {
  return invoke<AppSettings>("delete_reminder", { id });
}

export function reorderReminders(ids: string[]) {
  return invoke<AppSettings>("reorder_reminders", { ids });
}

export function setSnoozeMinutes(minutes: number) {
  return invoke<AppSettings>("set_snooze_minutes", { minutes });
}

export function setNotificationLeadSeconds(seconds: number) {
  return invoke<AppSettings>("set_notification_lead_seconds", { seconds });
}

export function startCountdown(seconds: number) {
  return invoke<void>("start_countdown", { seconds });
}

export type ClockTheme = "light" | "dark";

export function startWindowCountdown({
  seconds,
  theme,
}: {
  seconds: number;
  theme: ClockTheme;
}) {
  return invoke<void>("start_window_countdown", { seconds, theme });
}

export function openClockWindow(theme: ClockTheme) {
  return invoke<void>("open_clock_window", { theme });
}

export function setAutostart(enabled: boolean) {
  return invoke<AppSettings>("set_autostart", { enabled });
}

export function cleanupAppData() {
  return invoke<CleanupResult>("cleanup_app_data");
}

export function showSettingsWindow() {
  return invoke<void>("show_settings_window");
}
