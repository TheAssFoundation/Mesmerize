// SPDX-License-Identifier: GPL-3.0-only

//! Going on where another daemon left off: a login screen shows the video too, and the session's daemon takes over at
//! the frame that is on the display. All of it is optional and off without these arguments:
//!
//!   --source FILE     play FILE from the start, whatever the applet's settings say
//!   --at FILE         begin at the position in FILE (written by --publish)
//!   --publish FILE    keep the position of the frame on the display in FILE
//!   --remember FILE   keep the path of the current source in FILE

use std::{
    ffi::OsString,
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
    time::Duration,
};

/// Where a source was, and the size it was decoded at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub time: Duration,
    pub width: u32,
    pub height: u32,
}

impl Position {
    /// One line, always equally long, so that it can be overwritten in place.
    fn line(&self) -> String {
        format!("{:020} {:05} {:05}\n", self.time.as_nanos(), self.width, self.height)
    }

    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let time = Duration::from_nanos(words.next()?.parse().ok()?);
        let (width, height) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        ((1..=16384).contains(&width) && (1..=16384).contains(&height)).then_some(Position { time, width, height })
    }

    pub fn read(path: &Path) -> Option<Self> {
        Self::parse(&std::fs::read_to_string(path).ok()?)
    }
}

#[derive(Debug, Default)]
pub struct Options {
    pub source: Option<PathBuf>,
    pub at: Option<PathBuf>,
    pub publish: Option<PathBuf>,
    pub remember: Option<PathBuf>,
}

impl Options {
    pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Self, String> {
        let mut options = Options::default();
        let mut args = args;
        while let Some(arg) = args.next() {
            let slot = match arg.to_str() {
                Some("--source") => &mut options.source,
                Some("--at") => &mut options.at,
                Some("--publish") => &mut options.publish,
                Some("--remember") => &mut options.remember,
                _ => return Err(format!("unknown argument {arg:?}")),
            };
            *slot = Some(args.next().ok_or(format!("{arg:?} needs a file"))?.into());
        }
        Ok(options)
    }
}

/// Keeps the position in a file for as long as the daemon runs.
pub struct Publisher(std::fs::File);

impl Publisher {
    pub fn new(path: &Path) -> Option<Self> {
        std::fs::File::create(path)
            .inspect_err(|e| tracing::warn!("Cannot publish the position in {}: {e}", path.display()))
            .ok()
            .map(Publisher)
    }

    pub fn publish(&self, position: Position) {
        let _ = self.0.write_all_at(position.line().as_bytes(), 0);
    }
}

/// Write the path of the source to `file`, if it is not in there yet.
pub fn remember(file: &Path, source: &str) {
    if std::fs::read_to_string(file).is_ok_and(|old| old.trim_end_matches('\n') == source) {
        return;
    }
    let tmp = file.with_extension("new");
    let _ = file.parent().map(std::fs::create_dir_all);
    if let Err(e) = std::fs::write(&tmp, format!("{source}\n")).and_then(|()| std::fs::rename(&tmp, file)) {
        tracing::warn!("Cannot keep the source in {}: {e}", file.display());
    }
}

/// The compositor, which may still be starting. A service that starts together with the session does not know the
/// name of its socket yet: then it is the one in the runtime directory that answers.
pub fn connect() -> Result<wayland_client::Connection, wayland_client::ConnectError> {
    let named = std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("WAYLAND_SOCKET").is_some();
    let mut tries = 0;
    loop {
        let result = wayland_client::Connection::connect_to_env();
        if result.is_ok() || tries >= 1000 {
            return result;
        }
        if !named
            && let Some(stream) = std::env::var_os("XDG_RUNTIME_DIR").and_then(|dir| {
                (0..10)
                    .map(|n| Path::new(&dir).join(format!("wayland-{n}")))
                    .find_map(|path| std::os::unix::net::UnixStream::connect(path).ok())
            })
            && let Ok(conn) = wayland_client::Connection::from_socket(stream)
        {
            return Ok(conn);
        }
        tries += 1;
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_survives_the_file_and_rubbish_does_not() {
        let position = Position { time: Duration::from_millis(83_417), width: 2560, height: 1440 };
        assert_eq!(Position::parse(&position.line()), Some(position));
        assert_eq!(position.line().len(), Position { time: Duration::ZERO, width: 1, height: 1 }.line().len());
        for bad in ["", "12", "12 0 1440", "12 2560 99999", "x 1 1"] {
            assert_eq!(Position::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn arguments() {
        let parse = |args: &[&str]| Options::parse(args.iter().map(OsString::from));
        assert!(parse(&[]).unwrap().source.is_none());
        let options = parse(&["--source", "/a b.mp4", "--at", "/run/p"]).unwrap();
        assert_eq!((options.source, options.at), (Some("/a b.mp4".into()), Some("/run/p".into())));
        assert!(parse(&["--source"]).is_err() && parse(&["--loud"]).is_err());
    }

    #[test]
    fn the_source_is_written_once() {
        let file = std::env::temp_dir().join(format!("flux-remember-{}", std::process::id()));
        remember(&file, "/v/ä 1.mp4");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "/v/ä 1.mp4\n");
        let written = std::fs::metadata(&file).unwrap().modified().unwrap();
        remember(&file, "/v/ä 1.mp4");
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), written);
        std::fs::remove_file(file).unwrap();
    }
}
