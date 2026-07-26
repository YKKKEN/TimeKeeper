export interface AppSettings {
  reminders: Reminder[];
  history: HistoryRecord[];
  snoozeMinutes: number;
  notificationLeadSeconds: number;
  autostartEnabled: boolean;
  exePath: string;
  appDataDir: string;
}

export type HistoryEvent = "triggered" | "snoozed" | "completed";

export interface HistoryRecord {
  id: string;
  reminderId: string;
  reminderType: ReminderType;
  title: string;
  event: HistoryEvent;
  occurredAt: number;
}

export interface Reminder {
  id: string;
  reminderType: ReminderType;
  title: string;
  time: string;
  date?: string | null;
  enabled: boolean;
  weekdays: number[];
  sortOrder: number;
}

export type ReminderType = "daily" | "date";

export interface ReminderDraft {
  title: string;
  time: string;
  reminderType: ReminderType;
  date?: string | null;
}

export interface ReminderUpdate extends ReminderDraft {
  id: string;
  enabled: boolean;
  weekdays?: number[];
}

export interface CleanupResult {
  exePath: string;
  appDataDir: string;
}
