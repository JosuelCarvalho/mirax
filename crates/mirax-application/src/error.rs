use crate::ports::PortError;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Port(#[from] PortError),
    #[error("{0}")]
    Validation(String),
}

pub type AppResult<T> = Result<T, AppError>;
