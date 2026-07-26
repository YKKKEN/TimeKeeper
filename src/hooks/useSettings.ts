import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  addReminder,
  cleanupAppData,
  deleteReminder,
  getSettings,
  openClockWindow,
  reorderReminders,
  setSnoozeMinutes,
  setNotificationLeadSeconds,
  startCountdown,
  startWindowCountdown,
  setAutostart,
  updateReminder,
} from "@/lib/api/settings";
import type { ReminderDraft, ReminderUpdate } from "@/types/settings";

const SETTINGS_QUERY_KEY = ["settings"];

export function useSettings() {
  const queryClient = useQueryClient();

  const settingsQuery = useQuery({
    queryKey: SETTINGS_QUERY_KEY,
    queryFn: getSettings,
  });

  const addReminderMutation = useMutation({
    mutationFn: (draft: ReminderDraft) => addReminder(draft),
    onSuccess: (settings) => queryClient.setQueryData(SETTINGS_QUERY_KEY, settings),
  });

  const updateReminderMutation = useMutation({
    mutationFn: (reminder: ReminderUpdate) => updateReminder(reminder),
    onSuccess: (settings) => queryClient.setQueryData(SETTINGS_QUERY_KEY, settings),
  });

  const deleteReminderMutation = useMutation({
    mutationFn: deleteReminder,
    onSuccess: (settings) => queryClient.setQueryData(SETTINGS_QUERY_KEY, settings),
  });

  const reorderRemindersMutation = useMutation({
    mutationFn: reorderReminders,
    onMutate: async (ids) => {
      await queryClient.cancelQueries({ queryKey: SETTINGS_QUERY_KEY });
      const previous = queryClient.getQueryData<any>(SETTINGS_QUERY_KEY);
      if (previous?.reminders) {
        const order = new Map(ids.map((id, index) => [id, index]));
        queryClient.setQueryData(SETTINGS_QUERY_KEY, {
          ...previous,
          reminders: [...previous.reminders].sort(
            (a, b) => (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0),
          ),
        });
      }
      return { previous };
    },
    onError: (_error, _ids, context) => {
      if (context?.previous) {
        queryClient.setQueryData(SETTINGS_QUERY_KEY, context.previous);
      }
    },
    onSuccess: (settings) => queryClient.setQueryData(SETTINGS_QUERY_KEY, settings),
  });

  const snoozeMinutesMutation = useMutation({
    mutationFn: setSnoozeMinutes,
    onSuccess: (settings) => queryClient.setQueryData(SETTINGS_QUERY_KEY, settings),
  });

  const notificationLeadSecondsMutation = useMutation({
    mutationFn: setNotificationLeadSeconds,
    onSuccess: (settings) => queryClient.setQueryData(SETTINGS_QUERY_KEY, settings),
  });

  const startCountdownMutation = useMutation({
    mutationFn: startCountdown,
  });

  const startWindowCountdownMutation = useMutation({
    mutationFn: startWindowCountdown,
  });

  const openClockMutation = useMutation({
    mutationFn: openClockWindow,
  });

  const autostartMutation = useMutation({
    mutationFn: setAutostart,
    onSuccess: (settings) => queryClient.setQueryData(SETTINGS_QUERY_KEY, settings),
  });

  const cleanupMutation = useMutation({
    mutationFn: cleanupAppData,
  });

  return {
    settingsQuery,
    addReminderMutation,
    updateReminderMutation,
    deleteReminderMutation,
    reorderRemindersMutation,
    snoozeMinutesMutation,
    notificationLeadSecondsMutation,
    startCountdownMutation,
    startWindowCountdownMutation,
    openClockMutation,
    autostartMutation,
    cleanupMutation,
  };
}
