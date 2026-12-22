// SPDX-License-Identifier: GPL-3.0-only

use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
use cosmic::{
    iced::core::keyboard::key::Named,
    iced::keyboard::{Key, Modifiers},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

use crate::{Action, fl};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum ModifierName {
    Ctrl,
    Shift,
    Alt,
    Super,
}

impl ModifierName {
    fn to_modifier(self) -> Modifier {
        match self {
            Self::Ctrl => Modifier::Ctrl,
            Self::Shift => Modifier::Shift,
            Self::Alt => Modifier::Alt,
            Self::Super => Modifier::Super,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Binding {
    pub modifiers: Vec<ModifierName>,
    pub key: String,
}

impl Binding {
    fn to_key_bind(&self) -> Option<KeyBind> {
        let key = key_from_string(&self.key)?;
        let mut modifiers = Vec::new();
        for modifier in [
            ModifierName::Ctrl,
            ModifierName::Shift,
            ModifierName::Alt,
            ModifierName::Super,
        ] {
            if self.modifiers.contains(&modifier) {
                modifiers.push(modifier.to_modifier());
            }
        }

        Some(KeyBind { modifiers, key })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum KeyBindAction {
    Disable,
    ClearScrollback,
    Copy,
    CopyOrSigint,
    Find,
    PaneFocusDown,
    PaneFocusLeft,
    PaneFocusRight,
    PaneFocusUp,
    PaneSplitHorizontal,
    PaneSplitVertical,
    PaneToggleMaximized,
    Paste,
    PastePrimary,
    #[cfg_attr(not(feature = "password_manager"), allow(dead_code))]
    PasswordManager,
    SelectAll,
    Settings,
    TabActivate0,
    TabActivate1,
    TabActivate2,
    TabActivate3,
    TabActivate4,
    TabActivate5,
    TabActivate6,
    TabActivate7,
    TabActivate8,
    TabClose,
    TabNew,
    TabNext,
    TabPrev,
    TabMoveLeft,
    TabMoveRight,
    ToggleFullscreen,
    WindowClose,
    WindowNew,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

impl KeyBindAction {
    fn to_action(self) -> Option<Action> {
        match self {
            Self::Disable => None,
            Self::ClearScrollback => Some(Action::ClearScrollback),
            Self::Copy => Some(Action::Copy),
            Self::CopyOrSigint => Some(Action::CopyOrSigint),
            Self::Find => Some(Action::Find),
            Self::PaneFocusDown => Some(Action::PaneFocusDown),
            Self::PaneFocusLeft => Some(Action::PaneFocusLeft),
            Self::PaneFocusRight => Some(Action::PaneFocusRight),
            Self::PaneFocusUp => Some(Action::PaneFocusUp),
            Self::PaneSplitHorizontal => Some(Action::PaneSplitHorizontal),
            Self::PaneSplitVertical => Some(Action::PaneSplitVertical),
            Self::PaneToggleMaximized => Some(Action::PaneToggleMaximized),
            Self::Paste => Some(Action::Paste),
            Self::PastePrimary => Some(Action::PastePrimary),
            Self::SelectAll => Some(Action::SelectAll),
            Self::Settings => Some(Action::Settings),
            Self::TabActivate0 => Some(Action::TabActivate0),
            Self::TabActivate1 => Some(Action::TabActivate1),
            Self::TabActivate2 => Some(Action::TabActivate2),
            Self::TabActivate3 => Some(Action::TabActivate3),
            Self::TabActivate4 => Some(Action::TabActivate4),
            Self::TabActivate5 => Some(Action::TabActivate5),
            Self::TabActivate6 => Some(Action::TabActivate6),
            Self::TabActivate7 => Some(Action::TabActivate7),
            Self::TabActivate8 => Some(Action::TabActivate8),
            Self::TabClose => Some(Action::TabClose),
            Self::TabNew => Some(Action::TabNew),
            Self::TabNext => Some(Action::TabNext),
            Self::TabPrev => Some(Action::TabPrev),
            Self::TabMoveLeft => Some(Action::TabMoveLeft),
            Self::TabMoveRight => Some(Action::TabMoveRight),
            Self::ToggleFullscreen => Some(Action::ToggleFullscreen),
            Self::WindowClose => Some(Action::WindowClose),
            Self::WindowNew => Some(Action::WindowNew),
            Self::ZoomIn => Some(Action::ZoomIn),
            Self::ZoomOut => Some(Action::ZoomOut),
            Self::ZoomReset => Some(Action::ZoomReset),
            Self::PasswordManager => {
                #[cfg(feature = "password_manager")]
                {
                    Some(Action::PasswordManager)
                }
                #[cfg(not(feature = "password_manager"))]
                {
                    None
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Shortcuts(pub BTreeMap<Binding, KeyBindAction>);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingSource {
    Default,
    Custom,
    /// Mesmerize: a desktop clipboard key the terminal always owns (see [`reserved_action`])
    Reserved,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedBinding {
    pub binding: Binding,
    pub source: BindingSource,
}

impl Binding {
    /// Mesmerize: one spelling per key. Capture stores letters upper case ("C") while the shipped
    /// defaults used to be lower case ("c"); both match the same key press, so without this a
    /// custom entry and a default could both be bound and the hash order decided which one ran.
    pub fn canonical(&self) -> Self {
        let mut modifiers = Vec::new();
        for modifier in [
            ModifierName::Ctrl,
            ModifierName::Shift,
            ModifierName::Alt,
            ModifierName::Super,
        ] {
            if self.modifiers.contains(&modifier) {
                modifiers.push(modifier);
            }
        }
        let key = if self.key.len() == 1 && self.key.chars().all(|c| c.is_ascii_alphabetic()) {
            self.key.to_ascii_uppercase()
        } else {
            self.key.clone()
        };
        Self { modifiers, key }
    }
}

/// Mesmerize desktop clipboard defaults: Ctrl+C copies the selection or, with nothing selected,
/// sends ^C (SIGINT); Ctrl+V pastes the clipboard (bracketed when the program asked for it).
/// Custom shortcuts cannot rebind or disable these two keys.
pub fn reserved_bindings() -> [(Binding, KeyBindAction); 2] {
    let ctrl = |key: &str| Binding {
        modifiers: vec![ModifierName::Ctrl],
        key: key.to_string(),
    };
    [
        (ctrl("C"), KeyBindAction::CopyOrSigint),
        (ctrl("V"), KeyBindAction::Paste),
    ]
}

/// The fixed action of a reserved binding, if `binding` is one.
pub fn reserved_action(binding: &Binding) -> Option<KeyBindAction> {
    let binding = binding.canonical();
    reserved_bindings()
        .into_iter()
        .find(|(reserved, _)| *reserved == binding)
        .map(|(_, action)| action)
}

fn canonical_shortcuts(shortcuts: Shortcuts) -> Shortcuts {
    Shortcuts(
        shortcuts
            .0
            .into_iter()
            .map(|(binding, action)| (binding.canonical(), action))
            .collect(),
    )
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ShortcutsConfig {
    defaults: Shortcuts,
    /// As saved in the config (never rewritten here); see [`ShortcutsConfig::effective_custom`].
    pub custom: Shortcuts,
}

impl ShortcutsConfig {
    pub fn new(custom: Shortcuts) -> Self {
        for (binding, action) in &custom.0 {
            if let Some(reserved) = reserved_action(binding)
                && reserved != *action
            {
                log::warn!(
                    "custom shortcut {} = {:?} ignored: Mesmerize reserves it for {:?}",
                    binding_display(binding),
                    action,
                    reserved
                );
            }
        }
        Self {
            defaults: canonical_shortcuts(fallback_shortcuts()),
            custom,
        }
    }

    /// The custom entries that take effect: canonical spelling, reserved keys left out. Two saved
    /// spellings of one key ("C" and "c") resolve to the later one in sorted order, with a warning.
    fn effective_custom(&self) -> BTreeMap<Binding, KeyBindAction> {
        let mut effective = BTreeMap::new();
        for (binding, action) in &self.custom.0 {
            if reserved_action(binding).is_some() {
                continue;
            }
            let canonical = binding.canonical();
            if let Some(previous) = effective.insert(canonical.clone(), *action)
                && previous != *action
            {
                log::warn!(
                    "custom shortcut {} saved twice: {:?} replaces {:?}",
                    binding_display(&canonical),
                    action,
                    previous
                );
            }
        }
        effective
    }

    pub fn key_binds(&self) -> HashMap<KeyBind, Action> {
        let mut binds = HashMap::new();
        insert_shortcuts(self.defaults.0.iter(), &mut binds, false);
        insert_shortcuts(self.effective_custom().iter(), &mut binds, true);
        let reserved = reserved_bindings();
        insert_shortcuts(reserved.iter().map(|(b, a)| (b, a)), &mut binds, false);
        binds
    }

    pub fn bindings_for_action(&self, action: KeyBindAction) -> (Vec<ResolvedBinding>, bool) {
        let custom = self.effective_custom();
        let mut bindings = Vec::new();
        for (binding, reserved) in reserved_bindings() {
            if reserved == action {
                bindings.push(ResolvedBinding {
                    binding,
                    source: BindingSource::Reserved,
                });
            }
        }

        let mut changed = false;
        for (binding, default_action) in &self.defaults.0 {
            if *default_action != action || reserved_action(binding).is_some() {
                continue;
            }

            match custom.get(binding) {
                Some(KeyBindAction::Disable) => {
                    changed = true;
                }
                Some(custom_action) => {
                    if *custom_action == action {
                        bindings.push(ResolvedBinding {
                            binding: binding.clone(),
                            source: BindingSource::Custom,
                        });
                    }
                    // Mesmerize: a default key taken by another action is a change too, so the
                    // reset button shows (reset_action already gives the key back).
                    changed = true;
                }
                None => bindings.push(ResolvedBinding {
                    binding: binding.clone(),
                    source: BindingSource::Default,
                }),
            }
        }

        for (binding, custom_action) in &custom {
            if *custom_action == action
                && !bindings.iter().any(|resolved| resolved.binding == *binding)
            {
                bindings.push(ResolvedBinding {
                    binding: binding.clone(),
                    source: BindingSource::Custom,
                });
                changed = true;
            }
        }

        (bindings, changed)
    }

    pub fn action_for_binding(&self, binding: &Binding) -> Option<KeyBindAction> {
        if let Some(reserved) = reserved_action(binding) {
            return Some(reserved);
        }
        let binding = binding.canonical();
        if let Some(action) = self.effective_custom().get(&binding) {
            if *action == KeyBindAction::Disable {
                return None;
            }
            return Some(*action);
        }

        self.defaults.0.get(&binding).copied()
    }

    pub fn reset_action(&mut self, reset_action: KeyBindAction) {
        let defaults = &self.defaults;
        self.custom.0.retain(|binding, action| {
            if *action == reset_action {
                // Remove any matching bindings
                return false;
            }
            if let Some(default_action) = defaults.0.get(&binding.canonical())
                && *default_action == reset_action
            {
                // Remove binding that overrode a default
                return false;
            }
            true
        });
    }
}

pub fn action_label(action: KeyBindAction) -> String {
    match action {
        KeyBindAction::Disable => fl!("disable"),
        KeyBindAction::ClearScrollback => fl!("clear-scrollback"),
        KeyBindAction::Copy => fl!("copy"),
        KeyBindAction::CopyOrSigint => fl!("copy-or-sigint"),
        KeyBindAction::Find => fl!("find"),
        KeyBindAction::PaneFocusDown => fl!("focus-pane-down"),
        KeyBindAction::PaneFocusLeft => fl!("focus-pane-left"),
        KeyBindAction::PaneFocusRight => fl!("focus-pane-right"),
        KeyBindAction::PaneFocusUp => fl!("focus-pane-up"),
        KeyBindAction::PaneSplitHorizontal => fl!("split-horizontal"),
        KeyBindAction::PaneSplitVertical => fl!("split-vertical"),
        KeyBindAction::PaneToggleMaximized => fl!("pane-toggle-maximize"),
        KeyBindAction::Paste => fl!("paste"),
        KeyBindAction::PastePrimary => fl!("paste-primary"),
        KeyBindAction::PasswordManager => fl!("password-manager"),
        KeyBindAction::SelectAll => fl!("select-all"),
        KeyBindAction::Settings => fl!("settings"),
        KeyBindAction::TabActivate0 => fl!("tab-activate", number = 1),
        KeyBindAction::TabActivate1 => fl!("tab-activate", number = 2),
        KeyBindAction::TabActivate2 => fl!("tab-activate", number = 3),
        KeyBindAction::TabActivate3 => fl!("tab-activate", number = 4),
        KeyBindAction::TabActivate4 => fl!("tab-activate", number = 5),
        KeyBindAction::TabActivate5 => fl!("tab-activate", number = 6),
        KeyBindAction::TabActivate6 => fl!("tab-activate", number = 7),
        KeyBindAction::TabActivate7 => fl!("tab-activate", number = 8),
        KeyBindAction::TabActivate8 => fl!("tab-activate", number = 9),
        KeyBindAction::TabClose => fl!("close-tab"),
        KeyBindAction::TabNew => fl!("new-tab"),
        KeyBindAction::TabNext => fl!("next-tab"),
        KeyBindAction::TabPrev => fl!("previous-tab"),
        KeyBindAction::TabMoveLeft => fl!("move-tab-left"),
        KeyBindAction::TabMoveRight => fl!("move-tab-right"),
        KeyBindAction::ToggleFullscreen => fl!("toggle-fullscreen"),
        KeyBindAction::WindowClose => fl!("close-window"),
        KeyBindAction::WindowNew => fl!("new-window"),
        KeyBindAction::ZoomIn => fl!("zoom-in"),
        KeyBindAction::ZoomOut => fl!("zoom-out"),
        KeyBindAction::ZoomReset => fl!("zoom-reset"),
    }
}

pub struct ShortcutGroup {
    pub title: String,
    pub actions: Vec<KeyBindAction>,
}

pub fn shortcut_groups() -> Vec<ShortcutGroup> {
    let mut groups = Vec::new();
    groups.push(ShortcutGroup {
        title: fl!("shortcut-group-clipboard"),
        actions: vec![
            KeyBindAction::SelectAll,
            KeyBindAction::Copy,
            KeyBindAction::CopyOrSigint,
            KeyBindAction::Paste,
            KeyBindAction::PastePrimary,
            KeyBindAction::Find,
        ],
    });
    groups.push(ShortcutGroup {
        title: fl!("shortcut-group-tabs"),
        actions: vec![
            KeyBindAction::TabNew,
            KeyBindAction::TabClose,
            KeyBindAction::TabNext,
            KeyBindAction::TabPrev,
            KeyBindAction::TabMoveLeft,
            KeyBindAction::TabMoveRight,
            KeyBindAction::TabActivate0,
            KeyBindAction::TabActivate1,
            KeyBindAction::TabActivate2,
            KeyBindAction::TabActivate3,
            KeyBindAction::TabActivate4,
            KeyBindAction::TabActivate5,
            KeyBindAction::TabActivate6,
            KeyBindAction::TabActivate7,
            KeyBindAction::TabActivate8,
        ],
    });
    groups.push(ShortcutGroup {
        title: fl!("splits"),
        actions: vec![
            KeyBindAction::PaneSplitHorizontal,
            KeyBindAction::PaneSplitVertical,
            KeyBindAction::PaneToggleMaximized,
            KeyBindAction::PaneFocusLeft,
            KeyBindAction::PaneFocusRight,
            KeyBindAction::PaneFocusUp,
            KeyBindAction::PaneFocusDown,
        ],
    });
    groups.push(ShortcutGroup {
        title: fl!("shortcut-group-window"),
        actions: vec![
            KeyBindAction::WindowNew,
            KeyBindAction::WindowClose,
            KeyBindAction::ToggleFullscreen,
            KeyBindAction::Settings,
        ],
    });
    groups.push(ShortcutGroup {
        title: fl!("shortcut-group-zoom"),
        actions: vec![
            KeyBindAction::ZoomIn,
            KeyBindAction::ZoomOut,
            KeyBindAction::ZoomReset,
        ],
    });
    let mut other_actions = vec![KeyBindAction::ClearScrollback];
    #[cfg(feature = "password_manager")]
    other_actions.push(KeyBindAction::PasswordManager);
    groups.push(ShortcutGroup {
        title: fl!("shortcut-group-other"),
        actions: other_actions,
    });
    groups
}

pub fn binding_display(binding: &Binding) -> String {
    binding
        .to_key_bind()
        .map(|key_bind| key_bind.to_string())
        .unwrap_or_else(|| binding.key.clone())
}

pub fn binding_from_key(modifiers: Modifiers, key: Key) -> Option<Binding> {
    if is_modifier_only_key(&key) {
        return None;
    }
    let key = key_to_string(&key)?;
    let mut binding_modifiers = Vec::new();
    if modifiers.control() {
        binding_modifiers.push(ModifierName::Ctrl);
    }
    if modifiers.shift() {
        binding_modifiers.push(ModifierName::Shift);
    }
    if modifiers.alt() {
        binding_modifiers.push(ModifierName::Alt);
    }
    if modifiers.logo() {
        binding_modifiers.push(ModifierName::Super);
    }
    Some(Binding {
        modifiers: binding_modifiers,
        key,
    })
}

fn insert_shortcuts<'a>(
    shortcuts: impl Iterator<Item = (&'a Binding, &'a KeyBindAction)>,
    binds: &mut HashMap<KeyBind, Action>,
    allow_disable: bool,
) {
    for (binding, action) in shortcuts {
        let key_bind = match binding.canonical().to_key_bind() {
            Some(key_bind) => key_bind,
            None => {
                log::warn!("invalid key binding: {:?}", binding);
                continue;
            }
        };
        if allow_disable && *action == KeyBindAction::Disable {
            binds.remove(&key_bind);
            continue;
        }
        let Some(action) = action.to_action() else {
            log::warn!("unsupported shortcut action: {:?}", action);
            continue;
        };
        binds.insert(key_bind, action);
    }
}

fn fallback_shortcuts() -> Shortcuts {
    let mut shortcuts = BTreeMap::new();

    macro_rules! bind {
        ([$($modifier:ident),* $(,)?], $key:expr, $action:ident) => {{
            shortcuts.insert(
                Binding {
                    modifiers: vec![$(ModifierName::$modifier),*],
                    key: $key.to_string(),
                },
                KeyBindAction::$action,
            );
        }};
    }

    // Mesmerize desktop defaults (the owner's terminal set): conventional desktop shortcuts first.
    // Ctrl+A/F/T/W and friends take precedence over the shell's Emacs keys on purpose; Ctrl+C and
    // Ctrl+V are also reserved (see reserved_bindings), so custom shortcuts cannot change them.
    bind!([Ctrl], "A", SelectAll);
    bind!([Ctrl], "C", CopyOrSigint);
    bind!([Ctrl], "V", Paste);
    bind!([Ctrl], "F", Find);
    bind!([Ctrl], "T", TabNew);
    bind!([Ctrl], "W", TabClose);
    bind!([Shift], "F1", Settings);
    bind!([], "F11", ToggleFullscreen);

    // Ctrl+Tab and Ctrl+Shift+Tab cycle through tabs
    bind!([Ctrl], "Tab", TabNext);
    bind!([Ctrl, Shift], "Tab", TabPrev);

    // Zoom
    bind!([Ctrl], "0", ZoomReset);
    bind!([Ctrl], "-", ZoomOut);
    bind!([Ctrl], "=", ZoomIn);

    Shortcuts(shortcuts)
}

fn key_from_string(value: &str) -> Option<Key> {
    match value {
        "Backspace" => Some(Key::Named(Named::Backspace)),
        "Enter" => Some(Key::Named(Named::Enter)),
        "Escape" => Some(Key::Named(Named::Escape)),
        "Insert" => Some(Key::Named(Named::Insert)),
        "Delete" => Some(Key::Named(Named::Delete)),
        "Tab" => Some(Key::Named(Named::Tab)),
        "F1" => Some(Key::Named(Named::F1)),
        "F2" => Some(Key::Named(Named::F2)),
        "F3" => Some(Key::Named(Named::F3)),
        "F4" => Some(Key::Named(Named::F4)),
        "F5" => Some(Key::Named(Named::F5)),
        "F6" => Some(Key::Named(Named::F6)),
        "F7" => Some(Key::Named(Named::F7)),
        "F8" => Some(Key::Named(Named::F8)),
        "F9" => Some(Key::Named(Named::F9)),
        "F10" => Some(Key::Named(Named::F10)),
        "F11" => Some(Key::Named(Named::F11)),
        "F12" => Some(Key::Named(Named::F12)),
        "Home" => Some(Key::Named(Named::Home)),
        "End" => Some(Key::Named(Named::End)),
        "ArrowLeft" | "Left" => Some(Key::Named(Named::ArrowLeft)),
        "ArrowRight" | "Right" => Some(Key::Named(Named::ArrowRight)),
        "ArrowUp" | "Up" => Some(Key::Named(Named::ArrowUp)),
        "ArrowDown" | "Down" => Some(Key::Named(Named::ArrowDown)),
        "PageUp" => Some(Key::Named(Named::PageUp)),
        "PageDown" => Some(Key::Named(Named::PageDown)),
        "Space" | "space" => Some(Key::Character(" ".into())),
        _ if !value.is_empty() => Some(Key::Character(value.into())),
        _ => None,
    }
}

fn key_to_string(key: &Key) -> Option<String> {
    match key {
        Key::Character(c) => {
            if c == " " {
                Some("Space".to_string())
            } else if c.len() == 1 && c.chars().all(|ch| ch.is_ascii_alphabetic()) {
                Some(c.to_uppercase())
            } else {
                Some(c.to_string())
            }
        }
        Key::Named(named) => Some(format!("{named:?}")),
        _ => None,
    }
}

fn is_modifier_only_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            Named::Alt
                | Named::AltGraph
                | Named::CapsLock
                | Named::Control
                | Named::Fn
                | Named::FnLock
                | Named::NumLock
                | Named::ScrollLock
                | Named::Shift
                | Named::Symbol
                | Named::SymbolLock
                | Named::Meta
                | Named::Hyper
                | Named::Super
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding(modifiers: &[ModifierName], key: &str) -> Binding {
        Binding {
            modifiers: modifiers.to_vec(),
            key: key.to_string(),
        }
    }

    fn sorted(config: &ShortcutsConfig) -> Vec<String> {
        let mut binds: Vec<String> = config
            .key_binds()
            .into_iter()
            .map(|(key_bind, action)| format!("{key_bind:?} => {action:?}"))
            .collect();
        binds.sort();
        binds
    }

    /// Which actions a key press would run (any spelling of the key).
    fn actions_for(config: &ShortcutsConfig, modifiers: Modifiers, key: &str) -> Vec<Action> {
        config
            .key_binds()
            .into_iter()
            .filter(|(key_bind, _)| key_bind.matches(modifiers, &Key::Character(key.into()), None))
            .map(|(_, action)| action)
            .collect()
    }

    fn owner_file() -> Shortcuts {
        ron::from_str(include_str!("testdata/owner-shortcuts-2026-12-21.ron")).unwrap()
    }

    #[test]
    fn owner_file_resolves_to_the_shipped_defaults() {
        // The owner's saved custom shortcuts (2026-12-21) are the Mesmerize defaults, except that
        // their Ctrl+C = Copy entry (copy only, no SIGINT) gives way to the reserved copy-or-SIGINT.
        let owner = ShortcutsConfig::new(owner_file());
        let shipped = ShortcutsConfig::new(Shortcuts::default());
        assert_eq!(sorted(&owner), sorted(&shipped));
    }

    #[test]
    fn ctrl_c_and_ctrl_v_cannot_be_rebound_or_disabled() {
        let mut custom = BTreeMap::new();
        custom.insert(binding(&[ModifierName::Ctrl], "c"), KeyBindAction::Disable);
        custom.insert(binding(&[ModifierName::Ctrl], "C"), KeyBindAction::Copy);
        custom.insert(binding(&[ModifierName::Ctrl], "v"), KeyBindAction::Disable);
        custom.insert(binding(&[ModifierName::Ctrl], "V"), KeyBindAction::TabNew);
        let config = ShortcutsConfig::new(Shortcuts(custom));
        for key in ["c", "C"] {
            assert_eq!(
                actions_for(&config, Modifiers::CTRL, key),
                vec![Action::CopyOrSigint]
            );
        }
        for key in ["v", "V"] {
            assert_eq!(
                actions_for(&config, Modifiers::CTRL, key),
                vec![Action::Paste]
            );
        }
        let ctrl_c = binding(&[ModifierName::Ctrl], "c");
        assert_eq!(
            config.action_for_binding(&ctrl_c),
            Some(KeyBindAction::CopyOrSigint)
        );
        let (copy, _) = config.bindings_for_action(KeyBindAction::Copy);
        assert!(
            copy.is_empty(),
            "the ignored Ctrl+C = Copy entry must not be listed: {copy:?}"
        );
        let (paste, _) = config.bindings_for_action(KeyBindAction::Paste);
        assert_eq!(paste[0].source, BindingSource::Reserved);
    }

    #[test]
    fn a_captured_spelling_replaces_the_default_instead_of_doubling_it() {
        // Capture saves "T"; the default is the same key. One binding, the custom one, must remain.
        let mut custom = BTreeMap::new();
        custom.insert(binding(&[ModifierName::Ctrl], "T"), KeyBindAction::ZoomIn);
        let config = ShortcutsConfig::new(Shortcuts(custom));
        assert_eq!(
            actions_for(&config, Modifiers::CTRL, "t"),
            vec![Action::ZoomIn]
        );
        let lower = binding(&[ModifierName::Ctrl], "t");
        assert_eq!(
            config.action_for_binding(&lower),
            Some(KeyBindAction::ZoomIn)
        );
        let (tab_new, changed) = config.bindings_for_action(KeyBindAction::TabNew);
        assert!(tab_new.is_empty() && changed);
    }

    #[test]
    fn no_key_press_has_two_actions() {
        for config in [
            ShortcutsConfig::new(Shortcuts::default()),
            ShortcutsConfig::new(owner_file()),
        ] {
            let binds = config.key_binds();
            for (a, _) in &binds {
                let twins = binds
                    .keys()
                    .filter(|b| {
                        a.modifiers == b.modifiers
                            && format!("{:?}", a.key).eq_ignore_ascii_case(&format!("{:?}", b.key))
                    })
                    .count();
                assert_eq!(twins, 1, "{a:?} is bound more than once");
            }
        }
    }

    #[test]
    fn shipped_defaults() {
        let config = ShortcutsConfig::new(Shortcuts::default());
        let c = Modifiers::CTRL;
        for (key, action) in [
            ("a", Action::SelectAll),
            ("c", Action::CopyOrSigint),
            ("f", Action::Find),
            ("t", Action::TabNew),
            ("v", Action::Paste),
            ("w", Action::TabClose),
            ("-", Action::ZoomOut),
            ("=", Action::ZoomIn),
            ("0", Action::ZoomReset),
        ] {
            assert_eq!(actions_for(&config, c, key), vec![action], "Ctrl+{key}");
        }
        // The old Ctrl+Shift clipboard keys are gone: those key presses go to the program.
        for key in ["C", "V"] {
            assert!(
                actions_for(&config, c | Modifiers::SHIFT, key).is_empty(),
                "Ctrl+Shift+{key}"
            );
        }
        assert!(
            actions_for(&config, c, "u").is_empty(),
            "Ctrl+U stays with the shell"
        );
    }
}
