// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! The window only shows what is written down, and asks. It holds nothing an update needs.

use crate::{extras, request};
use cosmic::app::{Core, CosmicFlags, Settings, Task};
use cosmic::iced::{Alignment, Length, Size, Subscription};
use cosmic::widget::{self, button, icon, progress_bar};
use cosmic::{Application, ApplicationExt, Element, theme};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use updater_core::judge::Reason;
use updater_core::state::{self, End, Outcome, Paths, Status};
use updater_core::words::{self, Act, ExtraRun, Extras, Mark, Screen, Seen};

pub const APP_ID: &str = "net.mesmerize.Updater";
const NONE: &[u8] = include_bytes!("../../data/icons/mesmerize-update-none.svg");
const READY: &[u8] = include_bytes!("../../data/icons/mesmerize-update-ready.svg");

#[derive(Clone, Debug)]
pub struct Flags;
impl CosmicFlags for Flags {
    type SubCommand = String;
    type Args = Vec<String>;
}

pub fn run() -> cosmic::iced::Result {
    // Half of a 1080p screen at 200 % is 960 by 540: it has to fit there with the panel.
    let s = Settings::default().size(Size::new(620.0, 440.0)).size_limits(cosmic::iced::Limits::NONE.min_width(360.0).min_height(300.0));
    cosmic::app::run_single_instance::<App>(s, Flags)
}

pub struct App {
    core: Core,
    status: Status,
    history: Vec<Outcome>,
    extras: Extras,
    run: ExtraRun,
    seen: Seen,
    /// When "check" was asked for (clock, and the time of the check that was there before).
    asked: Option<(Instant, i64)>,
    /// An update was asked for and has not begun yet.
    starting: Option<Instant>,
    /// Something to say that is about this click only.
    note: Option<String>,
    details: bool,
    log: String,
    unneeded: Vec<String>,
    /// A low window (1080p at 200 %) gets a small picture, so that sentence and buttons are always seen.
    low: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Tick,
    Do(Act),
    Asked(Act, Result<bool, String>),
    Extras(Extras),
    Unneeded(Vec<String>),
    Details(bool),
    Copy,
}

fn background<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, m: impl Fn(T) -> Message + Send + 'static) -> Task<Message> {
    cosmic::task::future(async move {
        let r = tokio::task::spawn_blocking(f).await;
        match r { Ok(v) => m(v), Err(_) => Message::Tick }
    })
}

impl App {
    fn look(&mut self) {
        let was_working = self.status.working.is_some() || self.run == ExtraRun::Working;
        let new = state::status(&Paths::reader());
        if new.last != self.status.last || self.history.is_empty() { self.history = state::history(&Paths::reader()) }
        self.status = new;
        self.run = extras::running();
        let working = self.status.working.is_some() || self.run == ExtraRun::Working;
        if working { self.starting = None; self.seen = Seen::default(); self.note = None }
        if was_working && !working { self.seen.ended = true; self.extras = extras::known() }
        if self.starting.is_some_and(|s| s.elapsed() > Duration::from_secs(20)) { self.starting = None }
        if let Some((at, before)) = self.asked {
            let when = self.status.check.as_ref().map_or(0, |c| c.when);
            // The check writes down its answer; if its unit ended without one, waiting longer does not help.
            let over = when > before || at.elapsed() > Duration::from_secs(4) && !active("mesmerize-updater-check.service");
            if over { self.asked = None }
        }
        self.seen.checking = self.asked.is_some() || self.starting.is_some();
    }

    fn screen(&self) -> Screen {
        let mut s = words::screen(&self.status, &self.extras, self.run, self.seen, chrono::Local::now());
        if self.starting.is_some() && self.status.working.is_none() && self.run != ExtraRun::Working { s.say = "Starting the update.".into() }
        if let Some(n) = &self.note { s.more = n.clone() }
        s
    }

