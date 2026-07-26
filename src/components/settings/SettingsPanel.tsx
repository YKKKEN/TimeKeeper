import {
  DndContext,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  type DragEndEvent,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import {
  SortableContext,
  arrayMove,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { listen } from "@tauri-apps/api/event";
import {
  AlarmClock,
  ArrowLeft,
  BellRing,
  BellPlus,
  Clock,
  GripVertical,
  History,
  Plus,
  Rocket,
  Settings,
  Timer,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useState, type CSSProperties } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { ModeToggle } from "@/components/mode-toggle";
import { cn } from "@/lib/utils";
import { useSettings } from "@/hooks/useSettings";
import type {
  HistoryEvent,
  HistoryRecord,
  Reminder,
  ReminderType,
} from "@/types/settings";

type View = "reminders" | "settings";
type ActiveMenu = ReminderType | "history" | "tools";

const TIME_RE = /^([01]\d|2[0-3]):[0-5]\d$/;
const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;
const REMINDER_TYPES: Array<{ value: ReminderType; label: string }> = [
  { value: "daily", label: "日常提醒" },
  { value: "date", label: "日期提醒" },
];
const MAIN_MENUS: Array<{ value: ActiveMenu; label: string }> = [
  ...REMINDER_TYPES,
  { value: "history", label: "历史记录" },
  { value: "tools", label: "其他功能" },
];
const WEEKDAYS = [
  { value: 7, label: "周日", title: "星期日" },
  { value: 1, label: "周一", title: "星期一" },
  { value: 2, label: "周二", title: "星期二" },
  { value: 3, label: "周三", title: "星期三" },
  { value: 4, label: "周四", title: "星期四" },
  { value: 5, label: "周五", title: "星期五" },
  { value: 6, label: "周六", title: "星期六" },
];
const SNOOZE_OPTIONS = [5, 10, 20, 30];

export function SettingsPanel() {
  const {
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
  } = useSettings();
  const refetchSettings = settingsQuery.refetch;
  const [view, setView] = useState<View>("reminders");
  const [activeMenu, setActiveMenu] = useState<ActiveMenu>("daily");
  const [addOpen, setAddOpen] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const now = useNow();
  const sensors = useSensors(
    useSensor(PointerSensor, {
      activationConstraint: {
        distance: 6,
      },
    }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  );

  const settings = settingsQuery.data;
  const reminders = useMemo(
    () => [...(settings?.reminders ?? [])].sort((a, b) => a.sortOrder - b.sortOrder),
    [settings?.reminders],
  );
  const visibleReminders = useMemo(
    () =>
      activeMenu === "tools" || activeMenu === "history"
        ? []
        : reminders.filter((item) => item.reminderType === activeMenu),
    [activeMenu, reminders],
  );

  const busy =
    addReminderMutation.isPending ||
    updateReminderMutation.isPending ||
    deleteReminderMutation.isPending ||
    reorderRemindersMutation.isPending ||
    snoozeMinutesMutation.isPending ||
    notificationLeadSecondsMutation.isPending ||
    startCountdownMutation.isPending ||
    startWindowCountdownMutation.isPending ||
    openClockMutation.isPending ||
    autostartMutation.isPending ||
    cleanupMutation.isPending;

  const nextReminder = useMemo(() => findNextReminder(reminders, now), [now, reminders]);

  useEffect(() => {
    let unlistenSettings: (() => void) | null = null;
    let unlistenMain: (() => void) | null = null;
    let unlistenChanged: (() => void) | null = null;
    let disposed = false;

    void listen("timekeeper-open-settings", () => {
      setView("settings");
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlistenSettings = unlisten;
    }).catch((error) => {
      console.error("无法监听设置窗口事件", error);
    });

    void listen("timekeeper-open-main", () => {
      setView("reminders");
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlistenMain = unlisten;
    }).catch((error) => {
      console.error("无法监听主窗口事件", error);
    });

    void listen("timekeeper-settings-changed", () => {
      void refetchSettings();
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlistenChanged = unlisten;
    }).catch((error) => {
      console.error("无法监听提醒数据变化", error);
    });

    return () => {
      disposed = true;
      unlistenSettings?.();
      unlistenMain?.();
      unlistenChanged?.();
    };
  }, [refetchSettings]);

  async function handleDragEnd(event: DragEndEvent) {
    const { active, over } = event;
    if (!over || active.id === over.id) return;
    const visibleIds = visibleReminders.map((item) => item.id);
    const visibleFrom = visibleIds.indexOf(String(active.id));
    const visibleTo = visibleIds.indexOf(String(over.id));
    if (visibleFrom < 0 || visibleTo < 0) return;
    const reorderedVisible = arrayMove(visibleIds, visibleFrom, visibleTo);
    const ids = reminders.map((item) => item.id);
    const from = ids.indexOf(String(active.id));
    const to = ids.indexOf(String(over.id));
    if (from < 0 || to < 0) return;
    let visibleIndex = 0;
    const nextIds = ids.map((id) => {
      if (!visibleIds.includes(id)) return id;
      const next = reorderedVisible[visibleIndex];
      visibleIndex += 1;
      return next;
    });
    await reorderRemindersMutation.mutateAsync(nextIds);
  }

  async function handleCleanup() {
    setMessage(null);
    if (!window.confirm("将删除 TimeKeeper 的配置和缓存，并关闭开机自启。继续吗？")) {
      return;
    }
    const result = await cleanupMutation.mutateAsync();
    setMessage(`程序数据已清理，请手动删除位于 ${result.exePath} 的本程序文件以完成卸载。`);
  }

  return (
    <main className="flex min-h-screen flex-col bg-background text-foreground">
      <header className="flex h-16 shrink-0 items-center border-b border-border bg-background">
        <div className="flex w-full items-center gap-4 px-6">
          <div className="flex min-w-0 items-center gap-3">
            {view === "settings" ? (
              <Button variant="outline" size="icon" onClick={() => setView("reminders")}>
                <ArrowLeft className="h-4 w-4" />
              </Button>
            ) : null}
            <div className="min-w-0">
              <div className="flex min-w-0 items-center gap-3">
                <h1 className="shrink-0 text-lg font-semibold tracking-normal">
                  {view === "settings" ? "设置" : "TimeKeeper"}
                </h1>
                {view === "reminders" && (
                  <MenuSwitch value={activeMenu} onChange={setActiveMenu} />
                )}
              </div>
            </div>
          </div>

          <div className="ml-auto flex min-w-0 items-center gap-2">
            <ModeToggle />
            <Button
              variant="ghost"
              size="icon"
              onClick={() => setView("settings")}
              title="设置"
              className="hover:bg-black/5 dark:hover:bg-white/5"
            >
              <Settings className="h-4 w-4" />
            </Button>
            {view === "reminders" &&
              (activeMenu === "daily" || activeMenu === "date") && (
              <Button
                onClick={() => setAddOpen(true)}
                size="icon"
                className="ml-1 h-8 w-8 rounded-full bg-orange-100 text-orange-600 shadow-sm hover:bg-orange-200 dark:bg-orange-500 dark:text-white dark:shadow-lg dark:shadow-orange-500/30 dark:hover:bg-orange-600"
                title="添加提醒"
              >
                <Plus className="h-5 w-5" />
              </Button>
            )}
          </div>
        </div>
      </header>

      <section className="flex-1 overflow-y-auto px-6 py-5">
        {settingsQuery.isLoading ? (
          <SkeletonList />
        ) : view === "settings" ? (
          <SettingsView
            autostartEnabled={Boolean(settings?.autostartEnabled)}
            snoozeMinutes={settings?.snoozeMinutes ?? 10}
            notificationLeadSeconds={settings?.notificationLeadSeconds ?? 10}
            appDataDir={settings?.appDataDir ?? ""}
            exePath={settings?.exePath ?? ""}
            message={message}
            busy={busy}
            onSnoozeMinutesChange={async (minutes) => {
              setMessage(null);
              const next = await snoozeMinutesMutation.mutateAsync(minutes);
              setMessage(`稍后提醒间隔已设置为 ${next.snoozeMinutes} 分钟`);
            }}
            onNotificationLeadSecondsChange={async (seconds) => {
              setMessage(null);
              const next = await notificationLeadSecondsMutation.mutateAsync(seconds);
              setMessage(`通知将提前 ${next.notificationLeadSeconds} 秒弹出`);
            }}
            onAutostartChange={async (checked) => {
              setMessage(null);
              const next = await autostartMutation.mutateAsync(checked);
              setMessage(next.autostartEnabled ? "开机自启已开启" : "开机自启已关闭");
            }}
            onCleanup={handleCleanup}
          />
        ) : activeMenu === "history" ? (
          <HistoryTable records={settings?.history ?? []} />
        ) : activeMenu === "tools" ? (
          <div className="w-full space-y-4">
            <CountdownTool
              busy={busy}
              onStartNotification={async (seconds) => {
                await startCountdownMutation.mutateAsync(seconds);
              }}
              onStartWindow={async (seconds) => {
                const theme = document.documentElement.classList.contains("dark")
                  ? "dark"
                  : "light";
                await startWindowCountdownMutation.mutateAsync({ seconds, theme });
              }}
              onOpenClock={async () => {
                const theme = document.documentElement.classList.contains("dark")
                  ? "dark"
                  : "light";
                await openClockMutation.mutateAsync(theme);
              }}
            />
          </div>
        ) : (
          <div className="w-full space-y-4">
            <div className="flex h-14 items-center gap-3 rounded-lg border border-border bg-card px-4 shadow-sm">
              <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md bg-blue-500/10 text-blue-500">
                <AlarmClock className="h-4 w-4" />
              </div>
              <div className="flex min-w-0 flex-1 items-center gap-2">
                <span className="shrink-0 text-sm font-medium">下一次提醒</span>
                <span className="min-w-0 truncate text-sm text-muted-foreground">
                  {nextReminder
                    ? `${nextReminder.reminder.title} · ${formatNextReminderTime(nextReminder)}`
                    : "暂无启用的提醒"}
                </span>
              </div>
              <div className="shrink-0 rounded-md bg-muted px-2 py-1 text-xs text-muted-foreground">
                {visibleReminders.length} 项
              </div>
            </div>

            {visibleReminders.length === 0 ? (
              <EmptyState onCreate={() => setAddOpen(true)} />
            ) : (
              <DndContext
                sensors={sensors}
                collisionDetection={closestCenter}
                onDragEnd={handleDragEnd}
              >
                <SortableContext
                  items={visibleReminders.map((item) => item.id)}
                  strategy={verticalListSortingStrategy}
                >
                  <div className="space-y-3">
                    {visibleReminders.map((reminder) => (
                      <SortableReminderCard
                        key={reminder.id}
                        reminder={reminder}
                        busy={busy}
                        onUpdate={(next) => updateReminderMutation.mutateAsync(next)}
                        onDelete={() => deleteReminderMutation.mutateAsync(reminder.id)}
                      />
                    ))}
                  </div>
                </SortableContext>
              </DndContext>
            )}
          </div>
        )}
      </section>

      {addOpen && (
        <ReminderModal
          onClose={() => setAddOpen(false)}
          reminderType={activeMenu === "date" ? "date" : "daily"}
          onSubmit={async (draft) => {
            await addReminderMutation.mutateAsync(draft);
            setAddOpen(false);
          }}
        />
      )}
    </main>
  );
}

function MenuSwitch({
  value,
  onChange,
}: {
  value: ActiveMenu;
  onChange: (value: ActiveMenu) => void;
}) {
  const activeIndex = Math.max(
    0,
    MAIN_MENUS.findIndex((item) => item.value === value),
  );

  return (
    <div className="relative grid h-9 w-[340px] translate-y-0.5 grid-cols-4 rounded-xl bg-muted p-1">
      <div
        className="absolute left-1 top-1 h-7 rounded-md bg-background shadow-sm transition-transform duration-300 ease-out"
        style={{
          width: "calc((100% - 0.5rem) / 4)",
          transform: `translateX(${activeIndex * 100}%)`,
        }}
      />
      {MAIN_MENUS.map((item) => {
        const active = value === item.value;
        return (
          <button
            key={item.value}
            type="button"
            onClick={() => onChange(item.value)}
            className={cn(
              "relative z-10 h-7 rounded-md px-2 text-xs font-medium transition-colors duration-200",
              active
                ? "text-foreground"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            {item.label}
          </button>
        );
      })}
    </div>
  );
}

function SortableReminderCard({
  reminder,
  busy,
  onUpdate,
  onDelete,
}: {
  reminder: Reminder;
  busy: boolean;
  onUpdate: (reminder: {
    id: string;
    reminderType: ReminderType;
    title: string;
    time: string;
    date?: string | null;
    enabled: boolean;
    weekdays?: number[];
  }) => Promise<unknown>;
  onDelete: () => Promise<unknown>;
}) {
  const {
    setNodeRef,
    attributes,
    listeners,
    transform,
    transition,
    isDragging,
  } = useSortable({ id: reminder.id });

  const style: CSSProperties = {
    transform: CSS.Transform.toString(transform),
    transition,
  };

  return (
    <div ref={setNodeRef} style={style}>
      <ReminderCard
        reminder={reminder}
        busy={busy}
        dragging={isDragging}
        dragHandleProps={{ attributes, listeners }}
        onUpdate={onUpdate}
        onDelete={onDelete}
      />
    </div>
  );
}

function ReminderCard({
  reminder,
  busy,
  dragging,
  dragHandleProps,
  onUpdate,
  onDelete,
}: {
  reminder: Reminder;
  busy: boolean;
  dragging: boolean;
  dragHandleProps: {
    attributes: ReturnType<typeof useSortable>["attributes"];
    listeners: ReturnType<typeof useSortable>["listeners"];
  };
  onUpdate: (reminder: {
    id: string;
    reminderType: ReminderType;
    title: string;
    time: string;
    date?: string | null;
    enabled: boolean;
    weekdays?: number[];
  }) => Promise<unknown>;
  onDelete: () => Promise<unknown>;
}) {
  const [title, setTitle] = useState(reminder.title);
  const [time, setTime] = useState(reminder.time);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setTitle(reminder.title);
    setTime(reminder.time);
  }, [reminder.title, reminder.time]);

  async function save(nextEnabled = reminder.enabled, nextTime = time) {
    const normalized = normalizeTimeInput(nextTime);
    if (!normalized && nextTime.trim()) {
      setTime("");
      setError(null);
      await onUpdate({
        id: reminder.id,
        reminderType: reminder.reminderType,
        title: title.trim() || "时间提醒",
        time: "",
        date: reminder.date,
        enabled: false,
        weekdays: reminder.weekdays,
      });
      return;
    }

    const finalTime = normalized ?? "";
    if (finalTime) {
      setTime(finalTime);
    }
    setError(null);
    await onUpdate({
      id: reminder.id,
      reminderType: reminder.reminderType,
      title: title.trim() || "时间提醒",
      time: finalTime,
      date: reminder.date,
      enabled:
        nextEnabled &&
        (Boolean(finalTime) || reminder.reminderType === "date"),
      weekdays: reminder.weekdays,
    });
  }

  async function toggleWeekday(value: number) {
    const nextWeekdays = reminder.weekdays.includes(value)
      ? reminder.weekdays.filter((day) => day !== value)
      : [...reminder.weekdays, value].sort((a, b) => a - b);

    await onUpdate({
      id: reminder.id,
      reminderType: reminder.reminderType,
      title: title.trim() || "时间提醒",
      time,
      date: reminder.date,
      enabled: reminder.enabled && nextWeekdays.length > 0,
      weekdays: nextWeekdays,
    });
  }

  async function saveDate(nextDate: string) {
    const normalized = normalizeDateInput(nextDate);
    if (!normalized) {
      await onUpdate({
        id: reminder.id,
        reminderType: reminder.reminderType,
        title: title.trim() || "时间提醒",
        time,
        date: null,
        enabled: false,
        weekdays: reminder.weekdays,
      });
      return;
    }

    await onUpdate({
      id: reminder.id,
      reminderType: reminder.reminderType,
      title: title.trim() || "时间提醒",
      time,
      date: normalized,
      enabled:
        reminder.enabled &&
        (Boolean(normalizeTimeInput(time)) || !time.trim()),
      weekdays: reminder.weekdays,
    });
  }

  return (
    <article
      className={cn(
        "group relative overflow-hidden rounded-xl border border-border bg-card p-4 text-card-foreground shadow-sm transition-all duration-200",
        "hover:border-blue-500/50 hover:shadow-md",
        dragging && "scale-[1.01] border-blue-500 opacity-80 shadow-lg",
        reminder.enabled
          ? "shadow-blue-500/5"
          : "opacity-70 grayscale-[0.2]",
      )}
    >
      <div className="absolute inset-y-0 left-0 w-1 bg-blue-500/70 opacity-0 transition-opacity group-hover:opacity-100" />
      <button
        type="button"
        className="absolute left-2 top-1/2 z-10 flex -translate-y-1/2 cursor-grab items-center justify-center rounded-md p-1.5 text-muted-foreground/60 hover:bg-muted hover:text-muted-foreground active:cursor-grabbing"
        title="拖动排序"
        {...dragHandleProps.attributes}
        {...dragHandleProps.listeners}
      >
        <GripVertical className="h-4 w-4" />
      </button>

      <div className="flex flex-col gap-4 pl-8 sm:flex-row sm:items-center">
        <div
          className={cn(
            "grid min-w-0 flex-1 gap-3",
            reminder.reminderType === "daily"
              ? "grid-cols-1 sm:grid-cols-[1fr_140px]"
              : "grid-cols-2",
          )}
        >
          <div className={cn(reminder.reminderType === "date" && "col-span-2")}>
            <Label htmlFor={`title-${reminder.id}`} className="text-xs text-muted-foreground">
              名称
            </Label>
            <Input
              id={`title-${reminder.id}`}
              value={title}
              onChange={(event) => setTitle(event.target.value)}
              onBlur={() => void save()}
              disabled={busy}
              className="mt-1"
            />
          </div>
          {reminder.reminderType === "date" && (
            <div className="min-w-0">
              <Label htmlFor={`date-${reminder.id}`} className="text-xs text-muted-foreground">
                日期
              </Label>
              <Input
                id={`date-${reminder.id}`}
                type="date"
                value={reminder.date ?? ""}
                disabled={busy}
                onChange={(event) => void saveDate(event.target.value)}
                className="mt-1 min-w-0"
              />
            </div>
          )}
          <div>
            <Label htmlFor={`time-${reminder.id}`} className="text-xs text-muted-foreground">
              时间
            </Label>
            <Input
              id={`time-${reminder.id}`}
              value={time}
              maxLength={5}
              onChange={(event) => setTime(event.target.value)}
              onBlur={() => void save(reminder.enabled, time)}
              disabled={busy}
              className="mt-1 font-mono"
            />
          </div>
        </div>

        <div className="flex items-center gap-2 sm:self-end sm:pb-0.5">
          <Switch
            checked={reminder.enabled}
            disabled={busy}
            onCheckedChange={(checked) => void save(checked)}
            aria-label="启用提醒"
          />
          <Button
            variant="ghost"
            size="icon"
            disabled={busy}
            onClick={() => void onDelete()}
            title="删除提醒"
          >
            <Trash2 className="h-4 w-4" />
          </Button>
        </div>
      </div>
      {error && (
        <p className="mt-3 pl-8 text-xs text-rose-500 dark:text-red-400">{error}</p>
      )}
      {reminder.reminderType === "daily" && (
        <div className="mt-4 grid grid-cols-7 gap-2 pb-1.5 pl-8 sm:pr-24">
          {WEEKDAYS.map((day) => (
            <button
              key={day.value}
              type="button"
              title={day.title}
              disabled={busy}
              onClick={() => void toggleWeekday(day.value)}
              className={cn(
                "flex h-8 min-w-0 items-center justify-center rounded-md px-0.5 text-[11px] font-semibold transition-all disabled:cursor-not-allowed disabled:opacity-60 sm:px-1 sm:text-xs",
                reminder.weekdays.includes(day.value)
                  ? "bg-blue-100 text-blue-700 dark:bg-blue-500 dark:text-white"
                  : "bg-muted text-muted-foreground hover:bg-muted/80",
              )}
            >
              {day.label}
            </button>
          ))}
        </div>
      )}
    </article>
  );
}

function CountdownTool({
  busy,
  onStartNotification,
  onStartWindow,
  onOpenClock,
}: {
  busy: boolean;
  onStartNotification: (seconds: number) => Promise<unknown>;
  onStartWindow: (seconds: number) => Promise<unknown>;
  onOpenClock: () => Promise<unknown>;
}) {
  const [hours, setHours] = useState("0");
  const [minutes, setMinutes] = useState("5");
  const [seconds, setSeconds] = useState("0");
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const totalSeconds =
    parseCountdownPart(hours) * 3600 +
    parseCountdownPart(minutes) * 60 +
    parseCountdownPart(seconds);

  function updatePart(setter: (value: string) => void, value: string) {
    setter(value.replace(/\D/g, "").slice(0, 2));
  }

  async function start(mode: "notification" | "window") {
    const total = Math.min(totalSeconds, 86_400);
    if (total <= 0) {
      setMessage(null);
      setError("请输入大于 0 秒的倒计时时长");
      return;
    }

    setError(null);
    if (mode === "notification") {
      await onStartNotification(total);
      setMessage(`通知倒计时已开始：${formatCountdownDuration(total)}`);
    } else {
      await onStartWindow(total);
      setMessage(`窗口倒计时已打开：${formatCountdownDuration(total)}`);
    }
  }

  return (
    <>
      <section className="rounded-xl border border-border bg-card p-5 shadow-sm">
        <div className="flex flex-col gap-5">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-blue-500/10 text-blue-500">
              <Timer className="h-4 w-4" />
            </div>
            <div className="min-w-0">
              <h2 className="text-base font-semibold">倒计时</h2>
              <p className="mt-1 text-sm text-muted-foreground">
                使用 Windows 通知，或打开独立数字窗口进行倒计时。
              </p>
            </div>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div>
              <Label htmlFor="countdown-hours" className="text-xs text-muted-foreground">
                小时
              </Label>
              <Input
                id="countdown-hours"
                value={hours}
                inputMode="numeric"
                disabled={busy}
                onChange={(event) => updatePart(setHours, event.target.value)}
                className="mt-1 h-10 font-mono text-base"
              />
            </div>
            <div>
              <Label htmlFor="countdown-minutes" className="text-xs text-muted-foreground">
                分钟
              </Label>
              <Input
                id="countdown-minutes"
                value={minutes}
                inputMode="numeric"
                disabled={busy}
                onChange={(event) => updatePart(setMinutes, event.target.value)}
                className="mt-1 h-10 font-mono text-base"
              />
            </div>
            <div>
              <Label htmlFor="countdown-seconds" className="text-xs text-muted-foreground">
                秒钟
              </Label>
              <Input
                id="countdown-seconds"
                value={seconds}
                inputMode="numeric"
                disabled={busy}
                onChange={(event) => updatePart(setSeconds, event.target.value)}
                className="mt-1 h-10 font-mono text-base"
              />
            </div>
          </div>

          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div className="min-w-0 text-sm">
              {error ? (
                <span className="text-rose-500 dark:text-red-400">{error}</span>
              ) : (
                <span className="text-muted-foreground">
                  当前时长 {formatCountdownDuration(Math.min(totalSeconds, 86_400))}
                </span>
              )}
              {message && <p className="mt-1 text-blue-600 dark:text-blue-300">{message}</p>}
            </div>
            <div className="grid shrink-0 grid-cols-2 gap-2">
              <Button
                onClick={() => void start("notification")}
                disabled={busy}
                className="whitespace-nowrap"
              >
                <BellRing className="h-4 w-4" />
                通知倒计时
              </Button>
              <Button
                onClick={() => void start("window")}
                disabled={busy}
                className="whitespace-nowrap"
              >
                <Clock className="h-4 w-4" />
                窗口倒计时
              </Button>
            </div>
          </div>
        </div>
      </section>

      <section className="rounded-xl border border-border bg-card p-5 shadow-sm">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-blue-500/10 text-blue-500">
            <Clock className="h-4 w-4" />
          </div>
          <div className="min-w-0 flex-1">
            <h2 className="text-base font-semibold">时钟</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              打开一个独立窗口显示当前时间。
            </p>
          </div>
          <Button onClick={() => void onOpenClock()} disabled={busy} className="shrink-0">
            <Clock className="h-4 w-4" />
            打开时钟
          </Button>
        </div>
      </section>
    </>
  );
}

function ReminderModal({
  reminderType,
  onClose,
  onSubmit,
}: {
  reminderType: ReminderType;
  onClose: () => void;
  onSubmit: (draft: {
    title: string;
    time: string;
    reminderType: ReminderType;
    date?: string | null;
  }) => Promise<unknown>;
}) {
  const [title, setTitle] = useState(
    reminderType === "daily" ? "日常提醒" : "日期提醒",
  );
  const [time, setTime] = useState(reminderType === "daily" ? "09:00" : "");
  const [date, setDate] = useState(todayDateValue());
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  async function submit() {
    const normalized = normalizeTimeInput(time);
    if (!normalized && (reminderType === "daily" || time.trim())) {
      setError("请输入 24 小时制时间，例如 09:30");
      return;
    }
    if (reminderType === "date" && !normalizeDateInput(date)) {
      setError("请选择有效日期");
      return;
    }
    setTime(normalized ?? "");
    setSaving(true);
    try {
      await onSubmit({
        title,
        time: normalized ?? "",
        reminderType,
        date: reminderType === "date" ? date : null,
      });
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="fixed inset-0 z-40 flex items-center justify-center bg-black/50 px-4 backdrop-blur-sm">
      <div className="w-full max-w-md overflow-hidden rounded-lg border border-border bg-background shadow-lg">
        <div className="border-b border-border bg-muted/20 px-6 py-5">
          <h2 className="text-lg font-semibold">
            添加{reminderType === "daily" ? "日常提醒" : "日期提醒"}
          </h2>
          <p className="mt-1 text-sm text-muted-foreground">
            {reminderType === "daily" ? "添加一个每天触发的时间提醒。" : "时间留空时，到日期当天直接提醒。"}
          </p>
        </div>
        <div className="space-y-4 px-6 py-5">
          <div>
            <Label htmlFor="new-title">名称</Label>
            <Input
              id="new-title"
              className="mt-2"
              value={title}
              onChange={(event) => setTitle(event.target.value)}
            />
          </div>
          <div>
            <Label htmlFor="new-time">
              {reminderType === "date" ? "时间（可留空）" : "时间"}
            </Label>
            <Input
              id="new-time"
              className="mt-2 font-mono"
              value={time}
              maxLength={5}
              onChange={(event) => setTime(event.target.value)}
              onBlur={() => {
                const normalized = normalizeTimeInput(time);
                if (normalized) setTime(normalized);
              }}
            />
            {error && (
              <p className="mt-2 text-xs text-rose-500 dark:text-red-400">{error}</p>
            )}
          </div>
          {reminderType === "date" && (
            <div>
              <Label htmlFor="new-date">日期</Label>
              <Input
                id="new-date"
                type="date"
                className="mt-2"
                value={date}
                onChange={(event) => setDate(event.target.value)}
              />
            </div>
          )}
        </div>
        <div className="flex justify-end gap-2 border-t border-border bg-muted/20 px-6 py-4">
          <Button variant="ghost" onClick={onClose} disabled={saving}>
            取消
          </Button>
          <Button onClick={() => void submit()} disabled={saving}>
            添加
          </Button>
        </div>
      </div>
    </div>
  );
}

function SettingsView({
  autostartEnabled,
  snoozeMinutes,
  notificationLeadSeconds,
  appDataDir,
  exePath,
  message,
  busy,
  onSnoozeMinutesChange,
  onNotificationLeadSecondsChange,
  onAutostartChange,
  onCleanup,
}: {
  autostartEnabled: boolean;
  snoozeMinutes: number;
  notificationLeadSeconds: number;
  appDataDir: string;
  exePath: string;
  message: string | null;
  busy: boolean;
  onSnoozeMinutesChange: (minutes: number) => Promise<unknown>;
  onNotificationLeadSecondsChange: (seconds: number) => Promise<unknown>;
  onAutostartChange: (checked: boolean) => Promise<unknown>;
  onCleanup: () => Promise<unknown>;
}) {
  const [leadSeconds, setLeadSeconds] = useState(String(notificationLeadSeconds));

  useEffect(() => {
    setLeadSeconds(String(notificationLeadSeconds));
  }, [notificationLeadSeconds]);

  async function saveLeadSeconds() {
    const parsed = Number.parseInt(leadSeconds, 10);
    const seconds = Number.isFinite(parsed) ? Math.max(0, Math.min(parsed, 3600)) : 10;
    setLeadSeconds(String(seconds));
    await onNotificationLeadSecondsChange(seconds);
  }

  return (
    <div className="w-full space-y-4">
      <section className="rounded-xl border border-border bg-card p-4 shadow-sm">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
          <div className="min-w-0 flex-1">
            <h2 className="font-medium">提前提醒</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              通知会在正式提醒时间前弹出，并在通知里倒计时。
            </p>
          </div>
          <div className="flex w-full items-center gap-2 sm:w-[220px]">
            <Input
              value={leadSeconds}
              inputMode="numeric"
              disabled={busy}
              onChange={(event) => setLeadSeconds(event.target.value.replace(/\D/g, ""))}
              onBlur={() => void saveLeadSeconds()}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.currentTarget.blur();
                }
              }}
              className="h-9 font-mono"
            />
            <span className="shrink-0 text-sm text-muted-foreground">秒</span>
          </div>
        </div>
      </section>

      <section className="rounded-xl border border-border bg-card p-4 shadow-sm">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
          <div className="min-w-0 flex-1">
            <h2 className="font-medium">稍后提醒间隔</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              点击通知里的“稍后提醒”后，按此间隔再次提醒。
            </p>
          </div>
          <div className="grid w-full grid-cols-4 gap-2 sm:w-[360px]">
            {SNOOZE_OPTIONS.map((minutes) => {
              const active = snoozeMinutes === minutes;
              return (
                <button
                  key={minutes}
                  type="button"
                  disabled={busy}
                  onClick={() => void onSnoozeMinutesChange(minutes)}
                  className={cn(
                    "h-9 rounded-md border px-2 text-sm font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-60",
                    active
                      ? "border-blue-200 bg-blue-100 text-blue-700 dark:border-blue-500/40 dark:bg-blue-500 dark:text-white"
                      : "border-border bg-background text-muted-foreground hover:bg-muted",
                  )}
                >
                  {minutes}min
                </button>
              );
            })}
          </div>
        </div>
      </section>

      <section className="rounded-xl border border-border bg-card p-4 shadow-sm">
        <div className="flex items-center gap-3">
          <Rocket className="h-4 w-4 text-blue-500" />
          <div className="min-w-0 flex-1">
            <h2 className="font-medium">开机自启</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              使用当前用户权限注册，不需要管理员权限。
            </p>
          </div>
          <Switch
            checked={autostartEnabled}
            disabled={busy}
            onCheckedChange={(checked) => void onAutostartChange(checked)}
            aria-label="开机自启"
          />
        </div>
      </section>

      <section className="rounded-xl border border-border bg-card p-4 shadow-sm">
        <div className="flex items-start gap-3">
          <Trash2 className="mt-0.5 h-4 w-4 text-rose-400 dark:text-red-400" />
          <div className="min-w-0 flex-1">
            <h2 className="font-medium">清理 / 卸载</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              删除配置目录、关闭开机自启，并移除通知 AUMID 注册。
            </p>
            <div className="mt-4 flex flex-wrap items-center gap-3">
              <Button variant="destructive" disabled={busy} onClick={() => void onCleanup()}>
                一键清理
              </Button>
              <span className="max-w-full truncate text-xs text-muted-foreground">
                配置目录：{appDataDir}
              </span>
            </div>
            <p className="mt-3 truncate text-xs text-muted-foreground">程序路径：{exePath}</p>
          </div>
        </div>
      </section>

      {message && (
        <section className="rounded-lg border border-border bg-secondary px-4 py-3 text-sm">
          {message}
        </section>
      )}
    </div>
  );
}

function HistoryTable({ records }: { records: HistoryRecord[] }) {
  const counts = records.reduce(
    (result, record) => {
      result[record.event] += 1;
      return result;
    },
    { triggered: 0, snoozed: 0, completed: 0 } as Record<HistoryEvent, number>,
  );

  return (
    <div className="w-full overflow-hidden rounded-lg border border-border bg-card shadow-sm">
      <div className="flex flex-col gap-4 border-b border-border px-5 py-4 sm:flex-row sm:items-center">
        <div className="flex min-w-0 flex-1 items-center gap-3">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-blue-100 text-blue-600 dark:bg-blue-500/15 dark:text-blue-300">
            <History className="h-4 w-4" />
          </div>
          <div className="min-w-0">
            <h2 className="text-sm font-semibold">最近 7 天</h2>
            <p className="mt-0.5 text-xs text-muted-foreground">
              仅保留提醒、稍后和确认记录
            </p>
          </div>
        </div>
        <div className="grid grid-cols-3 gap-5 text-right">
          <HistoryMetric label="已提醒" value={counts.triggered} tone="blue" />
          <HistoryMetric label="已稍后" value={counts.snoozed} tone="amber" />
          <HistoryMetric label="已确认" value={counts.completed} tone="green" />
        </div>
      </div>

      {records.length === 0 ? (
        <div className="flex min-h-[260px] flex-col items-center justify-center px-6 text-center">
          <History className="h-9 w-9 text-muted-foreground/50" />
          <p className="mt-3 text-sm font-medium">还没有历史记录</p>
          <p className="mt-1 text-xs text-muted-foreground">
            提醒触发或完成后会显示在这里
          </p>
        </div>
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full table-fixed border-collapse text-left text-sm">
            <thead className="bg-muted/55 text-xs text-muted-foreground">
              <tr>
                <th className="w-[155px] px-5 py-3 font-medium">时间</th>
                <th className="px-4 py-3 font-medium">事项</th>
                <th className="hidden w-[110px] px-4 py-3 font-medium sm:table-cell">类别</th>
                <th className="w-[100px] px-5 py-3 text-right font-medium">状态</th>
              </tr>
            </thead>
            <tbody>
              {records.map((record) => (
                <tr
                  key={record.id}
                  className="border-t border-border/70 transition-colors hover:bg-muted/35"
                >
                  <td className="whitespace-nowrap px-5 py-3.5 font-mono text-xs text-muted-foreground">
                    {formatHistoryTime(record.occurredAt)}
                  </td>
                  <td className="truncate px-4 py-3.5 font-medium" title={record.title}>
                    {record.title}
                  </td>
                  <td className="hidden px-4 py-3.5 text-xs text-muted-foreground sm:table-cell">
                    {record.reminderType === "daily" ? "日常提醒" : "日期提醒"}
                  </td>
                  <td className="px-5 py-3.5 text-right">
                    <HistoryStatus event={record.event} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function HistoryMetric({
  label,
  value,
  tone,
}: {
  label: string;
  value: number;
  tone: "blue" | "amber" | "green";
}) {
  const tones = {
    blue: "text-blue-600 dark:text-blue-300",
    amber: "text-amber-600 dark:text-amber-300",
    green: "text-emerald-600 dark:text-emerald-300",
  };
  return (
    <div className="min-w-[48px]">
      <div className={cn("text-base font-semibold tabular-nums", tones[tone])}>{value}</div>
      <div className="text-[11px] text-muted-foreground">{label}</div>
    </div>
  );
}

function HistoryStatus({ event }: { event: HistoryEvent }) {
  const values = {
    triggered: {
      label: "已提醒",
      className: "bg-blue-100 text-blue-700 dark:bg-blue-500/15 dark:text-blue-300",
    },
    snoozed: {
      label: "已稍后",
      className: "bg-amber-100 text-amber-700 dark:bg-amber-500/15 dark:text-amber-300",
    },
    completed: {
      label: "已确认",
      className: "bg-emerald-100 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-300",
    },
  } satisfies Record<HistoryEvent, { label: string; className: string }>;
  const value = values[event];
  return (
    <span className={cn("inline-flex rounded-md px-2 py-1 text-[11px] font-medium", value.className)}>
      {value.label}
    </span>
  );
}

function formatHistoryTime(timestamp: number) {
  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(new Date(timestamp * 1000));
}


function EmptyState({ onCreate }: { onCreate: () => void }) {
  return (
    <div className="flex min-h-[280px] flex-col items-center justify-center rounded-xl border border-dashed border-border bg-card p-8 text-center">
      <BellPlus className="h-10 w-10 text-muted-foreground" />
      <h2 className="mt-4 text-base font-semibold">还没有提醒</h2>
      <p className="mt-2 text-sm text-muted-foreground">添加一个每天触发的提醒时间。</p>
      <Button className="mt-5" onClick={onCreate}>
        <Plus className="h-4 w-4" />
        添加提醒
      </Button>
    </div>
  );
}

function SkeletonList() {
  return (
    <div className="w-full space-y-3">
      {[0, 1, 2].map((index) => (
        <div
          key={index}
          className="h-24 rounded-xl border border-dashed border-muted-foreground/30 bg-muted/40"
        />
      ))}
    </div>
  );
}

function useNow() {
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  return now;
}

function findNextReminder(reminders: Reminder[], now = new Date()) {
  const enabled = reminders.filter((item) => item.enabled);
  if (enabled.length === 0) return null;
  const next = enabled
    .map((item) => {
      const target = nextTargetForReminder(item, now);
      return target ? { reminder: item, target } : null;
    })
    .filter(
      (entry): entry is { reminder: Reminder; target: Date } => Boolean(entry),
    )
    .sort((a, b) => a.target.getTime() - b.target.getTime())[0];

  return next ?? null;
}

function nextTargetForReminder(reminder: Reminder, now: Date) {
  if (reminder.reminderType === "date" && !reminder.time.trim()) {
    return nextDateForDateReminderWithoutTime(now, reminder.date ?? null);
  }

  const [hour, minute] = reminder.time.split(":").map(Number);
  if (!Number.isFinite(hour) || !Number.isFinite(minute)) {
    return null;
  }

  return reminder.reminderType === "daily"
    ? nextDateForWeekdays(now, hour, minute, reminder.weekdays)
    : nextDateForDateReminder(now, hour, minute, reminder.date ?? null);
}

function nextDateForWeekdays(
  now: Date,
  hour: number,
  minute: number,
  weekdays: number[],
) {
  if (!weekdays.length) return null;
  for (let offset = 0; offset <= 7; offset += 1) {
    const target = new Date(now);
    target.setDate(now.getDate() + offset);
    target.setHours(hour, minute, 0, 0);
    const jsDay = target.getDay();
    const mondayBased = jsDay === 0 ? 7 : jsDay;
    if (weekdays.includes(mondayBased) && target > now) {
      return target;
    }
  }
  return null;
}

function nextDateForDateReminder(
  now: Date,
  hour: number,
  minute: number,
  dateValue: string | null,
) {
  if (!dateValue || !normalizeDateInput(dateValue)) return null;
  const [year, month, day] = dateValue.split("-").map(Number);
  const target = new Date(year, month - 1, day, hour, minute, 0, 0);
  return target > now ? target : null;
}

function nextDateForDateReminderWithoutTime(now: Date, dateValue: string | null) {
  if (!dateValue || !normalizeDateInput(dateValue)) return null;
  const [year, month, day] = dateValue.split("-").map(Number);
  const target = new Date(year, month - 1, day, 0, 0, 0, 0);
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  if (target.getTime() < today.getTime()) return null;
  return target.getTime() === today.getTime() ? new Date(now) : target;
}

function formatNextReminderTime(next: { reminder: Reminder; target: Date }) {
  const now = new Date();
  const dayDiff = calendarDayDiff(now, next.target);
  const time = next.reminder.time || "立即提醒";

  if (dayDiff === 0) return time;

  if (dayDiff === 1) {
    const detail =
      next.reminder.reminderType === "date"
        ? formatMonthDay(next.target)
        : weekdayLabel(next.target);
    return `明天（${detail}）${time}`;
  }

  if (dayDiff === 2) {
    const detail =
      next.reminder.reminderType === "date"
        ? formatMonthDay(next.target)
        : weekdayLabel(next.target);
    return `后天（${detail}）${time}`;
  }

  const detail =
    next.reminder.reminderType === "date"
      ? formatMonthDay(next.target)
      : weekdayLabel(next.target);
  return `${detail} ${time}`;
}

function calendarDayDiff(from: Date, to: Date) {
  const start = new Date(from.getFullYear(), from.getMonth(), from.getDate());
  const end = new Date(to.getFullYear(), to.getMonth(), to.getDate());
  return Math.round((end.getTime() - start.getTime()) / 86_400_000);
}

function weekdayLabel(date: Date) {
  return ["周日", "周一", "周二", "周三", "周四", "周五", "周六"][
    date.getDay()
  ];
}

function formatMonthDay(date: Date) {
  return `${date.getMonth() + 1}月${date.getDate()}日`;
}

function parseCountdownPart(value: string) {
  const parsed = Number.parseInt(value, 10);
  return Number.isFinite(parsed) ? parsed : 0;
}

function formatCountdownDuration(totalSeconds: number) {
  const normalized = Math.max(0, Math.floor(totalSeconds));
  const hours = Math.floor(normalized / 3600);
  const minutes = Math.floor((normalized % 3600) / 60);
  const seconds = normalized % 60;
  if (hours > 0) {
    return `${hours}小时 ${minutes}分钟 ${seconds}秒`;
  }
  if (minutes > 0) {
    return `${minutes}分钟 ${seconds}秒`;
  }
  return `${seconds}秒`;
}

function normalizeTimeInput(value: string) {
  const trimmed = value.trim();
  const match = /^(\d{0,2})[:.](\d{1,2})$/.exec(trimmed);
  if (!match) return null;

  const hour = match[1] ? Number(match[1]) : 0;
  const minute = Number(match[2]);
  if (!Number.isInteger(hour) || !Number.isInteger(minute)) return null;
  if (hour < 0 || hour > 23 || minute < 0 || minute > 59) return null;

  return `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;
}

function normalizeDateInput(value: string) {
  if (!DATE_RE.test(value)) return null;
  const [year, month, day] = value.split("-").map(Number);
  const date = new Date(year, month - 1, day);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  ) {
    return null;
  }
  return value;
}

function todayDateValue() {
  const today = new Date();
  return [
    today.getFullYear(),
    String(today.getMonth() + 1).padStart(2, "0"),
    String(today.getDate()).padStart(2, "0"),
  ].join("-");
}
