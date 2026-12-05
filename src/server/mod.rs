pub mod auth;
pub mod authz;
pub mod config;
pub mod db;
pub mod error;
pub mod password;
pub mod repo;
pub mod validation;

pub use config::Config;
pub use error::AppError;

#[derive(Clone, Debug, Default)]
pub struct Hub;
