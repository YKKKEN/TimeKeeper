use crate::{
    errors::{AppError, AppResult},
    services::{
        native_digital_display::{self, DigitalDisplay},
        notification,
    },
};
use std::{
    process::Command,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering},
        OnceLock,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
            EndPaint, InvalidateRect, SelectObject, HGDIOBJ, PAINTSTRUCT, SRCCOPY,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW,
            GetClientRect, GetMessageW, KillTimer, LoadCursorW, LoadIconW, PostMessageW,
            PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, ShowWindow,
            TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, IDC_ARROW, IDI_APPLICATION,
            MSG, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_PAINT, WM_SIZE,
            WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
    },
};

pub const STANDALONE_ARG: &str = "--native-countdown-window";
const SECONDS_ENV: &str = "TIMEKEEPER_COUNTDOWN_SECONDS";
const TIMER_ID: usize = 1;
const TIMER_MS: u32 = 100;
static TOTAL_SECONDS: AtomicI64 = AtomicI64::new(0);
static LAST_DRAWN_REMAINING: AtomicI64 = AtomicI64::new(-1);
static COMPLETION_NOTIFIED: AtomicBool = AtomicBool::new(false);
static END_TIME: OnceLock<Instant> = OnceLock::new();

pub fn open(seconds: u64, theme: &str) -> AppResult<()> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (seconds, theme);
        return Err(AppError::Message(
            "窗口倒计时目前仅支持 Windows 原生窗口".to_string(),
        ));
    }

    #[cfg(target_os = "windows")]
    {
        close();

        let mut child = Command::new(std::env::current_exe()?)
            .arg(STANDALONE_ARG)
            .env(SECONDS_ENV, seconds.clamp(1, 86_400).to_string())
            .env("TIMEKEEPER_CLOCK_THEME", theme)
            .spawn()?;

        for _ in 0..40 {
            thread::sleep(Duration::from_millis(50));
            if unsafe { focus_existing_window() } {
                return Ok(());
            }
            if child.try_wait()?.is_some() {
                break;
            }
        }

        Err(AppError::Message("窗口倒计时启动失败".to_string()))
    }
}

pub fn run_standalone() -> AppResult<()> {
    let seconds = std::env::var(SECONDS_ENV)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(300)
        .clamp(1, 86_400);
    TOTAL_SECONDS.store(seconds as i64, Ordering::Relaxed);
    LAST_DRAWN_REMAINING.store(-1, Ordering::Relaxed);
    COMPLETION_NOTIFIED.store(false, Ordering::Relaxed);
    let _ = END_TIME.set(Instant::now() + Duration::from_secs(seconds));

    unsafe {
        if focus_existing_window() {
            return Ok(());
        }
        if !create_window() {
            return Err(AppError::Message("无法打开窗口倒计时".to_string()));
        }
        run_message_loop();
    }
    Ok(())
}

unsafe fn focus_existing_window() -> bool {
    let hwnd = FindWindowW(w!("TimeKeeperNativeCountdown"), null());
    if hwnd.is_null() {
        return false;
    }
    ShowWindow(hwnd, SW_RESTORE);
    SetForegroundWindow(hwnd);
    true
}

pub fn close() {
    unsafe {
        let hwnd = FindWindowW(w!("TimeKeeperNativeCountdown"), null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
}

unsafe fn create_window() -> bool {
    let instance = GetModuleHandleW(null());
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: w!("TimeKeeperNativeCountdown"),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(instance, IDI_APPLICATION),
        hbrBackground: null_mut(),
        ..std::mem::zeroed()
    };
    RegisterClassW(&class);

    let hwnd = CreateWindowExW(
        0,
        w!("TimeKeeperNativeCountdown"),
        w!("TimeKeeper 倒计时"),
        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        760,
        420,
        null_mut(),
        null_mut(),
        instance,
        null_mut(),
    );

    if hwnd.is_null() {
        return false;
    }

    SetTimer(hwnd, TIMER_ID, TIMER_MS, None);
    ShowWindow(hwnd, SW_SHOWNORMAL);
    SetForegroundWindow(hwnd);
    true
}

unsafe fn run_message_loop() {
    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            let remaining = remaining_seconds() as i64;
            if LAST_DRAWN_REMAINING.swap(remaining, Ordering::Relaxed) != remaining {
                InvalidateRect(hwnd, null(), 0);
            }
            if remaining == 0 && !COMPLETION_NOTIFIED.swap(true, Ordering::Relaxed) {
                thread::spawn(|| {
                    let _ = notification::show_countdown_finished();
                });
            }
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_PAINT => {
            paint_window(hwnd);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ID);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_window(hwnd: HWND) {
    let mut paint: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut paint);
    if !hdc.is_null() {
        let mut rect: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rect);
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);
        let buffer_dc = CreateCompatibleDC(hdc);
        let buffer_bitmap = CreateCompatibleBitmap(hdc, width, height);

        if !buffer_dc.is_null() && !buffer_bitmap.is_null() {
            let previous_bitmap = SelectObject(buffer_dc, buffer_bitmap as HGDIOBJ);
            draw_countdown(
                buffer_dc,
                RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                },
            );
            BitBlt(hdc, 0, 0, width, height, buffer_dc, 0, 0, SRCCOPY);
            SelectObject(buffer_dc, previous_bitmap);
            DeleteObject(buffer_bitmap as HGDIOBJ);
            DeleteDC(buffer_dc);
        } else {
            if !buffer_bitmap.is_null() {
                DeleteObject(buffer_bitmap as HGDIOBJ);
            }
            if !buffer_dc.is_null() {
                DeleteDC(buffer_dc);
            }
            draw_countdown(hdc, rect);
        }

        LAST_DRAWN_REMAINING.store(remaining_seconds() as i64, Ordering::Relaxed);
    }
    EndPaint(hwnd, &paint);
}

unsafe fn draw_countdown(hdc: windows_sys::Win32::Graphics::Gdi::HDC, rect: RECT) {
    let remaining = remaining_seconds();
    let completed = remaining == 0;
    let value = format_duration(remaining);
    let total = format!(
        "总时长 {}",
        format_duration(TOTAL_SECONDS.load(Ordering::Relaxed).max(0) as u64)
    );
    native_digital_display::draw(
        hdc,
        rect,
        DigitalDisplay {
            subtitle: "窗口倒计时",
            metadata: &total,
            value: &value,
            status: if completed {
                "倒计时结束"
            } else {
                "倒计时进行中"
            },
            completed,
        },
    );
}

fn remaining_seconds() -> u64 {
    let Some(end_time) = END_TIME.get() else {
        return TOTAL_SECONDS.load(Ordering::Relaxed).max(0) as u64;
    };
    let remaining = end_time.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        0
    } else {
        ((remaining.as_millis() + 999) / 1000) as u64
    }
}

fn format_duration(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}
