// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize: whether fullscreen games may tear.
//!
//! The key `tearing` of the cosmic-config entry `net.mesmerize.Display` (v1). The compositor reads it
//! half a second later at most (`cosmic-comp/src/backend/kms/tearing.rs`) and decides the rest itself:
//! only a fullscreen window that asks for it, and never while a variable refresh rate is in use.

use cosmic::cosmic_config::{self, ConfigGet, ConfigSet};

const CONFIG_ID: &str = "net.mesmerize.Display";
const VERSION: u64 = 1;
const KEY: &str = "tearing";

fn load_from(config: &cosmic_config::Config) -> bool {
    config.get(KEY).unwrap_or(false)
}

pub fn load() -> bool {
    cosmic_config::Config::new(CONFIG_ID, VERSION).is_ok_and(|config| load_from(&config))
}

pub fn save(tearing: bool) {
    if let Err(why) = cosmic_config::Config::new(CONFIG_ID, VERSION)
        .and_then(|config| config.set(KEY, tearing))
    {
        tracing::error!(?why, "the tearing setting could not be saved");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_stored_the_way_the_compositor_reads_it() {
        let dir = std::env::temp_dir().join(format!("tearing-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = cosmic_config::Config::with_custom_path(CONFIG_ID, VERSION, dir.clone()).unwrap();
        assert!(!load_from(&config));
        config.set(KEY, true).unwrap();
        assert!(load_from(&config));
        let file = dir.join("cosmic/net.mesmerize.Display/v1/tearing");
        assert_eq!(std::fs::read_to_string(file).unwrap().trim(), "true");
        config.set(KEY, false).unwrap();
        assert!(!load_from(&config));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
