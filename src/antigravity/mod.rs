//! Google Antigravity vendor — quota tracking via the local language server.

pub mod agy;
pub mod cloud;
pub mod credential;
pub mod fetch;
pub mod statusline;
pub mod vendor;

pub use fetch::fetch_snapshot;

/// A quota reset at or before the Unix epoch means no reset was reported.
fn reported_reset(reset: chrono::DateTime<chrono::Utc>) -> Option<chrono::DateTime<chrono::Utc>> {
    (reset > chrono::DateTime::UNIX_EPOCH).then_some(reset)
}

/// Shared identity for local RPC and status-line readings of one account.
pub(crate) fn account_hash(email: &str) -> String {
    use sha2::{Digest, Sha256};

    Sha256::digest(email.trim().to_lowercase().as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
