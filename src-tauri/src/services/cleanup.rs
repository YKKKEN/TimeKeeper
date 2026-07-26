use crate::{
    errors::AppResult,
    services::{aumid, autostart, settings},
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CleanupResult {
    pub exe_path: String,
    pub app_data_dir: String,
}

pub fn cleanup_all() -> AppResult<CleanupResult> {
    let exe_path = std::env::current_exe()?.display().to_string();
    let app_data_dir = settings::app_data_dir()?;

    autostart::disable()?;
    aumid::unregister_aumid()?;

    settings::remove_app_data()?;

    Ok(CleanupResult {
        exe_path,
        app_data_dir: app_data_dir.display().to_string(),
    })
}
