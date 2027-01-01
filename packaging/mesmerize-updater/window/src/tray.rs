// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! The icon in the panel: one shape for "nothing to do", another for "ready". A click opens the window. It tells about
//! each set of updates once.

use crate::extras;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use updater_core::{state::{self, Paths}, words::{self, Act, Mark, Screen}};

pub fn open() {
    let me = std::env::current_exe().unwrap_or_else(|_| "/usr/bin/mesmerize-updater".into());
    if let Ok(mut c) = Command::new(me).stdin(Stdio::null()).spawn() { std::thread::spawn(move || c.wait()); }
}

struct Icon { ready: bool, say: String }

impl ksni::Tray for Icon {
    fn id(&self) -> String { "mesmerize-updater".into() }
    fn title(&self) -> String { "Mesmerize Update".into() }
    fn icon_name(&self) -> String { if self.ready { "mesmerize-update-ready-symbolic" } else { "mesmerize-update-none-symbolic" }.into() }
    fn tool_tip(&self) -> ksni::ToolTip { ksni::ToolTip { title: "Mesmerize Update".into(), description: self.say.clone(), ..Default::default() } }
    fn activate(&mut self, _x: i32, _y: i32) { open() }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem { label: self.say.clone(), enabled: false, ..Default::default() }.into(),
            StandardItem { label: "Open Mesmerize Update".into(), activate: Box::new(|_| open()), ..Default::default() }.into(),
            StandardItem { label: "Check again".into(), activate: Box::new(|_| { std::thread::spawn(|| crate::request(&["check"])); }), ..Default::default() }.into(),
        ]
    }
}

fn now(x: &words::Extras) -> (Screen, String) {
    let s = state::status(&Paths::reader());
    let sc = words::screen(&s, x, extras::running(), Default::default(), chrono::Local::now());
    let id = s.check.as_ref().map(|c| c.id.clone()).unwrap_or_default();
    (sc, format!("{id} {} {}", x.apps.len(), x.others.len()))
}

pub fn run() -> i32 {
    use ksni::blocking::TrayMethods;
    let mut x = extras::known();
    let (sc, _) = now(&x);
    let mut told: String = std::fs::read_to_string(told_file()).unwrap_or_default();
    let icon = Icon { ready: sc.mark != Mark::Good, say: sc.say };
    let Ok(h) = icon.assume_sni_available(true).spawn() else { eprintln!("no panel takes the icon"); return 1 };
    let mut looked: Option<Instant> = None;
    loop {
        // the apps of this person, at start (not in the first rush of it) and every 6 hours, as root's half does
        if looked.is_none_or(|l| l.elapsed() > Duration::from_secs(6 * 3600)) {
            if looked.is_none() { std::thread::sleep(Duration::from_secs(20)) }
            looked = Some(Instant::now());
            x = extras::look();
        } else {
            x = extras::known(); // the window may have looked
        }
        let (sc, set) = now(&x);
        let say = sc.say.clone();
        let waits = sc.buttons.iter().any(|b| matches!(b.1, Act::Install { .. } | Act::Apps | Act::Others | Act::Read(_)));
        if h.update(|i| { i.ready = !matches!(sc.mark, Mark::Good); i.say = say }).is_none() { return 0 }
        if waits && set != told {
            told = set;
            let _ = std::fs::write(told_file(), &told);
            notify(&sc);
        }
        std::thread::sleep(Duration::from_secs(20));
    }
}

fn told_file() -> std::path::PathBuf { extras::log_file().with_file_name("told") }

fn notify(s: &Screen) {
    let (say, more) = (s.say.clone(), s.more.clone());
    std::thread::spawn(move || {
        let o = Command::new("notify-send").args(["--app-name=Mesmerize Update", "--icon=mesmerize-update-ready", "--hint=string:desktop-entry:net.mesmerize.Updater",
            "--action=default=Open", &say, &more]).stdin(Stdio::null()).output();
        if o.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "default") { open() }
    });
}
