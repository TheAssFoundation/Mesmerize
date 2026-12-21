//! `mesmerize-theme`: list and switch COSMIC theme bundles with the same code COSMIC Settings uses
//! (`cosmic-theme-bundle-config`), so a switch saves the worn look and rebuilds the theme exactly as a click in
//! Settings → Appearance does. Output is one JSON object on stdout; errors go to stderr with exit status 1.
//!
//!   mesmerize-theme list
//!   mesmerize-theme activate <slug>
//!   mesmerize-theme icons <icon-theme> [--all]   (--all: every saved theme too, so icons stay put on a switch)
//!   mesmerize-theme bake <spec.json> <out-dir>    (write a system theme bundle, built by libcosmic itself, for
//!                                                  packaging under /usr/share/cosmic)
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

/// Colour from "#RRGGBB" or "#RRGGBBAA".
fn hex(value: &Value, key: &str) -> Result<Option<cosmic_theme::palette::Srgba>, String> {
    let Some(text) = value.get(key).and_then(Value::as_str) else { return Ok(None) };
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6 || d.len() == 8).ok_or(format!("{key}: not #RRGGBB[AA]: {text}"))?;
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).map_err(|e| format!("{key}: {e}"));
    let alpha = if digits.len() == 8 { byte(6)? } else { 255 };
    Ok(Some(cosmic_theme::palette::Srgba::new(byte(0)?, byte(2)?, byte(4)?, alpha).into_format()))
}

