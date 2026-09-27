//! Infrastructure shared by every context: file locations, configuration,
//! the database connection and the schema migrations.

pub mod config;
pub mod db;
pub mod migrations;
pub mod paths;
pub mod progress;
