//! AI assistant: providers, API keys, conversations, tools and the agent loop.
//!
//! Keys stay in the OS credential store and never reach the webview. Tools that
//! change anything only run after the user approves them (`agent::resolve`).

pub mod keys;
pub mod providers;
pub mod store;
pub mod tools;

#[cfg(test)]
mod tests;
