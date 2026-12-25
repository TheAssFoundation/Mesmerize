// SPDX-License-Identifier: GPL-3.0-only

//! Mesmerize additions to Appearance: what GTK and KDE/Qt apps use, kept in step with COSMIC.
//!
//! * the GTK 3 app style, with a "-Dark"/"-Light" pair shown once (cosmic-settings-daemon switches the
//!   pair with the mode);
//! * "KDE and Qt apps follow the theme": the KDE colour scheme twin for the mode and COSMIC's icon theme,
//!   applied here when switched on and by cosmic-settings-daemon on every later change;
//! * "Keep icons when switching themes": a saved theme no longer brings its own icon theme;
//! * which icon, pointer and style theme each toolkit uses now, and putting them in line with COSMIC.
//!
//! The two switches live in the cosmic-config entry `net.mesmerize.Theme` (v1), which the daemon reads too.

use std::path::{Path, PathBuf};
use std::process::Command;

use cosmic::cosmic_config::{self, ConfigGet, ConfigSet};

pub const CONFIG_ID: &str = "net.mesmerize.Theme";
pub const KEEP_ICONS: &str = "keep_icon_theme";
pub const KDE_FOLLOW: &str = "kde_follow";

fn config() -> Option<cosmic_config::Config> {
    cosmic_config::Config::new(CONFIG_ID, 1).ok()
}

pub fn flag(key: &str) -> bool {
    config()
        .and_then(|c| c.get::<bool>(key).ok())
        .unwrap_or(false)
}

pub fn set_flag(key: &str, value: bool) -> Result<(), String> {
    config()
        .ok_or_else(|| format!("{CONFIG_ID} is not writable"))?
        .set(key, value)
        .map_err(|e| e.to_string())
}

// ---- names ---------------------------------------------------------------------------------------

/// "<base><sep><Dark|Light>" in any letter case, with "-", "_" or no separator: the same name for
/// `is_dark`. Matches cosmic-settings-daemon's rule. `None` without such a suffix.
pub fn twin_for_mode(current: &str, is_dark: bool) -> Option<String> {
    let lower = current.to_ascii_lowercase();
    let (stem_len, suffix) = ["dark", "light"].iter().find_map(|s| {
        lower
            .strip_suffix(s)
            .map(|rest| (rest.len(), &current[rest.len()..]))
    })?;
    let base = &current[..stem_len];
    if base.is_empty() {
        return None;
    }
    let want = if is_dark { "dark" } else { "light" };
    let cased = if suffix.chars().all(|c| c.is_ascii_uppercase()) {
        want.to_ascii_uppercase()
    } else if suffix.starts_with(|c: char| c.is_ascii_uppercase()) {
        let mut w = want.to_owned();
        w[..1].make_ascii_uppercase();
        w
    } else {
        want.to_owned()
    };
    Some(format!("{base}{cased}"))
}

/// One entry of the GTK style list: a single theme, or a dark/light pair shown once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GtkStyle {
    pub label: String,
    pub dark: String,
    pub light: String,
}

impl GtkStyle {
    pub fn for_mode(&self, is_dark: bool) -> &str {
        if is_dark { &self.dark } else { &self.light }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.dark == name || self.light == name
    }

    pub fn is_pair(&self) -> bool {
        self.dark != self.light
    }
}

