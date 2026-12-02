//! Per-project workspace services: filesystem watching and recent files.

pub mod commands;
pub mod recent;
pub mod watcher;

#[cfg(test)]
mod tests;
