//! Infrastructure shared by every context: file locations, configuration,
//! the database connection and the schema migrations.

pub mod config;
pub mod config_file;
pub mod db;
pub(crate) mod migrations;
pub mod paths;
pub mod progress;
pub(crate) mod reanalysis_requests;
pub mod readiness_setting;
pub(crate) mod schema;
