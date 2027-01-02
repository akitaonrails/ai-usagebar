//! Qwen Code CLI subscription OAuth and usage.
use crate::{config::QwenConfig, error::Result};
use std::path::{Path, PathBuf};

pub mod fetch;
pub mod lock;
pub mod oauth;
pub mod types;
pub mod vendor;

pub fn credentials_path_in(cfg: &QwenConfig, home: &Path) -> PathBuf {
    cfg.credentials_path
        .clone()
        .unwrap_or_else(|| home.join(".qwen/subscription_credentials.json"))
}

pub fn credentials_path(cfg: &QwenConfig) -> Result<PathBuf> {
    cfg.credentials_path.clone().map_or_else(
        || Ok(credentials_path_in(cfg, &crate::cache::home_dir()?)),
        Ok,
    )
}
