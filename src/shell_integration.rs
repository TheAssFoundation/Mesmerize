// SPDX-License-Identifier: GPL-3.0-only

//! Starts bash and zsh with the Mesmerize shell-integration files, so the terminal
//! receives OSC 133 command marks without the user changing any rc file.
//!
//! Only the default shell is touched. A shell the user configured with arguments or a
//! profile command is left exactly as it is, and so is any shell other than bash or zsh.

use alacritty_terminal::tty;
use std::{
    collections::HashMap,
    env,
    path::{Path, PathBuf},
};

/// Where the packaged integration files live.
pub const PACKAGED_DIR: &str = "/usr/share/mesmerize/shell-integration";

/// What to change for the child shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Start `program` with these arguments instead of the default shell.
    Bash { program: String, args: Vec<String> },
    /// Keep the shell and set these environment variables for it.
    Zsh { env: Vec<(String, String)> },
}

/// Decides how to start the shell. Pure, so it can be tested without a pty.
///
/// `shell_env` is `$SHELL`; `user_zdotdir` is `$ZDOTDIR` if set; `home` is `$HOME`.
pub fn plan(shell_env: &str, integration_dir: &Path, user_zdotdir: Option<&str>, home: &str) -> Option<Plan> {
    let name = Path::new(shell_env).file_name()?.to_str()?;
    match name {
        "bash" => Some(Plan::Bash {
            program: shell_env.to_owned(),
            args: vec![
                "--init-file".to_owned(),
                integration_dir.join("bash.sh").display().to_string(),
                "-i".to_owned(),
            ],
        }),
        "zsh" => {
            let user = user_zdotdir.filter(|d| !d.is_empty()).unwrap_or(home);
            Some(Plan::Zsh {
                env: vec![
                    ("ZDOTDIR".to_owned(), integration_dir.join("zsh").display().to_string()),
                    ("MESMERIZE_USER_ZDOTDIR".to_owned(), user.to_owned()),
                ],
            })
        }
        _ => None,
    }
}

/// The integration folder to use: `MESMERIZE_SHELL_INTEGRATION_DIR` for development and
/// tests, otherwise the packaged folder. `None` if the files are not installed.
fn integration_dir() -> Option<PathBuf> {
    let dir = env::var_os("MESMERIZE_SHELL_INTEGRATION_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(PACKAGED_DIR));
    dir.join("bash.sh").is_file().then_some(dir)
}

/// Changes `options` so a new default shell reports command marks. Does nothing when the
/// user configured a shell command, or when the integration files are missing.
pub fn apply(options: &mut tty::Options) {
    if options.shell.is_some() {
        return;
    }
    let Some(dir) = integration_dir() else {
        return;
    };
    let shell_env = env::var("SHELL").unwrap_or_default();
    let user_zdotdir = env::var("ZDOTDIR").ok();
    let home = env::var("HOME").unwrap_or_default();
    match plan(&shell_env, &dir, user_zdotdir.as_deref(), &home) {
        Some(Plan::Bash { program, args }) => {
            options.shell = Some(tty::Shell::new(program, args));
        }
        Some(Plan::Zsh { env }) => {
            let vars: HashMap<String, String> = env.into_iter().collect();
            options.env.extend(vars);
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bash_gets_init_file_and_interactive_flag() {
        let p = plan("/usr/bin/bash", Path::new("/usr/share/mesmerize/shell-integration"), None, "/home/u");
        assert_eq!(
            p,
            Some(Plan::Bash {
                program: "/usr/bin/bash".to_owned(),
                args: vec![
                    "--init-file".to_owned(),
                    "/usr/share/mesmerize/shell-integration/bash.sh".to_owned(),
                    "-i".to_owned(),
                ],
            })
        );
    }

    #[test]
    fn zsh_keeps_user_zdotdir_and_points_zdotdir_at_shim() {
        let p = plan("/usr/bin/zsh", Path::new("/x"), Some("/home/u/.config/zsh"), "/home/u");
        assert_eq!(
            p,
            Some(Plan::Zsh {
                env: vec![
                    ("ZDOTDIR".to_owned(), "/x/zsh".to_owned()),
                    ("MESMERIZE_USER_ZDOTDIR".to_owned(), "/home/u/.config/zsh".to_owned()),
                ],
            })
        );
    }

    #[test]
    fn zsh_without_zdotdir_uses_home() {
        let p = plan("/bin/zsh", Path::new("/x"), Some(""), "/home/u");
        match p {
            Some(Plan::Zsh { env }) => assert!(env.contains(&("MESMERIZE_USER_ZDOTDIR".to_owned(), "/home/u".to_owned()))),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn other_shells_are_left_alone() {
        assert_eq!(plan("/usr/bin/fish", Path::new("/x"), None, "/home/u"), None);
        assert_eq!(plan("", Path::new("/x"), None, "/home/u"), None);
    }
}
