//! OpenKodo plan usage from the endpoint it documents for quota plugins.

mod fetch;
mod types;
pub(crate) mod vendor;

pub(crate) use fetch::fetch_snapshot;
