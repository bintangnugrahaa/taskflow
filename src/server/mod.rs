pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod password;

pub use config::Config;
pub use error::AppError;

#[derive(Clone, Debug, Default)]
pub struct Hub;