/// Group installed GTK theme names: twins become one entry (labelled without the suffix), the rest stay
/// single. adw-gtk3 and adw-gtk3-dark are COSMIC's pair. Sorted by label, case-insensitively.
pub fn group_gtk(names: &[String]) -> Vec<GtkStyle> {
    let has = |n: &str| names.iter().any(|m| m == n);
    let mut out: Vec<GtkStyle> = Vec::new();
    for name in names {
        if out.iter().any(|s| s.contains(name)) {
            continue;
        }
        let pair = if name == "adw-gtk3" || name == "adw-gtk3-dark" {
            (has("adw-gtk3") && has("adw-gtk3-dark")).then(|| {
                (
                    "adw-gtk3".to_owned(),
                    "adw-gtk3-dark".to_owned(),
                    "adw-gtk3".to_owned(),
                )
            })
        } else {
            match (twin_for_mode(name, true), twin_for_mode(name, false)) {
                (Some(dark), Some(light)) if has(&dark) && has(&light) && dark != light => {
                    let base = name[..name.len()
                        - if name.to_ascii_lowercase().ends_with("light") {
                            5
                        } else {
                            4
                        }]
                        .trim_end_matches(['-', '_'])
                        .to_owned();
                    Some((base, dark, light))
                }
                _ => None,
            }
        };
        out.push(match pair {
            Some((label, dark, light)) => GtkStyle { label, dark, light },
            None => GtkStyle {
                label: name.clone(),
                dark: name.clone(),
                light: name.clone(),
            },
        });
    }
    out.sort_by_key(|s| s.label.to_lowercase());
    out
}

// ---- reading what each toolkit uses ----------------------------------------------------------------

fn data_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = dirs::home_dir()
        .map(|h| h.join(".themes"))
        .into_iter()
        .collect();
    dirs.extend(dirs::data_dir());
    let system =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(
        system
            .split(':')
            .filter(|d| !d.is_empty())
            .map(PathBuf::from),
    );
    dirs
}

/// Installed GTK 3 styles (folders with gtk-3.0/gtk.css; key themes like Emacs have none), names unique and sorted.
pub fn gtk_themes() -> Vec<String> {
    let mut names = Vec::new();
    for dir in data_dirs() {
        let themes = if dir.ends_with(".themes") {
            dir
        } else {
            dir.join("themes")
        };
        let Ok(entries) = std::fs::read_dir(&themes) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.path().join("gtk-3.0/gtk.css").is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                names.push(name.to_owned());
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

pub fn kde_color_scheme_installed(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && data_dirs().iter().any(|dir| {
            dir.join("color-schemes")
                .join(format!("{name}.colors"))
                .is_file()
        })
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .trim_matches('\'')
                .to_owned()
        })
}

fn gsettings(key: &str) -> String {
    output("gsettings", &["get", "org.gnome.desktop.interface", key]).unwrap_or_default()
}

fn kde(file: &str, group: &str, key: &str) -> String {
    output(
        "kreadconfig6",
        &["--file", file, "--group", group, "--key", key],
    )
    .unwrap_or_default()
}

fn xcursor_default() -> String {
    let path = dirs::data_dir().map(|d| d.join("icons/default/index.theme"));
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|text| {
            text.lines().find_map(|l| {
                l.trim()
                    .strip_prefix("Inherits=")
                    .map(|v| v.trim().to_owned())
            })
        })
        .unwrap_or_default()
}

/// What one toolkit uses. Empty strings: not set or not readable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Toolkit {
    pub name: &'static str,
    pub icons: String,
    pub cursor: String,
    pub style: String,
}

#[derive(Debug, Clone, Default)]
pub struct Look {
    pub toolkits: Vec<Toolkit>,
    pub gtk_styles: Vec<GtkStyle>,
    pub gtk_current: String,
    pub kde_tools: bool,
}

