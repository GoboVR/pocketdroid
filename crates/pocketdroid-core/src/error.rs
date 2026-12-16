// SPDX-License-Identifier: GPL-3.0-or-later
//! Error type that carries a plain-language message and an optional "how to fix it" hint.

use std::fmt;

/// Structured error for users. `message` is plain language; `details` is for "Copy details".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdError {
    pub code: &'static str,
    pub message: String,
    pub fix: Option<String>,
    pub details: Option<String>,
}

impl PdError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            fix: None,
            details: None,
        }
    }

    pub fn with_fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = Some(fix.into());
        self
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// Technical form used for logs and "Copy details".
    pub fn technical(&self) -> String {
        match &self.details {
            Some(d) => format!("[{}] {} ({})", self.code, self.message, d),
            None => format!("[{}] {}", self.code, self.message),
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        let mut obj = serde_json::Map::new();
        obj.insert("code".into(), self.code.into());
        obj.insert("message".into(), self.message.clone().into());
        if let Some(fix) = &self.fix {
            obj.insert("fix".into(), fix.clone().into());
        }
        if let Some(details) = &self.details {
            obj.insert("details".into(), details.clone().into());
        }
        serde_json::Value::Object(obj)
    }
}

impl fmt::Display for PdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(fix) = &self.fix {
            write!(f, "\nHow to fix: {fix}")?;
        }
        Ok(())
    }
}

impl std::error::Error for PdError {}

impl From<std::io::Error> for PdError {
    fn from(e: std::io::Error) -> Self {
        PdError::new("io", format!("A file or folder could not be read or written: {e}"))
            .with_details(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, PdError>;
