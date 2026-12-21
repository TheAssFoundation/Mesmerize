//! `mesmerize-theme`: list and switch COSMIC theme bundles with the same code COSMIC Settings uses
//! (`cosmic-theme-bundle-config`), so a switch saves the worn look and rebuilds the theme exactly as a click in
//! Settings → Appearance does. Output is one JSON object on stdout; errors go to stderr with exit status 1.
//!
//!   mesmerize-theme list
//!   mesmerize-theme activate <slug>
//!   mesmerize-theme icons <icon-theme> [--all]   (--all: every saved theme too, so icons stay put on a switch)
use cosmic_config::{ConfigGet, ConfigSet, CosmicConfigEntry};
use cosmic_theme::ThemeMode;
use cosmic_theme_bundle_config::{Bundle, MODE_ID, Mode, Part, Store};
use serde_json::{Value, json};
use std::process::ExitCode;

fn mode_name(mode: Mode) -> &'static str {
    mode.name()
}

fn live_name(store: &Store, mode: Mode) -> Option<String> {
    store.live_config(Part::Theme, mode).ok()?.get::<String>("name").ok()
}

fn row(bundle: &Bundle, origin: &str, active: bool) -> Value {
    json!({"slug": bundle.slug, "name": bundle.name, "mode": mode_name(bundle.mode), "origin": origin, "active": active})
}

fn mode_config() -> Result<cosmic_config::Config, String> {
    cosmic_config::Config::new(MODE_ID, <ThemeMode as CosmicConfigEntry>::VERSION).map_err(|e| e.to_string())
}

fn list(store: &Store) -> Result<Value, String> {
    let mode = store.current_mode();
    let live = [Mode::Dark, Mode::Light].map(|m| live_name(store, m));
    let worn = |b: &Bundle| live[usize::from(!b.mode.is_dark())].as_deref() == Some(b.name.as_str());
    let mut rows: Vec<Value> = Vec::new();
    let user = store.bundles().map_err(|e| e.to_string())?;
    for bundle in &user {
        rows.push(row(bundle, "user", worn(bundle)));
    }
    // System bundles not yet copied into the user's store; activating adopts them, as Settings does.
    for bundle in store.system_bundles().map_err(|e| e.to_string())? {
        if !user.iter().any(|u| u.slug == bundle.slug) {
            rows.push(row(&bundle, "system", worn(&bundle)));
        }
    }
    let auto = mode_config().ok().and_then(|c| c.get::<bool>("auto_switch").ok()).unwrap_or(false);
    let icons = [Mode::Dark, Mode::Light].map(|m| {
        store.live_config(Part::Builder, m).ok().and_then(|c| c.get::<String>("icon_theme").ok()).unwrap_or_else(|| "Cosmic".into())
    });
    Ok(json!({"mode": mode_name(mode), "auto_switch": auto, "icon_theme": {"dark": icons[0], "light": icons[1]}, "bundles": rows}))
}

fn activate(store: &Store, slug: &str) -> Result<Value, String> {
    if store.bundle(slug).is_err() {
        store.adopt(slug).map_err(|e| e.to_string())?;
    }
    let bundle = store.activate(slug).map_err(|e| e.to_string())?;
    // A bundle is made for one mode; show it now rather than leaving it waiting in the other mode.
    let switched = bundle.mode != store.current_mode();
    if switched {
        mode_config()?.set("is_dark", bundle.mode.is_dark()).map_err(|e| e.to_string())?;
    }
    let shown = live_name(store, bundle.mode).as_deref() == Some(bundle.name.as_str());
    Ok(json!({"ok": shown, "slug": bundle.slug, "name": bundle.name, "mode": mode_name(bundle.mode), "switched_mode": switched}))
}

/// Set the icon theme of the live look in both modes, and of the worn bundles (or, with `all`, every saved bundle)
/// so a later switch does not bring the old icons back. Icon theme is a look key that each bundle carries.
fn icons(store: &Store, name: &str, all: bool) -> Result<Value, String> {
    if name.is_empty() || name.contains(['/', '"', '\\']) {
        return Err(format!("not an icon theme name: {name}"));
    }
    let set = |config: cosmic_config::Config| config.set("icon_theme", name.to_owned()).map_err(|e| e.to_string());
    let live = [Mode::Dark, Mode::Light].map(|m| live_name(store, m));
    let mut changed = Vec::new();
    for bundle in store.bundles().map_err(|e| e.to_string())? {
        let worn = live[usize::from(!bundle.mode.is_dark())].as_deref() == Some(bundle.name.as_str());
        if all || worn {
            for part in [Part::Builder, Part::Theme] {
                set(store.bundle_config(&bundle.slug, part).map_err(|e| e.to_string())?)?;
            }
            changed.push(bundle.slug);
        }
    }
    for mode in Mode::ALL {
        for part in [Part::Builder, Part::Theme] {
            set(store.live_config(part, mode).map_err(|e| e.to_string())?)?;
        }
    }
    Ok(json!({"ok": true, "icon_theme": name, "bundles": changed}))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = Store::new().map_err(|e| e.to_string()).and_then(|store| match args.as_slice() {
        [cmd] if cmd == "list" => list(&store),
        [cmd, slug] if cmd == "activate" => activate(&store, slug),
        [cmd, name] if cmd == "icons" => icons(&store, name, false),
        [cmd, name, flag] if cmd == "icons" && flag == "--all" => icons(&store, name, true),
        _ => Err("usage: mesmerize-theme list | activate <slug> | icons <icon-theme> [--all]".into()),
    });
    match result {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("mesmerize-theme: {error}");
            ExitCode::FAILURE
        }
    }
}