/// Read everything the toolkit theming section shows. Blocking: run it off the UI thread.
pub fn load(cosmic_icons: String, cosmic_cursor: Option<String>, cosmic_style: String) -> Look {
    let gtk_current = gsettings("gtk-theme");
    let toolkits = vec![
        Toolkit {
            name: "Mesmerize",
            icons: cosmic_icons,
            cursor: cosmic_cursor.unwrap_or_default(),
            style: cosmic_style,
        },
        Toolkit {
            name: "GTK",
            icons: gsettings("icon-theme"),
            cursor: gsettings("cursor-theme"),
            style: gtk_current.clone(),
        },
        Toolkit {
            name: "KDE/Qt",
            icons: kde("kdeglobals", "Icons", "Theme"),
            cursor: kde("kcminputrc", "Mouse", "cursorTheme"),
            style: kde("kdeglobals", "General", "ColorScheme"),
        },
        Toolkit {
            name: "X11 pointer",
            icons: String::new(),
            cursor: xcursor_default(),
            style: String::new(),
        },
    ];
    Look {
        toolkits,
        gtk_styles: group_gtk(&gtk_themes()),
        gtk_current,
        kde_tools: which("kwriteconfig6") && which("plasma-apply-colorscheme"),
    }
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// The toolkits whose icon or pointer theme differs from COSMIC's (unset values are not counted).
pub fn mismatches(toolkits: &[Toolkit]) -> Vec<&'static str> {
    let Some(cosmic) = toolkits.first() else {
        return Vec::new();
    };
    toolkits[1..]
        .iter()
        .filter(|t| {
            (!t.icons.is_empty() && !cosmic.icons.is_empty() && t.icons != cosmic.icons)
                || (!t.cursor.is_empty() && !cosmic.cursor.is_empty() && t.cursor != cosmic.cursor)
        })
        .map(|t| t.name)
        .collect()
}

// ---- status ----------------------------------------------------------------------------------------

/// What the application appearance row shows, derived from what is applied now (not from the switches).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    /// Automatic sync is off: each toolkit keeps its own choice.
    Manual,
    /// On, and GTK, KDE/Qt and the pointers all match the desktop.
    Synced,
    /// On, but these toolkits differ from the desktop.
    Attention(Vec<&'static str>),
}

/// `master`: the automatic sync is on. `installed` tells whether a KDE colour scheme is installed.
pub fn health(
    master: bool,
    look: &Look,
    is_dark: bool,
    installed: impl Fn(&str) -> bool,
) -> Health {
    if !master {
        return Health::Manual;
    }
    let mut differ = mismatches(&look.toolkits);
    // GTK: the applied style must be the one for this mode (a dark/light pair follows the mode).
    if let Some(style) = look.gtk_styles.iter().find(|s| s.contains(&look.gtk_current))
        && style.is_pair()
        && style.for_mode(is_dark) != look.gtk_current
        && !differ.contains(&"GTK")
    {
        differ.push("GTK");
    }
    // KDE/Qt: the applied colour scheme must be the twin for this mode, when KDE tools exist.
    if look.kde_tools
        && let Some(kde) = look.toolkits.iter().find(|t| t.name == "KDE/Qt")
        && let Some(expected) = kde_scheme_for_mode(&kde.style, is_dark, installed)
        && expected != kde.style
        && !differ.contains(&"KDE/Qt")
    {
        differ.push("KDE/Qt");
    }
    if differ.is_empty() {
        Health::Synced
    } else {
        Health::Attention(differ)
    }
}

// ---- changing them ---------------------------------------------------------------------------------

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("{program}: {e}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("{program} {} failed: {status}", args.join(" ")))
}

pub fn set_gtk_style(name: &str) -> Result<(), String> {
    run(
        "gsettings",
        &["set", "org.gnome.desktop.interface", "gtk-theme", name],
    )
}

/// The KDE colour scheme for the mode, given the current one (Breeze when unset). `None`: leave it.
pub fn kde_scheme_for_mode(
    current: &str,
    is_dark: bool,
    installed: impl Fn(&str) -> bool,
) -> Option<String> {
    if current.is_empty() {
        let breeze = if is_dark { "BreezeDark" } else { "BreezeLight" };
        return installed(breeze).then(|| breeze.to_owned());
    }
    twin_for_mode(current, is_dark).filter(|t| installed(t))
}

/// Put KDE and Qt apps on the colour scheme for this mode and on COSMIC's icon theme.
pub fn kde_follow_now(is_dark: bool, cosmic_icons: &str) -> Result<(), String> {
    let current = kde("kdeglobals", "General", "ColorScheme");
    if let Some(scheme) = kde_scheme_for_mode(&current, is_dark, kde_color_scheme_installed)
        && scheme != current
    {
        run("plasma-apply-colorscheme", &[&scheme])?;
    }
    if !cosmic_icons.is_empty() && which("kwriteconfig6") {
        run(
            "kwriteconfig6",
            &[
                "--file",
                "kdeglobals",
                "--group",
                "Icons",
                "--key",
                "Theme",
                cosmic_icons,
            ],
        )?;
    }
    Ok(())
}

