//! Application-wide error type. Every command returns `AppResult<T>`; errors are
//! serialized to the frontend as `{ kind, message }` so the UI can react to the
//! kind (e.g. offer to configure an editor on `appNotFound`).

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Erreur de base de données : {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Erreur de fichier : {0}")]
    Io(#[from] std::io::Error),
    #[error("{0} introuvable")]
    NotFound(String),
    #[error("Ce chemin sort du dossier du projet")]
    PathOutsideProject,
    #[error("{0}")]
    InvalidInput(String),
    #[error("Application introuvable : {0}")]
    AppNotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn kind(&self) -> &'static str {
        match self {
            AppError::Db(_) => "db",
            AppError::Io(_) => "io",
            AppError::NotFound(_) => "notFound",
            AppError::PathOutsideProject => "pathOutsideProject",
            AppError::InvalidInput(_) => "invalidInput",
            AppError::AppNotFound(_) => "appNotFound",
            AppError::Conflict(_) => "conflict",
            AppError::Internal(_) => "internal",
        }
    }

    pub fn invalid(msg: impl Into<String>) -> Self {
        AppError::InvalidInput(msg.into())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

impl From<trash::Error> for AppError {
    fn from(e: trash::Error) -> Self {
        AppError::Internal(format!("Impossible de déplacer vers la corbeille : {e}"))
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        AppError::Internal(e.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_kind_and_message() {
        let v = serde_json::to_value(AppError::AppNotFound("Cursor".into())).unwrap();
        assert_eq!(v["kind"], "appNotFound");
        assert_eq!(v["message"], "Application introuvable : Cursor");
    }
}
