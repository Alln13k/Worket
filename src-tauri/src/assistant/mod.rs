//! AI assistant: providers, API keys, conversations, tools and the agent loop.
//!
//! Keys stay in the OS credential store and never reach the webview. Tools that
//! change anything only run after the user approves them (`agent::resolve`).

pub mod agent;
pub mod commands;
pub mod dev_tools;
pub mod http;
pub mod keys;
pub mod prompt;
pub mod providers;
pub mod store;
pub mod tools;

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod tests;