/// Set GTK's, KDE's and the X11 default pointer's icon and pointer themes to COSMIC's.
pub fn match_cosmic(icons: &str, cursor: Option<&str>) -> Result<(), String> {
    if !icons.is_empty() {
        run(
            "gsettings",
            &["set", "org.gnome.desktop.interface", "icon-theme", icons],
        )?;
        if which("kwriteconfig6") {
            run(
                "kwriteconfig6",
                &[
                    "--file",
                    "kdeglobals",
                    "--group",
                    "Icons",
                    "--key",
                    "Theme",
                    icons,
                ],
            )?;
        }
    }
    if let Some(cursor) = cursor.filter(|c| !c.is_empty()) {
        run(
            "gsettings",
            &["set", "org.gnome.desktop.interface", "cursor-theme", cursor],
        )?;
        if which("kwriteconfig6") {
            run(
                "kwriteconfig6",
                &[
                    "--file",
                    "kcminputrc",
                    "--group",
                    "Mouse",
                    "--key",
                    "cursorTheme",
                    cursor,
                ],
            )?;
        }
        if let Some(dir) = dirs::data_dir() {
            write_xcursor_default(&dir.join("icons/default"), cursor)?;
        }
    }
    Ok(())
}

/// The X11 default pointer theme (~/.local/share/icons/default/index.theme) inherits `cursor`.
fn write_xcursor_default(dir: &Path, cursor: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text =
        format!("[Icon Theme]\nName=Default\nComment=Set by Mesmerize Settings\nInherits={cursor}\n");
    let tmp = dir.join(".index.theme.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join("index.theme")).map_err(|e| e.to_string())
}

/// With "Keep icons" on, the icon theme a mode had before a saved theme was activated is put back.
/// `None` when nothing has to change.
pub fn kept_icons(keep: bool, before: Option<&str>, after: Option<&str>) -> Option<String> {
    match (keep, before, after) {
        (true, Some(before), after) if !before.is_empty() && after != Some(before) => {
            Some(before.to_owned())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn twins_like_the_daemon() {
        assert_eq!(
            twin_for_mode("Mineral-Glass-Dark", false).as_deref(),
            Some("Mineral-Glass-Light")
        );
        assert_eq!(
            twin_for_mode("BreezeLight", true).as_deref(),
            Some("BreezeDark")
        );
        assert_eq!(
            twin_for_mode("FOO_DARK", false).as_deref(),
            Some("FOO_LIGHT")
        );
        assert_eq!(twin_for_mode("Dark", false), None);
        assert_eq!(twin_for_mode("Breeze", true), None);
    }

    #[test]
    fn pairs_are_listed_once() {
        let styles = group_gtk(&names(&[
            "Adwaita",
            "Mineral-Glass-Dark",
            "Mineral-Glass-Light",
            "adw-gtk3",
            "adw-gtk3-dark",
            "Lonely-Dark",
        ]));
        let labels: Vec<_> = styles.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            ["adw-gtk3", "Adwaita", "Lonely-Dark", "Mineral-Glass"]
        );
        let mg = &styles[3];
        assert_eq!(
            (mg.for_mode(true), mg.for_mode(false)),
            ("Mineral-Glass-Dark", "Mineral-Glass-Light")
        );
        assert!(mg.is_pair() && mg.contains("Mineral-Glass-Light"));
        let adw = &styles[0];
        assert_eq!(
            (adw.for_mode(true), adw.for_mode(false)),
            ("adw-gtk3-dark", "adw-gtk3")
        );
        assert!(!styles[2].is_pair());
    }

    #[test]
    fn kde_scheme_choice() {
        let has = |n: &str| {
            [
                "MineralGlassDark",
                "MineralGlassLight",
                "BreezeDark",
                "BreezeLight",
            ]
            .contains(&n)
        };
        assert_eq!(
            kde_scheme_for_mode("MineralGlassDark", false, has).as_deref(),
            Some("MineralGlassLight")
        );
        assert_eq!(
            kde_scheme_for_mode("", true, has).as_deref(),
            Some("BreezeDark")
        );
        assert_eq!(kde_scheme_for_mode("BlackGlass", true, has), None);
    }

    #[test]
    fn mismatches_ignore_unset_values() {
        let t = |name, icons: &str, cursor: &str| Toolkit {
            name,
            icons: icons.into(),
            cursor: cursor.into(),
            style: String::new(),
        };
        let all = [
            t("Mesmerize", "Mineral-Glass-Icons-Dark", "MineralKiteMesh"),
            t("GTK", "MacTahoe-Icons", "MineralKiteMesh"),
            t("KDE/Qt", "Mineral-Glass-Icons-Dark", ""),
            t("X11 pointer", "", "MineralKiteMesh"),
        ];
        assert_eq!(mismatches(&all), ["GTK"]);
        let same = [t("Mesmerize", "A", ""), t("GTK", "A", "Whatever")];
        assert!(mismatches(&same).is_empty());
    }

    #[test]
    fn keep_icons_restores_only_when_on_and_changed() {
        assert_eq!(
            kept_icons(true, Some("Mine"), Some("Theirs")).as_deref(),
            Some("Mine")
        );
        assert_eq!(
            kept_icons(true, Some("Mine"), None).as_deref(),
            Some("Mine")
        );
        assert_eq!(kept_icons(true, Some("Mine"), Some("Mine")), None);
        assert_eq!(kept_icons(false, Some("Mine"), Some("Theirs")), None);
        assert_eq!(kept_icons(true, None, Some("Theirs")), None);
    }

    #[test]
    fn health_comes_from_applied_state() {
        let has = |n: &str| ["MineralGlassDark", "MineralGlassLight"].contains(&n);
        let tk = |name: &'static str, icons: &str, cursor: &str, style: &str| Toolkit {
            name,
            icons: icons.into(),
            cursor: cursor.into(),
            style: style.into(),
        };
        let mut look = Look {
            toolkits: vec![
                tk("Mesmerize", "Icons-Dark", "Kite", ""),
                tk("GTK", "Icons-Dark", "Kite", "adw-gtk3-dark"),
                tk("KDE/Qt", "Icons-Dark", "Kite", "MineralGlassDark"),
                tk("X11 pointer", "", "Kite", ""),
            ],
            gtk_styles: group_gtk(&names(&["adw-gtk3", "adw-gtk3-dark"])),
            gtk_current: "adw-gtk3-dark".into(),
            kde_tools: true,
        };
        // Switch off: manual whatever the applied state is.
        assert_eq!(health(false, &look, true, has), Health::Manual);
        // On and applied state matches dark mode: synced.
        assert_eq!(health(true, &look, true, has), Health::Synced);
        // Light mode but the dark GTK style and KDE scheme are still applied: both need attention.
        assert_eq!(
            health(true, &look, false, has),
            Health::Attention(vec!["GTK", "KDE/Qt"])
        );
        // The pointer differs from COSMIC: that toolkit is named too.
        look.toolkits[1].cursor = "Other".into();
        assert_eq!(
            health(true, &look, true, has),
            Health::Attention(vec!["GTK"])
        );
    }

    #[test]
    fn xcursor_default_file() {
        let dir = std::env::temp_dir().join(format!("look-xcursor-{}", std::process::id()));
        write_xcursor_default(&dir, "MineralKiteMesh").unwrap();
        let text = std::fs::read_to_string(dir.join("index.theme")).unwrap();
        assert!(text.contains("Inherits=MineralKiteMesh"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
