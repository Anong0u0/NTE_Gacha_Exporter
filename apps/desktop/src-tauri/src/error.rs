use nte_core::GuiError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RuntimeError {
    pub(crate) code: String,
    pub(crate) message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) support_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) support_image_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ApiError {
    code: String,
    message: String,
}
impl ApiError {
    pub(crate) fn message(&self) -> &str {
        &self.message
    }
}

impl From<GuiError> for ApiError {
    fn from(error: GuiError) -> Self {
        let code = match error {
            GuiError::InvalidProfileName(_) => "invalid_profile_name",
            GuiError::ProfileAlreadyExists(_) => "profile_already_exists",
            _ => return api_error(error),
        };
        api_error_message(code, error)
    }
}

pub(crate) fn api_error(error: impl std::fmt::Display) -> ApiError {
    ApiError {
        code: "internal_error".to_string(),
        message: error.to_string(),
    }
}

pub(crate) fn api_error_message(
    code: impl Into<String>,
    message: impl std::fmt::Display,
) -> ApiError {
    ApiError {
        code: code.into(),
        message: message.to_string(),
    }
}
