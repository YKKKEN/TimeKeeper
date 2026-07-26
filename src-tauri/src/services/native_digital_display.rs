use windows_sys::{
    core::w,
    Win32::{
        Foundation::RECT,
        Graphics::Gdi::{
            CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, SelectObject,
            SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
            DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_SEMIBOLD,
            HDC, HGDIOBJ, OUT_DEFAULT_PRECIS, TRANSPARENT,
        },
    },
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub struct DigitalDisplay<'a> {
    pub subtitle: &'a str,
    pub metadata: &'a str,
    pub value: &'a str,
    pub status: &'a str,
    pub completed: bool,
}

pub unsafe fn draw(hdc: HDC, rect: RECT, display: DigitalDisplay<'_>) {
    let colors = colors();
    fill_rect(hdc, &rect, colors.background);
    SetBkMode(hdc, TRANSPARENT as i32);

    let width = (rect.right - rect.left).max(1);
    let height = (rect.bottom - rect.top).max(1);
    let padding = clamp_i32(width.min(height) / 14, 20, 56);

    draw_text(
        hdc,
        "TimeKeeper",
        RECT {
            left: padding,
            top: padding,
            right: (width / 2).max(padding + 150),
            bottom: padding + 25,
        },
        clamp_i32(height / 26, 15, 22),
        700,
        colors.foreground,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        w!("Segoe UI"),
    );

    draw_text(
        hdc,
        display.subtitle,
        RECT {
            left: padding,
            top: padding + 26,
            right: (width / 2).max(padding + 150),
            bottom: padding + 48,
        },
        clamp_i32(height / 34, 12, 17),
        FW_SEMIBOLD as i32,
        colors.muted,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        w!("Microsoft YaHei UI"),
    );

    draw_text(
        hdc,
        display.metadata,
        RECT {
            left: width / 2,
            top: padding + 8,
            right: width - padding,
            bottom: padding + 36,
        },
        clamp_i32(height / 34, 12, 17),
        FW_SEMIBOLD as i32,
        colors.muted,
        DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        w!("Microsoft YaHei UI"),
    );

    let display_top = padding + clamp_i32(height / 8, 56, 108);
    let display_bottom = (height - padding - clamp_i32(height / 11, 34, 72)).max(display_top + 40);
    let display_height = display_bottom - display_top;
    let content_width = (width - padding * 2).max(120);
    let font_size = clamp_i32((content_width / 5).min(display_height * 72 / 100), 28, 320);
    let value_color = if display.completed {
        colors.completed
    } else {
        colors.foreground
    };
    let shadow_color = if display.completed {
        colors.completed_shadow
    } else {
        colors.digital_shadow
    };
    let value_rect = RECT {
        left: padding,
        top: display_top,
        right: width - padding,
        bottom: display_bottom,
    };
    let shadow_offset = clamp_i32(font_size / 42, 2, 6);

    draw_text(
        hdc,
        display.value,
        offset_rect(value_rect, shadow_offset, shadow_offset),
        font_size,
        FW_SEMIBOLD as i32,
        shadow_color,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
        w!("Bahnschrift SemiBold"),
    );
    draw_text(
        hdc,
        display.value,
        value_rect,
        font_size,
        FW_SEMIBOLD as i32,
        value_color,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
        w!("Bahnschrift SemiBold"),
    );

    let line_width = clamp_i32(content_width / 3, 90, 360);
    let line_left = (width - line_width) / 2;
    fill_rect(
        hdc,
        &RECT {
            left: line_left,
            top: display_bottom + 2,
            right: line_left + line_width,
            bottom: display_bottom + clamp_i32(height / 180, 3, 6),
        },
        if display.completed {
            colors.completed
        } else {
            colors.accent
        },
    );

    draw_text(
        hdc,
        display.status,
        RECT {
            left: padding,
            top: display_bottom + 12,
            right: width - padding,
            bottom: height - padding,
        },
        clamp_i32(height / 31, 12, 18),
        FW_SEMIBOLD as i32,
        if display.completed {
            colors.completed
        } else {
            colors.muted
        },
        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        w!("Microsoft YaHei UI"),
    );
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    mut rect: RECT,
    size: i32,
    weight: i32,
    color: u32,
    format: u32,
    family: windows_sys::core::PCWSTR,
) {
    let font = CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET.into(),
        OUT_DEFAULT_PRECIS.into(),
        CLIP_DEFAULT_PRECIS.into(),
        CLEARTYPE_QUALITY.into(),
        0,
        family,
    );
    if font.is_null() {
        return;
    }
    let previous = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    let wide = to_wide(text);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        (wide.len() - 1) as i32,
        &mut rect,
        format,
    );
    SelectObject(hdc, previous);
    DeleteObject(font as HGDIOBJ);
}

unsafe fn fill_rect(hdc: HDC, rect: &RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    if brush.is_null() {
        return;
    }
    FillRect(hdc, rect, brush);
    DeleteObject(brush as HGDIOBJ);
}

fn colors() -> Colors {
    if is_dark_mode() {
        Colors {
            background: rgb(28, 28, 33),
            foreground: rgb(247, 247, 248),
            muted: rgb(161, 161, 170),
            accent: rgb(74, 163, 255),
            digital_shadow: rgb(30, 73, 112),
            completed: rgb(255, 91, 104),
            completed_shadow: rgb(104, 35, 45),
        }
    } else {
        Colors {
            background: rgb(247, 248, 251),
            foreground: rgb(24, 24, 27),
            muted: rgb(107, 114, 128),
            accent: rgb(93, 173, 255),
            digital_shadow: rgb(204, 226, 248),
            completed: rgb(229, 102, 110),
            completed_shadow: rgb(252, 220, 223),
        }
    }
}

fn is_dark_mode() -> bool {
    match std::env::var("TIMEKEEPER_CLOCK_THEME").as_deref() {
        Ok("dark") => true,
        Ok("light") => false,
        _ => system_uses_dark_apps(),
    }
}

fn system_uses_dark_apps() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) =
        hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
    else {
        return false;
    };
    key.get_value::<u32, _>("AppsUseLightTheme").unwrap_or(1) == 0
}

fn offset_rect(rect: RECT, x: i32, y: i32) -> RECT {
    RECT {
        left: rect.left + x,
        top: rect.top + y,
        right: rect.right + x,
        bottom: rect.bottom + y,
    }
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(red: u8, green: u8, blue: u8) -> u32 {
    red as u32 | ((green as u32) << 8) | ((blue as u32) << 16)
}

fn clamp_i32(value: i32, min: i32, max: i32) -> i32 {
    value.max(min).min(max)
}

struct Colors {
    background: u32,
    foreground: u32,
    muted: u32,
    accent: u32,
    digital_shadow: u32,
    completed: u32,
    completed_shadow: u32,
}
