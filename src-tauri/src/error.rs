// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
use serde::Serialize;

/// Every failure the user can see: what went wrong, and what to do next.
#[derive(Debug, Clone, thiserror::Error, Serialize)]
#[error("{message} {hint}")]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
    pub hint: String,
}

pub type Res<T> = Result<T, AppError>;

impl AppError {
    pub fn new(code: &'static str, message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self { code, message: message.into(), hint: hint.into() }
    }
    pub fn internal(detail: impl std::fmt::Display) -> Self {
        tracing::error!(%detail, "internal error");
        Self::new(
            "internal",
            "Something went wrong inside Quillstead.",
            "Your manuscript was not changed. Try again, or restart the app.",
        )
    }
    pub fn cancelled() -> Self {
        Self::new("cancelled", "Stopped.", "Nothing was written.")
    }
    pub fn no_project() -> Self {
        Self::new("no_project", "No book is open.", "Open a book from the shelf first.")
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind as K;
        tracing::warn!(error = %e, "io error");
        match e.kind() {
            K::NotFound => {
                AppError::new("not_found", "That file is no longer there.", "Check whether it was moved or renamed.")
            }
            K::PermissionDenied => AppError::new(
                "denied",
                "The system would not allow access to that file.",
                "Close other programs using it, or choose another folder.",
            ),
            K::StorageFull => {
                AppError::new("disk_full", "The disk is full.", "Free some space, or choose another drive.")
            }
            _ => AppError::new(
                "io",
                "The file could not be read or written.",
                "Check that the drive is connected and the file is not open in another program.",
            ),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode as C;
        tracing::error!(error = %e, "database");
        match e.sqlite_error_code() {
            Some(C::DiskFull) => AppError::new(
                "disk_full",
                "The disk is full, so this could not be saved.",
                "Free some space. Quillstead keeps trying and your words stay on screen.",
            ),
            Some(C::ReadOnly | C::PermissionDenied | C::CannotOpen) => AppError::new(
                "read_only",
                "The book file cannot be written to.",
                "Check that the drive is connected and the file is not marked read-only.",
            ),
            Some(C::DatabaseBusy | C::DatabaseLocked) => AppError::new(
                "busy",
                "Another program is holding the book file.",
                "Quillstead tries again by itself. Pause any sync or virus scan if this stays.",
            ),
            Some(C::DatabaseCorrupt | C::NotADatabase) => AppError::new(
                "corrupt",
                "This book file is damaged.",
                "Restore the latest backup. Quillstead keeps the damaged file.",
            ),
            Some(C::SystemIoFailure) => AppError::new(
                "io",
                "The drive stopped answering while saving.",
                "Check that it is connected. Quillstead keeps trying.",
            ),
            _ => AppError::new(
                "database",
                "The book file could not be read or saved.",
                "Try again. If it keeps happening, restore a backup from the Backups window.",
            ),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::internal(e)
    }
}

impl From<zip::result::ZipError> for AppError {
    fn from(e: zip::result::ZipError) -> Self {
        match e {
            zip::result::ZipError::Io(e) => e.into(),
            e => {
                tracing::warn!(error = %e, "zip");
                AppError::new(
                    "zip",
                    "That file is not a complete document.",
                    "It may be damaged or only partly downloaded. Open it in its own program and save it again.",
                )
            }
        }
    }
}
