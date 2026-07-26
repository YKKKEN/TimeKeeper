use crate::errors::AppResult;
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "TimeKeeper";

pub fn enable() -> AppResult<()> {
    let exe = std::env::current_exe()?;
    let command = format!("\"{}\" --minimized", exe.display());
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(RUN_KEY)?;
    key.set_value(RUN_VALUE_NAME, &command)?;
    Ok(())
}

pub fn disable() -> AppResult<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_SET_VALUE);
    if let Ok(key) = key {
        let _ = key.delete_value(RUN_VALUE_NAME);
    }
    Ok(())
}

pub fn is_enabled() -> AppResult<bool> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey(RUN_KEY);
    let Ok(key) = key else {
        return Ok(false);
    };
    let value: Result<String, _> = key.get_value(RUN_VALUE_NAME);
    let Ok(value) = value else {
        return Ok(false);
    };
    let exe = std::env::current_exe()?.display().to_string();
    Ok(value.contains(&exe))
}
