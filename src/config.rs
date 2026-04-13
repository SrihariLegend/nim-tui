use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(Debug, Deserialize, Default)]
pub struct Config {
    pub api_key: Option<String>,
    pub default_model: Option<String>,
    pub tool_timeout_secs: Option<u64>,
    pub max_context_messages: Option<usize>,
}

pub fn load() -> Config {
    config_path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| match toml::from_str(&s) {
            Ok(c) => Some(c),
            Err(e) => { eprintln!("Warning: could not parse config: {e}"); None }
        })
        .unwrap_or_default()
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("nim-tui").join("config.toml"))
}