/// Build a theme with libcosmic's own `ThemeBuilder::build()` from a small JSON spec and write it as a system bundle
/// (`<out>/cosmic/com.system76.CosmicThemeBundle.<slug>.{Theme,Builder,Background,Package}`), each part as the single
/// `base` key that cosmic-settings adopts on first use.
fn bake(spec_path: &str, out: &str) -> Result<Value, String> {
    use cosmic_theme::{BlurStrength, Theme, ThemeBuilder};
    let spec: Value = serde_json::from_str(&std::fs::read_to_string(spec_path).map_err(|e| format!("{spec_path}: {e}"))?)
        .map_err(|e| format!("{spec_path}: {e}"))?;
    let text = |key: &str| spec.get(key).and_then(Value::as_str).ok_or(format!("spec needs \"{key}\""));
    let (slug, name) = (text("slug")?, text("name")?);
    if slug.is_empty() || !slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        return Err(format!("slug must be lowercase letters, digits and dashes: {slug}"));
    }
    let mut builder = match text("mode")? {
        "dark" => ThemeBuilder::dark(),
        "light" => ThemeBuilder::light(),
        other => return Err(format!("mode must be dark or light: {other}")),
    };
    builder.bg_color = hex(&spec, "bg")?;
    builder.primary_container_bg = hex(&spec, "primary")?;
    builder.secondary_container_bg = hex(&spec, "secondary")?;
    builder.accent = hex(&spec, "accent")?.map(|c| c.color);
    builder.text_tint = hex(&spec, "text_tint")?.map(|c| c.color);
    builder.neutral_tint = hex(&spec, "neutral_tint")?.map(|c| c.color);
    builder.window_hint = hex(&spec, "window_hint")?.map(|c| c.color);
    builder.icon_theme = text("icon_theme")?.to_owned();
    builder.cursor_theme = spec.get("cursor_theme").and_then(Value::as_str).map(str::to_owned);
    if let Some(ron_text) = spec.get("alpha_map").and_then(Value::as_str) {
        builder.alpha_map = ron::from_str(ron_text).map_err(|e| format!("alpha_map: {e}"))?;
    }
    if let Some(level) = spec.get("frosted").and_then(Value::as_str) {
        builder.frosted = ron::from_str::<BlurStrength>(level).map_err(|e| format!("frosted: {e}"))?;
    }
    let flag = |key: &str| spec.get(key).and_then(Value::as_bool);
    builder.frosted_windows = flag("frosted_windows").unwrap_or(builder.frosted_windows);
    builder.frosted_system_interface = flag("frosted_system_interface").unwrap_or(builder.frosted_system_interface);
    builder.frosted_panel = flag("frosted_panel").unwrap_or(builder.frosted_panel);
    builder.frosted_applets = flag("frosted_applets").unwrap_or(builder.frosted_applets);
    builder.frosted_maximized_apps = flag("frosted_maximized_apps").unwrap_or(builder.frosted_maximized_apps);
    if let Some([inner, outer]) = spec.get("gaps").and_then(Value::as_array).map(Vec::as_slice) {
        builder.gaps = (inner.as_u64().unwrap_or(0) as u32, outer.as_u64().unwrap_or(8) as u32);
    }
    if let Some(hint) = spec.get("active_hint").and_then(Value::as_u64) {
        builder.active_hint = hint as u32;
    }
    let mut theme: Theme = builder.clone().build();
    theme.name = name.to_owned();
    let root = std::path::PathBuf::from(out);
    let id = |part: &str| format!("{}.{slug}.{part}", cosmic_theme_bundle_config::NAME);
    let config = |part: &str, version: u64| {
        cosmic_config::Config::with_custom_path(&id(part), version, root.clone()).map_err(|e| e.to_string())
    };
    let set = |c: &cosmic_config::Config, key: &str, v: &dyn erased::Ron| v.put(c, key);
    set(&config("Theme", <Theme as CosmicConfigEntry>::VERSION)?, "base", &theme)?;
    set(&config("Builder", <ThemeBuilder as CosmicConfigEntry>::VERSION)?, "base", &builder)?;
    let package = config("Package", 1)?;
    set(&package, "package_id", &format!("{}.{slug}", cosmic_theme_bundle_config::NAME))?;
    set(&package, "version", &text("version").unwrap_or("1.0.0").to_owned())?;
    if let Some(wallpaper) = spec.get("wallpaper").and_then(Value::as_str) {
        let dir = root.join("cosmic").join(id("Background")).join(format!("v{}", cosmic_theme_bundle_config::BACKGROUND_VERSION));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let entry = format!(
            "(\n    output: \"all\",\n    source: Path({wallpaper:?}),\n    filter_by_theme: false,\n    rotation_frequency: 3600,\n    \
             transition_duration: 500,\n    filter_method: Lanczos,\n    scaling_mode: Zoom,\n    sampling_method: Alphanumeric,\n)"
        );
        std::fs::write(dir.join("base"), entry).map_err(|e| e.to_string())?;
    }
    Ok(json!({"ok": true, "slug": slug, "name": theme.name, "is_dark": theme.is_dark, "out": root.join("cosmic")}))
}

/// `Config::set` for a few value types without a generic closure.
mod erased {
    use cosmic_config::ConfigSet;
    pub trait Ron {
        fn put(&self, config: &cosmic_config::Config, key: &str) -> Result<(), String>;
    }
    impl<T: serde::Serialize> Ron for T {
        fn put(&self, config: &cosmic_config::Config, key: &str) -> Result<(), String> {
            config.set(key, self).map_err(|e| format!("{key}: {e}"))
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [cmd, spec, out] = args.as_slice()
        && cmd == "bake"
    {
        return report(bake(spec, out));
    }
    let result = Store::new().map_err(|e| e.to_string()).and_then(|store| match args.as_slice() {
        [cmd] if cmd == "list" => list(&store),
        [cmd, slug] if cmd == "activate" => activate(&store, slug),
        [cmd, name] if cmd == "icons" => icons(&store, name, false),
        [cmd, name, flag] if cmd == "icons" && flag == "--all" => icons(&store, name, true),
        _ => Err("usage: mesmerize-theme list | activate <slug> | icons <icon-theme> [--all] | bake <spec.json> <out-dir>".into()),
    });
    report(result)
}

fn report(result: Result<Value, String>) -> ExitCode {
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
