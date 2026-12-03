pub mod config;
pub mod db;

pub use config::Config;

#[derive(Clone, Debug, Default)]
pub struct Hub;
