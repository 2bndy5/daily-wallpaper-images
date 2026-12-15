//! This `hub` crate is the
//! entry point of the Rust logic.

pub mod application;
mod commands;
pub(crate) mod common;
pub mod domain;
mod events;
pub(crate) mod notification_center;
pub mod services;
#[cfg(not(target_os = "android"))]
pub(crate) mod set_wallpaper;
