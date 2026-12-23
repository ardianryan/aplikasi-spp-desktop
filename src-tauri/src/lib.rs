pub mod db;
pub mod migrations;
pub mod sync;
pub mod commands;
pub mod reports;
pub mod slint_app;

pub use slint_app::{run_slint_app, run_slint_desktop};