    fn details_text(&self) -> String {
        let mut t = String::new();
        let mut add = |title: &str, lines: Vec<String>| if !lines.is_empty() { t += &format!("{title}\n{}\n\n", lines.iter().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")) };
        if let Some(c) = &self.status.check {
            add("What is special", c.reasons.iter().flat_map(|r| reason(r).lines().map(String::from).collect::<Vec<_>>()).collect());
            add(&format!("Waiting ({})", c.plan.changes.len()), words::lines(&c.plan).into_iter().map(|(n, v)| format!("{n}  {v}")).collect());
            if let Some(p) = &c.problem { add("Looking for updates failed", vec![format!("{p:?}")]) }
        }
        add("Apps from Flatpak", self.extras.apps.iter().map(|(n, v)| format!("{n}  {v}")).collect());
        add("From the AUR (built by other people)", self.extras.others.iter().map(|(n, a, b)| format!("{n}  {a} → {b}")).collect());
        let files: Vec<String> = self.history.iter().flat_map(|o| o.new_settings.iter()).filter(|f| std::path::Path::new(f).exists()).cloned().collect();
        add("New versions of settings files (yours were kept)", files.iter().map(|f| {
            let careful = ["/etc/pam.d", "/etc/passwd", "/etc/shadow", "/etc/group", "/etc/fstab", "/etc/crypttab", "/etc/mkinitcpio", "/etc/default/", "/etc/limine", "/etc/sudoers"].iter().any(|c| f.starts_with(c));
            format!("{f}{}", if careful { "  (login, disk or start file: compare it before the next restart)" } else { "" })
        }).collect());
        if !self.unneeded.is_empty() {
            let mut l = vec![self.unneeded.join(", "), "To remove them, run mesmerize-update in a terminal; it asks first.".into()];
            add(&format!("Installed once for something else, not needed any more ({})", self.unneeded.len()), std::mem::take(&mut l));
        }
        add("History", self.history.iter().take(20).map(|o| {
            let end = match o.end { End::Done => "done", End::Untouched => "nothing changed", End::HalfWay => "stopped half way", End::BootTrouble => "closing steps failed" };
            format!("{}: {} programs, {end}{}", words::day(o.when, chrono::Local::now()), o.changes.len(), o.problem.as_ref().map(|p| format!(" ({p:?})")).unwrap_or_default())
        }).collect());
        add("Full output of the last update", self.log.lines().map(String::from).collect());
        if t.is_empty() { "Nothing yet.".into() } else { t.trim_end().into() }
    }

    fn start_details(&mut self) -> Task<Message> {
        self.details = true;
        // the end of it: a long text costs time to lay out, the whole is in the file
        let tail = |t: String, n: usize| { let l: Vec<&str> = t.lines().collect(); l[l.len().saturating_sub(n)..].join("\n") };
        self.log = self.history.first().filter(|o| !o.log.is_empty()).map(|o| format!("({})\n{}", o.log, tail(std::fs::read_to_string(Paths::reader().state.join("log/last-lines.txt")).unwrap_or_default(), 300))).unwrap_or_default();
        if let Ok(x) = std::fs::read_to_string(extras::log_file()) { if !x.trim().is_empty() { self.log += &format!("\n\nExtra apps:\n{}", tail(x, 200)) } }
        background(|| {
            let o = Command::new("pacman").arg("-Qtdq").stdin(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).lines().map(String::from).collect());
            o.unwrap_or_default()
        }, Message::Unneeded)
    }

    fn act(&mut self, a: Act) -> Task<Message> {
        self.note = None;
        let ask = |a: Act, args: Vec<String>| background(move || { let v: Vec<&str> = args.iter().map(String::as_str).collect(); request(&v) }, move |r| Message::Asked(a.clone(), r));
        match a {
            Act::Check => {
                extras::seen();
                self.seen = Seen::default();
                self.asked = Some((Instant::now(), self.status.check.as_ref().map_or(0, |c| c.when)));
                self.look();
                Task::batch([ask(Act::Check, vec!["check".into()]), background(extras::look, Message::Extras)])
            }
            Act::Install { ref id, other } => {
                self.starting = Some(Instant::now());
                let args = vec![if other { "install-other" } else { "install" }.to_string(), id.clone()];
                self.look();
                ask(a, args)
            }
            Act::Apps | Act::Others => {
                extras::seen();
                self.starting = Some(Instant::now());
                let what = if a == Act::Apps { "apps" } else { "others" };
                self.look();
                background(move || if extras::start(what) { Ok(true) } else { Err(String::new()) }, move |r| Message::Asked(a.clone(), r))
            }
            Act::OthersLater => { self.seen.others_later = true; Task::none() }
            Act::Later => { self.seen.later = true; Task::none() }
            Act::Restart => background(|| Command::new("systemctl").arg("reboot").output(), |r| match r {
                Ok(o) if o.status.success() => Message::Tick,
                _ => Message::Asked(Act::Restart, Err("no".into())),
            }),
            Act::Read(link) => { let _ = Command::new("xdg-open").arg(link).stdin(Stdio::null()).spawn(); Task::none() }
            Act::Details => self.start_details(),
        }
    }
}

fn active(unit: &str) -> bool {
    Command::new("systemctl").args(["is-active", "--quiet", unit]).status().is_ok_and(|s| s.success())
        || Command::new("systemctl").args(["show", "-P", "ActiveState", unit]).output().is_ok_and(|o| o.stdout.starts_with(b"activating"))
}

fn reason(r: &Reason) -> String {
    match r {
        Reason::News(n) => format!("Arch News: {} ({})", n.title, n.link),
        Reason::Removes(l) => l.iter().map(|(a, b)| match b { Some(b) => format!("{a} is replaced by {b}"), None => format!("{a} is removed") }).collect::<Vec<_>>().join("\n"),
        Reason::Other(l) => l.iter().map(|(r, n)| format!("{n} comes from the repository {r}")).collect::<Vec<_>>().join("\n"),
        Reason::Key(k) => k.clone(),
        Reason::Question(q) => format!("pacman asks:\n{q}"),
        Reason::Space { need, have, place } => format!("{place}: {need} MiB needed, {have} MiB free"),
        Reason::Blocked(_, t) => t.clone(),
    }
}

impl Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core { &self.core }
    fn core_mut(&mut self) -> &mut Core { &mut self.core }

