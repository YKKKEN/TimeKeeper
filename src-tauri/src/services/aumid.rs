use crate::errors::{AppError, AppResult};
use std::path::PathBuf;
use windows_registry::CURRENT_USER;

pub const APP_ID: &str = "com.timekeeper.desktop";
const APP_NAME: &str = "TimeKeeper";

pub fn register_aumid() -> AppResult<()> {
    let icon_path = icon_path();
    let key = CURRENT_USER
        .create(format!(r"SOFTWARE\Classes\AppUserModelId\{APP_ID}"))
        .map_err(|err| AppError::Registry(err.to_string()))?;
    key.set_string("DisplayName", APP_NAME)
        .map_err(|err| AppError::Registry(err.to_string()))?;
    key.set_string("IconBackgroundColor", "0")
        .map_err(|err| AppError::Registry(err.to_string()))?;
    key.set_string("IconUri", &icon_path.display().to_string())
        .map_err(|err| AppError::Registry(err.to_string()))?;
    Ok(())
}

pub fn unregister_aumid() -> AppResult<()> {
    let _ = CURRENT_USER.remove_tree(format!(r"SOFTWARE\Classes\AppUserModelId\{APP_ID}"));
    Ok(())
}

fn icon_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("TimeKeeper.exe"))
}
