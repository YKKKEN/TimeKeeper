use serde::Serialize;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("I/O 错误：{0}")]
    Io(#[from] std::io::Error),
    #[error("JSON 错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("Tauri 错误：{0}")]
    Tauri(#[from] tauri::Error),
    #[error("通知错误：{0}")]
    Notification(#[from] tauri_winrt_notification::Error),
    #[error("注册表错误：{0}")]
    Registry(String),
    #[error("时间格式无效，请使用 HH:MM")]
    InvalidTime,
    #[error("{0}")]
    Message(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