    fn init(core: Core, _: Flags) -> (Self, Task<Message>) {
        let mut app = App { core, status: Status::default(), history: vec![], extras: extras::known(), run: ExtraRun::No, seen: Seen::default(), asked: None, starting: None,
            note: None, details: false, log: String::new(), unneeded: vec![], low: false };
        app.look();
        let title = app.core.main_window_id().map_or_else(Task::none, |id| app.set_window_title("Mesmerize Update".into(), id));
        app.set_header_title("Mesmerize Update".into());
        (app, Task::batch([title, background(extras::look, Message::Extras)]))
    }

    fn subscription(&self) -> Subscription<Message> {
        // quick while something moves, calm otherwise
        let ms = if self.status.working.is_some() || self.seen.checking || self.run == ExtraRun::Working { 400 } else { 2000 };
        cosmic::iced::time::every(Duration::from_millis(ms)).map(|_| Message::Tick)
    }

    fn on_window_resize(&mut self, _: cosmic::iced::window::Id, _: f32, height: f32) {
        self.low = height < 430.0;
    }

    fn on_escape(&mut self) -> Task<Message> {
        self.details = false;
        Task::none()
    }

    fn update(&mut self, m: Message) -> Task<Message> {
        match m {
            Message::Tick => self.look(),
            Message::Do(a) => return self.act(a),
            Message::Asked(a, r) => match r {
                // The apps go along with the same click; they do not touch the system's half.
                Ok(true) => if matches!(a, Act::Install { .. }) && !self.extras.apps.is_empty() { return background(|| extras::start("apps"), |_| Message::Tick) },
                Ok(false) => { self.starting = None; self.asked = None; self.look() }
                Err(e) => {
                    self.starting = None;
                    self.asked = None;
                    self.look();
                    self.note = Some(match a {
                        Act::Restart => "The restart was refused, probably by a program that is still busy.".into(),
                        _ if e.contains("changed since") => { return self.act(Act::Check) }
                        _ => "That could not be started. Please try again.".into(),
                    });
                }
            },
            Message::Extras(x) => self.extras = x,
            Message::Unneeded(u) => self.unneeded = u,
            Message::Details(true) => return self.start_details(),
            Message::Details(false) => self.details = false,
            Message::Copy => return cosmic::iced::clipboard::write(self.details_text()),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let sp = theme::spacing();
        if self.details {
            let head = widget::Row::new().spacing(sp.space_s).align_y(Alignment::Center)
                .push(button::standard("Back").on_press(Message::Details(false)))
                .push(widget::space::horizontal())
                .push(button::standard("Copy everything").on_press(Message::Copy));
            let text = widget::selectable_text::selectable_text(self.details_text()).font(cosmic::font::mono()).width(Length::Fill);
            return widget::Column::new().spacing(sp.space_s).padding([sp.space_xs, sp.space_m, sp.space_m, sp.space_m])
                .push(head).push(widget::scrollable(widget::container(text).padding([0, sp.space_s, 0, 0])).height(Length::Fill).width(Length::Fill)).into();
        }
        let s = self.screen();
        let big = if self.low { 56 } else { 96 };
        let picture: Element<_> = match s.mark {
            Mark::Good => icon::icon(icon::from_svg_bytes(NONE)).size(big).into(),
            Mark::Ready | Mark::Working => icon::icon(icon::from_svg_bytes(READY)).size(big).into(),
            Mark::Question => icon::from_name("dialog-question-symbolic").size(big - big / 6).icon().into(),
            Mark::Trouble => icon::from_name("dialog-warning-symbolic").size(big - big / 6).icon().into(),
        };
        let mut c = widget::Column::new().spacing(if self.low { sp.space_xs } else { sp.space_m }).align_x(Alignment::Center).max_width(560.0)
            .push(picture)
            .push(widget::text::title3(s.say).align_x(Alignment::Center));
        if !s.more.is_empty() { c = c.push(widget::text::body(s.more).size(16.0).align_x(Alignment::Center)) }
        if let Some(b) = s.bar {
            c = c.push(match b { Some(f) => progress_bar::determinate_linear(f), None => progress_bar::indeterminate_linear() }.width(Length::Fixed(360.0)).girth(8.0));
        }
        // The buttons stand outside of what scrolls: they are never out of sight.
        let middle = widget::container(widget::scrollable(widget::container(c).padding([0, sp.space_m]))).center(Length::Fill);
        let has_details = s.buttons.iter().any(|b| b.1 == Act::Details);
        let mut page = widget::Column::new().spacing(sp.space_xs).padding([0, sp.space_m, sp.space_s, sp.space_m]).align_x(Alignment::Center).push(middle);
        if !s.buttons.is_empty() {
            let mut row = widget::Row::new().spacing(sp.space_s);
            for (i, (label, act)) in s.buttons.into_iter().enumerate() {
                let main = i == 0 && !(s.mark == Mark::Good && act == Act::Check);
                let b = if main { button::suggested(label) } else { button::standard(label) };
                row = row.push(b.font_size(16).line_height(24).height(Length::Fixed(40.0)).padding([0, 20]).on_press(Message::Do(act)));
            }
            page = page.push(row);
        }
        // The same place with and without it, so nothing jumps.
        let foot: Element<_> = if has_details { widget::space::vertical().height(Length::Fixed(40.0)).into() } else { button::text("Details").font_size(16).on_press(Message::Details(true)).into() };
        page.push(widget::container(foot).height(Length::Fixed(40.0))).into()
    }
}
