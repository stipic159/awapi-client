pub mod admin;
pub mod client;
pub mod config;
pub mod error;
mod http;
pub mod jid;
pub mod types;
pub mod ws;

pub use admin::AwapiAdminClient;
pub use client::AwapiClient;
pub use config::ClientConfig;
pub use error::AwapiError;
pub use jid::JidKind;
pub use types::*;
pub use ws::EventStream;
