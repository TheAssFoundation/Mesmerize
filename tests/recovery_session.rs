// SPDX-License-Identifier: GPL-3.0-only
//! Fault injection against the real cosmic-session binary, in isolation: a
//! private session bus without service activation, a stand-in compositor and
//! stand-in components (tests/support/fake.rs), private state folders.
//!
//!   cargo test --no-default-features --features fault-injection
//!
//! `--no-default-features` matters: with the systemd feature the binary would
//! start and stop the user's real cosmic-session.target.
#![cfg(feature = "fault-injection")]

#[cfg(feature = "systemd")]
compile_error!("the recovery session tests must be built with --no-default-features");

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const COMPONENTS: [&str; 13] = [
	"cosmic-settings-daemon",
	"cosmic-notifications",
	"cosmic-panel",
	"cosmic-app-library",
	"cosmic-launcher",
	"cosmic-workspaces",
	"cosmic-osd",
	"cosmic-osk",
	"cosmic-bg",
	"cosmic-greeter",
	"cosmic-files-applet",
	"cosmic-idle",
	"mesmerize-widgets",
];

/// Short times so that a test takes seconds; the same code paths as the
/// defaults.
const POLICY: &str = r#"{
	"restart_budget": 3,
	"backoff_base_ms": 100,
	"backoff_cap_ms": 800,
	"healthy_reset_ms": 1500,
	"unverified_reset_ms": 2500,
	"quarantine_retry_ms": 4000,
	"quarantine_retry_cap_ms": 8000,
	"ready_timeout_ms": 3000,
	"stop_timeout_ms": 1000,
	"probe_interval_ms": 200,
	"probe_timeout_ms": 300,
	"probe_failures": 3,
	"prolonged_recovery_ms": 2500,
	"binary_poll_ms": 300
}"#;

struct Session {
	dir: PathBuf,
	/// Folder of the bus socket. Kept short and apart from `dir`: a socket
	/// path may be at most 107 bytes, and TMPDIR can be long.
	bus_dir: PathBuf,
	bus: Child,
	bus_address: String,
	session: Option<Child>,
}

impl Session {
	/// Lay out the private world; `prepare` may change it before the start.
	fn start_with(test: &str, prepare: impl FnOnce(&Path)) -> Self {
		let dir = std::env::temp_dir().join(format!(
			"mz-recovery-{test}-{}-{}",
			std::process::id(),
			std::time::SystemTime::now()
				.duration_since(std::time::UNIX_EPOCH)
				.unwrap()
				.as_nanos()
		));
		for sub in ["bin", "behave", "state", "home", "run"] {
			std::fs::create_dir_all(dir.join(sub)).unwrap();
		}
		let fake = env!("CARGO_BIN_EXE_recovery-fake");
		for name in COMPONENTS.iter().chain(["fake-comp"].iter()) {
			std::os::unix::fs::symlink(fake, dir.join("bin").join(name)).unwrap();
		}
		std::fs::write(dir.join("policy.json"), POLICY).unwrap();
		static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
		let bus_dir = PathBuf::from(format!(
			"/tmp/mzr-{}-{}",
			std::process::id(),
			NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
		));
		std::fs::create_dir(&bus_dir).unwrap();
		std::fs::set_permissions(
			&bus_dir,
			std::os::unix::fs::PermissionsExt::from_mode(0o700),
		)
		.unwrap();
		// A session bus that can start nothing by itself.
		std::fs::write(
			dir.join("bus.conf"),
			format!(
				r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir={}</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>"#,
				bus_dir.display()
			),
		)
		.unwrap();
		prepare(&dir);

		let mut bus = Command::new("dbus-daemon")
			.arg(format!("--config-file={}", dir.join("bus.conf").display()))
			.args(["--nofork", "--print-address=1"])
			.stdin(Stdio::null())
			.stdout(Stdio::piped())
			.stderr(Stdio::null())
			.spawn()
			.expect("dbus-daemon");
		let mut bus_address = String::new();
		std::io::BufRead::read_line(
			&mut std::io::BufReader::new(bus.stdout.take().unwrap()),
			&mut bus_address,
		)
		.unwrap();
		let bus_address = bus_address.trim().to_string();
		assert!(
			bus_address.starts_with("unix:"),
			"bus address: {bus_address}"
		);

		let mut me = Self {
			dir,
			bus_dir,
			bus,
			bus_address,
			session: None,
		};
		me.launch();
		me
	}

	fn start(test: &str) -> Self {
		let me = Self::start_with(test, |_| {});
		me.wait_all_ready();
		me
	}

	fn launch(&mut self) {
		let log = std::fs::File::create(self.dir.join("session.log")).unwrap();
		let session = Command::new(env!("CARGO_BIN_EXE_cosmic-session"))
			.arg("fake-comp")
			.env_clear()
			// Only the stand-ins: nothing installed on this machine may be
			// started by the session under test.
			.env("PATH", self.dir.join("bin"))
			.env("HOME", self.dir.join("home"))
			.env("XDG_STATE_HOME", self.dir.join("state"))
			.env("XDG_RUNTIME_DIR", self.dir.join("run"))
			.env("DBUS_SESSION_BUS_ADDRESS", &self.bus_address)
			.env("FAULT_DIR", &self.dir)
			.env("MESMERIZE_RECOVERY_POLICY", self.dir.join("policy.json"))
			.env("NO_COLOR", "1")
			.envs(self.dir.join("safe").exists().then_some(("MESMERIZE_SAFE_MODE", "1")))
			.stdin(Stdio::null())
			.stdout(log.try_clone().unwrap())
			.stderr(log)
			.spawn()
			.expect("cosmic-session");
		self.session = Some(session);
	}

	fn ledger_path(&self) -> PathBuf {
		self.dir.join("state/mesmerize/recovery/ledger.json")
	}

	fn ledger(&self) -> Value {
		std::fs::read_to_string(self.ledger_path())
			.ok()
			.and_then(|text| serde_json::from_str(&text).ok())
			.unwrap_or(Value::Null)
	}

	fn service(&self, id: &str) -> Value {
		self.ledger()["services"]
			.as_array()
			.and_then(|all| all.iter().find(|s| s["id"] == id).cloned())
			.unwrap_or(Value::Null)
	}

	fn pid(&self, id: &str) -> i32 {
		self.service(id)["pid"].as_i64().unwrap_or(0) as i32
	}

	fn history(&self) -> Vec<Value> {
		self.ledger()["history"]
			.as_array()
			.cloned()
			.unwrap_or_default()
	}

	/// Lines of the stand-ins' start log for one name.
	fn starts(&self, name: &str) -> Vec<String> {
		std::fs::read_to_string(self.dir.join("starts.log"))
			.unwrap_or_default()
			.lines()
			.filter(|line| line.split(' ').next() == Some(name))
			.map(str::to_string)
			.collect()
	}

	fn session_log(&self) -> String {
		std::fs::read_to_string(self.dir.join("session.log")).unwrap_or_default()
	}

	#[track_caller]
	fn wait(&self, what: &str, timeout_ms: u64, done: impl Fn(&Self) -> bool) -> Duration {
		let begin = Instant::now();
		while begin.elapsed() < Duration::from_millis(timeout_ms) {
			if done(self) {
				return begin.elapsed();
			}
			std::thread::sleep(Duration::from_millis(10));
		}
		panic!(
			"timed out waiting for: {what}\n--- ledger services ---\n{}\n--- session log (tail) ---\n{}",
			self.ledger()["services"]
				.as_array()
				.map(|all| all
					.iter()
					.map(|s| format!(
						"{} desired={} phase={} health={} pid={} failures={} probe_failures={}",
						s["id"],
						s["desired"],
						s["phase"],
						s["health"],
						s["pid"],
						s["failures"],
						s["consecutive_probe_failures"]
					))
					.collect::<Vec<_>>()
					.join("\n"))
				.unwrap_or_default(),
			self.session_log()
				.lines()
				.rev()
				.take(40)
				.collect::<Vec<_>>()
				.into_iter()
				.rev()
				.collect::<Vec<_>>()
				.join("\n")
		);
	}

	fn is_ready(&self, id: &str) -> bool {
		let s = self.service(id);
		s["phase"] == "ready" && (s["probe"] == "none" || s["health"] == "healthy")
	}

	#[track_caller]
	fn wait_all_ready(&self) {
		self.wait("all components ready", 15_000, |s| {
			COMPONENTS.iter().all(|id| s.is_ready(id))
		});
	}

	fn behave(&self, name: &str, text: &str) {
		std::fs::write(self.dir.join("behave").join(name), text).unwrap();
	}

	fn behave_well(&self, name: &str) {
		_ = std::fs::remove_file(self.dir.join("behave").join(name));
	}

	fn call(&self, method: &str, service: &str) -> String {
		let output = Command::new("busctl")
			.arg(format!("--address={}", self.bus_address))
			.args([
				"call",
				"net.mesmerize.Recovery1",
				"/net/mesmerize/Recovery1",
				"net.mesmerize.Recovery1",
				method,
				"s",
				service,
			])
			.output()
			.expect("busctl");
		String::from_utf8_lossy(&output.stdout).trim().to_string()
	}

	/// Ask the session to end the way logout does, and wait for it.
	fn end(&mut self) -> std::process::ExitStatus {
		let mut session = self.session.take().expect("session running");
		signal(session.id() as i32, "TERM");
		let begin = Instant::now();
		loop {
			if let Some(status) = session.try_wait().unwrap() {
				return status;
			}
			assert!(
				begin.elapsed() < Duration::from_secs(15),
				"session did not end"
			);
			std::thread::sleep(Duration::from_millis(20));
		}
	}
}

impl Drop for Session {
	fn drop(&mut self) {
		if let Some(mut session) = self.session.take() {
			signal(session.id() as i32, "TERM");
			let begin = Instant::now();
			while session.try_wait().ok().flatten().is_none() {
				if begin.elapsed() > Duration::from_secs(5) {
					_ = session.kill();
					_ = session.wait();
					break;
				}
				std::thread::sleep(Duration::from_millis(20));
			}
		}
		_ = self.bus.kill();
		_ = self.bus.wait();
		_ = std::fs::remove_dir_all(&self.bus_dir);
		if std::thread::panicking() {
			eprintln!("test folder kept: {}", self.dir.display());
		} else {
			_ = std::fs::remove_dir_all(&self.dir);
		}
	}
}

fn signal(pid: i32, name: &str) {
	assert!(pid > 1, "no pid to signal");
	let status = Command::new("kill")
		.arg(format!("-{name}"))
		.arg(pid.to_string())
		.status()
		.unwrap();
	assert!(status.success(), "kill -{name} {pid}");
}

/// End a stand-in with SIGSEGV. Rust's runtime catches the first SIGSEGV to
/// tell a stack overflow from other faults and, for one sent from outside,
/// only resets the handler; the second one ends the process with signal 11.
fn segv(pid: i32) {
	signal(pid, "SEGV");
	std::thread::sleep(Duration::from_millis(30));
	if alive(pid) {
		_ = Command::new("kill")
			.arg("-SEGV")
			.arg(pid.to_string())
			.status();
	}
}

fn alive(pid: i32) -> bool {
	// A zombie is not alive.
	std::fs::read_to_string(format!("/proc/{pid}/stat"))
		.map(|stat| !stat.contains(") Z "))
		.unwrap_or(false)
}

fn last_failure(s: &Session, id: &str) -> Value {
	s.history()
		.into_iter()
		.rev()
		.find(|r| r["service"] == id)
		.unwrap_or(Value::Null)
}

/// The widgets are optional: supervised where installed, and like the others
/// brought back after a crash, a kill, an exit nobody asked for and a hang.
#[test]
fn desktop_widgets_are_protected() {
	let s = Session::start("widgets");
	for how in ["KILL", "ABRT", "TERM"] {
		let pid = s.pid("mesmerize-widgets");
		signal(pid, how);
		s.wait("the widgets back", 5_000, |s| {
			s.pid("mesmerize-widgets") != pid && s.is_ready("mesmerize-widgets")
		});
	}
	drop(s);
	let s = Session::start("widgets-hang");
	let pid = s.pid("mesmerize-widgets");
	signal(pid, "STOP");
	s.wait("a new one after the hang", 10_000, |s| {
		let new = s.service("mesmerize-widgets");
		new["pid"] != pid && new["health"] == "healthy"
	});
	drop(s);
	let s = Session::start_with("no-widgets", |dir| {
		std::fs::remove_file(dir.join("bin/mesmerize-widgets")).unwrap();
	});
	assert!(!s.ledger().to_string().contains("mesmerize-widgets"));
	drop(s);
	let s = Session::start_with("safe-mode", |dir| {
		std::fs::write(dir.join("safe"), "").unwrap();
	});
	assert!(!s.ledger().to_string().contains("mesmerize-widgets"));
}

#[test]
fn startup_brings_everything_up_with_honest_states() {
	let s = Session::start("startup");
	for id in COMPONENTS {
		let service = s.service(id);
		assert_eq!(service["desired"], "running", "{id}");
		assert_eq!(service["phase"], "ready", "{id}");
		assert_eq!(service["failures"], 0, "{id}");
		// No probe declared: ready, and health honestly unverified.
		if service["probe"] == "none" {
			assert_eq!(service["health"], "unverified", "{id}");
		} else {
			assert_eq!(service["health"], "healthy", "{id}");
		}
		assert_eq!(s.starts(id).len(), 1, "{id} started more than once");
		assert!(s.starts(id)[0].contains("wayland=fake-wayland-0"), "{id}");
	}
	// The on-request screen reader is known, wanted stopped, not started.
	assert_eq!(s.service("screen-reader")["desired"], "stopped");
	assert_eq!(s.service("screen-reader")["pid"], Value::Null);
	// Panel and notifications each got a live end of the socket pair.
	assert!(s.starts("cosmic-panel")[0].contains(":open"));
	assert!(
		s.starts("cosmic-notifications")
			.last()
			.unwrap()
			.contains(":open")
	);
	assert_eq!(s.starts("fake-comp").len(), 1);
	assert_eq!(s.ledger()["external"][0]["available"], true);
	assert!(s.history().is_empty());
}

#[test]
fn crash_is_recovered_recorded_and_stays_local() {
	let s = Session::start("crash");
	let before: Vec<i32> = COMPONENTS.iter().map(|id| s.pid(id)).collect();
	let old = s.pid("cosmic-osd");
	s.behave("cosmic-osd", "stderr about to be killed by the test");
	segv(old);
	let took = s.wait("cosmic-osd recovered", 5_000, |s| {
		s.pid("cosmic-osd") != old && s.is_ready("cosmic-osd")
	});
	let record = last_failure(&s, "cosmic-osd");
	assert_eq!(record["class"], "crash");
	assert_eq!(record["signal"], 11);
	assert_eq!(record["exit_code"], Value::Null);
	assert_eq!(record["pid"], old);
	assert_eq!(record["attempt"], 1);
	s.wait("recovery written to the record", 3_000, |s| {
		last_failure(s, "cosmic-osd")["recovered"]["verified"] == true
	});
	println!(
		"MEASURED crash: observed back in {} ms; ledger recovery duration {} ms",
		took.as_millis(),
		last_failure(&s, "cosmic-osd")["recovered"]["duration_ms"]
	);
	// Nobody else was restarted.
	for (id, pid) in COMPONENTS.iter().zip(before) {
		if *id != "cosmic-osd" {
			assert_eq!(s.pid(id), pid, "{id} was disturbed");
			assert_eq!(s.starts(id).len(), 1, "{id}");
		}
	}
	assert_eq!(s.history().len(), 1);
}

#[test]
fn clean_exit_and_outside_sigterm_are_not_taken_for_intent() {
	let s = Session::start("intent");
	// A component that leaves with status 0 by itself.
	let old = s.pid("cosmic-launcher");
	s.behave("cosmic-launcher", "exit 0 after 300");
	signal(old, "KILL");
	s.wait("launcher exits 0 on its own", 5_000, |s| {
		last_failure(s, "cosmic-launcher")["class"] == "unexpected_clean_exit"
	});
	s.behave_well("cosmic-launcher");
	s.wait("launcher back", 5_000, |s| s.is_ready("cosmic-launcher"));
	assert_eq!(s.service("cosmic-launcher")["desired"], "running");

	// SIGTERM that the supervisor did not send.
	let old = s.pid("cosmic-idle");
	signal(old, "TERM");
	s.wait("idle back", 5_000, |s| {
		s.pid("cosmic-idle") != old && s.is_ready("cosmic-idle")
	});
	let record = last_failure(&s, "cosmic-idle");
	assert_eq!(record["class"], "external_termination");
	assert_eq!(record["signal"], 15);
}

#[test]
fn hang_is_seen_reported_and_cleared() {
	let s = Session::start("hang");
	let pid = s.pid("cosmic-launcher");
	signal(pid, "STOP");
	let took = s.wait("launcher degraded", 6_000, |s| {
		s.service("cosmic-launcher")["health"] == "degraded"
	});
	println!("MEASURED hang: seen after {} ms", took.as_millis());
	// Declared "report only": it is not killed, and nothing is booked as failed.
	assert_eq!(s.pid("cosmic-launcher"), pid);
	assert!(s.history().is_empty());
	assert!(s.session_log().contains("cosmic-launcher is not responding"));
	signal(pid, "CONT");
	s.wait("launcher healthy again", 6_000, |s| {
		s.service("cosmic-launcher")["health"] == "healthy"
	});
	assert!(s.session_log().contains("cosmic-launcher is working again"));
	assert_eq!(s.pid("cosmic-launcher"), pid);
}

#[test]
fn hanging_keyboard_is_started_again() {
	let s = Session::start("osk-hang");
	let pid = s.pid("cosmic-osk");
	signal(pid, "STOP");
	s.wait("a new keyboard", 15_000, |s| {
		let new = s.service("cosmic-osk");
		new["pid"].as_i64().is_some_and(|p| p != i64::from(pid)) && new["health"] == "healthy"
	});
	assert_eq!(last_failure(&s, "cosmic-osk")["class"], "hang");
	assert!(!alive(pid));
}

#[test]
fn overgrown_keyboard_is_stopped_and_started_again_and_nothing_else_is() {
	let s = Session::start("osk-memory");
	let others = s.pid("cosmic-launcher");
	let first = s.pid("cosmic-osk");
	// The next one takes 900 MiB; the limit is 768.
	s.behave("cosmic-osk", "grow 900");
	signal(first, "KILL");
	let took = s.wait("the overgrown one noticed", 20_000, |s| {
		s.history().iter().any(|f| f["class"] == "overgrown")
	});
	println!("MEASURED overgrown: stopped after {} ms", took.as_millis());
	s.behave("cosmic-osk", "");
	let failure = last_failure(&s, "cosmic-osk");
	assert!(failure["evidence"][0].as_str().unwrap().contains("MiB of memory"), "{failure}");
	s.wait("a keyboard of normal size", 30_000, |s| {
		s.service("cosmic-osk")["health"] == "healthy"
	});
	assert_eq!(s.pid("cosmic-launcher"), others);
}

#[test]
fn crash_loop_is_quarantined_then_retried_on_request() {
	let s = Session::start("loop");
	s.behave("cosmic-workspaces", "stderr config is broken\nexit 78");
	signal(s.pid("cosmic-workspaces"), "KILL");
	s.wait("quarantined", 10_000, |s| {
		s.service("cosmic-workspaces")["phase"] == "quarantined"
	});
	let service = s.service("cosmic-workspaces");
	// Still enabled.
	assert_eq!(service["desired"], "running");
	assert_eq!(service["failures"], 4);
	assert_eq!(service["last_failure_class"], "configuration_failure");
	// First start + restart budget, then it stops trying.
	let starts = s.starts("cosmic-workspaces").len();
	assert_eq!(starts, 1 + 3);
	let record = last_failure(&s, "cosmic-workspaces");
	assert_eq!(record["exit_code"], 78);
	assert_eq!(record["stderr_tail"][0], "config is broken");
	let notices = s
		.session_log()
		.matches("cosmic-workspaces keeps failing")
		.count();
	assert_eq!(notices, 1);
	// Everything else is untouched by the loop.
	for id in COMPONENTS {
		if id != "cosmic-workspaces" {
			assert!(s.is_ready(id), "{id}");
			assert_eq!(s.starts(id).len(), 1, "{id}");
		}
	}
	// Nothing is started while quarantined.
	std::thread::sleep(Duration::from_millis(1_500));
	assert_eq!(s.starts("cosmic-workspaces").len(), starts);

	// The cause is fixed and the user presses Retry.
	s.behave_well("cosmic-workspaces");
	assert_eq!(s.call("Retry", "cosmic-workspaces"), "b true");
	s.wait("back after Retry", 5_000, |s| {
		s.is_ready("cosmic-workspaces")
	});
	// The budget comes back only after the verified healthy period.
	assert_eq!(s.service("cosmic-workspaces")["failures"], 4);
	s.wait("budget reset", 5_000, |s| {
		s.service("cosmic-workspaces")["failures"] == 0
	});
	assert!(
		s.session_log()
			.contains("cosmic-workspaces is working again")
	);
	assert_eq!(s.call("Retry", "no-such-service"), "b false");
}

#[test]
fn quarantine_retries_by_itself_and_ends_on_a_new_binary() {
	// cosmic-osk is its own file here, so that it can be "updated".
	let s = Session::start_with("update", |dir| {
		let osk = dir.join("bin/cosmic-osk");
		std::fs::remove_file(&osk).unwrap();
		std::fs::copy(env!("CARGO_BIN_EXE_recovery-fake"), &osk).unwrap();
	});
	s.wait_all_ready();
	s.behave("cosmic-osk", "exit 1");
	signal(s.pid("cosmic-osk"), "KILL");
	s.wait("quarantined", 10_000, |s| {
		s.service("cosmic-osk")["phase"] == "quarantined"
	});
	let starts = s.starts("cosmic-osk").len();
	// The bounded automatic retry: one trial, straight back to quarantine.
	s.wait("automatic trial", 8_000, |s| {
		s.starts("cosmic-osk").len() == starts + 1
	});
	s.wait("quarantined again", 5_000, |s| {
		let service = s.service("cosmic-osk");
		service["phase"] == "quarantined" && service["quarantine_retries"] == 1
	});
	assert_eq!(
		s.session_log().matches("cosmic-osk keeps failing").count(),
		1
	);

	// A package update replaces the executable (and fixes the fault).
	s.behave_well("cosmic-osk");
	let osk = s.dir.join("bin/cosmic-osk");
	let mut bytes = std::fs::read(env!("CARGO_BIN_EXE_recovery-fake")).unwrap();
	bytes.extend_from_slice(b"\0updated");
	std::fs::write(osk.with_extension("new"), bytes).unwrap();
	std::fs::set_permissions(
		osk.with_extension("new"),
		std::os::unix::fs::PermissionsExt::from_mode(0o755),
	)
	.unwrap();
	std::fs::rename(osk.with_extension("new"), &osk).unwrap();
	let took = s.wait("back after the update", 3_000, |s| s.is_ready("cosmic-osk"));
	println!("MEASURED update: picked up after {} ms", took.as_millis());
	assert!(
		s.session_log()
			.contains("executable changed while quarantined")
	);
}

#[test]
fn missing_binary_is_a_binary_failure_and_recovers_when_installed() {
	let s = Session::start_with("missing", |dir| {
		std::fs::remove_file(dir.join("bin/cosmic-greeter")).unwrap();
	});
	s.wait("greeter quarantined", 10_000, |s| {
		s.service("cosmic-greeter")["phase"] == "quarantined"
	});
	let record = last_failure(&s, "cosmic-greeter");
	assert_eq!(record["class"], "binary_failure");
	assert!(
		record["evidence"][0]
			.as_str()
			.unwrap()
			.contains("could not start")
	);
	// The rest of the desktop comes up regardless.
	s.wait("all others ready", 10_000, |s| {
		COMPONENTS
			.iter()
			.all(|id| *id == "cosmic-greeter" || s.is_ready(id))
	});
	assert_eq!(s.service("cosmic-greeter")["pid"], Value::Null);
	std::os::unix::fs::symlink(
		env!("CARGO_BIN_EXE_recovery-fake"),
		s.dir.join("bin/cosmic-greeter"),
	)
	.unwrap();
	s.wait("greeter up once installed", 8_000, |s| {
		s.is_ready("cosmic-greeter")
	});
}

#[test]
fn panel_and_notifications_are_restarted_together_with_new_sockets() {
	let s = Session::start("peer");
	let panel = s.pid("cosmic-panel");
	let notifications = s.pid("cosmic-notifications");
	let failures_before = s.history().len();
	segv(panel);
	s.wait("both back", 6_000, |s| {
		s.pid("cosmic-panel") != panel
			&& s.pid("cosmic-notifications") != notifications
			&& s.is_ready("cosmic-panel")
			&& s.is_ready("cosmic-notifications")
	});
	assert!(s.starts("cosmic-panel").last().unwrap().contains(":open"));
	assert!(
		s.starts("cosmic-notifications")
			.last()
			.unwrap()
			.contains(":open")
	);
	// Only the panel failed. Its peer was restarted on purpose.
	let new: Vec<Value> = s.history().into_iter().skip(failures_before).collect();
	assert_eq!(new.len(), 1);
	assert_eq!(new[0]["service"], "cosmic-panel");
	assert_eq!(s.service("cosmic-notifications")["failures"], 0);
	assert!(!alive(notifications));
}

#[test]
fn dead_notification_socket_restarts_the_pair_once_and_is_no_failure() {
	let s = Session::start("link");
	let panel = s.pid("cosmic-panel");
	let notifications = s.pid("cosmic-notifications");
	let failures_before = s.history().len();
	// Three complaints in a row, as three notifications would produce.
	// The first one already has it restarted, so the later ones may find the
	// process gone: that is the point, and not an error of the test.
	for _ in 0..3 {
		_ = std::process::Command::new("kill")
			.args(["-USR1", &notifications.to_string()])
			.stderr(std::process::Stdio::null())
			.status();
	}
	let took = s.wait("both back with a new socket", 8_000, |s| {
		s.pid("cosmic-panel") != panel
			&& s.pid("cosmic-notifications") != notifications
			&& s.is_ready("cosmic-panel")
			&& s.is_ready("cosmic-notifications")
	});
	println!("MEASURED link: pair back in {} ms", took.as_millis());
	assert!(s.starts("cosmic-panel").last().unwrap().contains(":open"));
	assert!(
		s.starts("cosmic-notifications")
			.last()
			.unwrap()
			.contains(":open")
	);
	// One restart of each, not three; and nobody failed.
	assert_eq!(s.starts("cosmic-notifications").len(), 2);
	assert_eq!(s.starts("cosmic-panel").len(), 2);
	assert_eq!(s.history().len(), failures_before);
	assert_eq!(s.service("cosmic-notifications")["failures"], 0);
	assert_eq!(s.service("cosmic-panel")["failures"], 0);
}

#[test]
fn protection_switch_is_honoured_and_kept_across_sessions() {
	let s = Session::start("switch");
	let bus = |on: &str| {
		let out = Command::new("busctl")
			.arg(format!("--address={}", s.bus_address))
			.args([
				"call",
				"net.mesmerize.Recovery1",
				"/net/mesmerize/Recovery1",
				"net.mesmerize.Recovery1",
				"SetProtection",
				"b",
				on,
			])
			.output()
			.expect("busctl");
		assert!(
			out.status.success(),
			"{}",
			String::from_utf8_lossy(&out.stderr)
		);
	};
	let status = || {
		let out = Command::new("busctl")
			.arg(format!("--address={}", s.bus_address))
			.args([
				"call",
				"net.mesmerize.Recovery1",
				"/net/mesmerize/Recovery1",
				"net.mesmerize.Recovery1",
				"Status",
			])
			.output()
			.expect("busctl");
		String::from_utf8_lossy(&out.stdout).trim().to_string()
	};
	let managed = s.ledger()["services"].as_array().map_or(0, Vec::len);
	// Whatever is not started in this session (phase idle) is managed but
	// not counted as working.
	let working = s.ledger()["services"].as_array().map_or(0, |all| {
		all.iter()
			.filter(|s| s["phase"] == "ready" || s["phase"] == "finished")
			.count()
	});
	assert!(working >= 10 && working <= managed);
	s.wait("status: all working, switch on", 5_000, |_| {
		status() == format!("buuuu true {managed} {working} 0 0")
	});
	bus("false");
	s.wait("switch off in the ledger", 3_000, |s| {
		s.ledger()["protection"] == false
	});
	let osd = s.pid("cosmic-osd");
	let bystander = s.pid("cosmic-launcher");
	segv(osd);
	s.wait("failure recorded, not restarted", 4_000, |s| {
		s.service("cosmic-osd")["phase"] == "quarantined"
	});
	std::thread::sleep(Duration::from_millis(2_500));
	assert_eq!(
		s.starts("cosmic-osd").len(),
		1,
		"no restart while switched off"
	);
	assert_eq!(s.pid("cosmic-launcher"), bystander);
	assert!(
		s.session_log().contains("cosmic-osd stopped working"),
		"the user is told once"
	);
	assert_eq!(
		status(),
		format!("buuuu false {managed} {} 1 1", working - 1),
		"status shows the switch, the waiting part and the failure"
	);
	bus("true");
	s.wait("back after switching on", 5_000, |s| {
		s.is_ready("cosmic-osd") && s.starts("cosmic-osd").len() == 2
	});
	assert_eq!(s.ledger()["protection"], true);
}

#[test]
fn concurrent_failures_recover_independently() {
	let s = Session::start("concurrent");
	let victims = ["cosmic-osd", "cosmic-bg", "cosmic-launcher", "cosmic-idle"];
	let old: Vec<i32> = victims.iter().map(|id| s.pid(id)).collect();
	let bystander = s.pid("cosmic-settings-daemon");
	segv(old[0]);
	for (pid, sig) in old.iter().zip(["", "KILL", "ABRT", "TERM"]).skip(1) {
		signal(*pid, sig);
	}
	let took = s.wait("all four back", 6_000, |s| {
		victims
			.iter()
			.zip(&old)
			.all(|(id, pid)| s.pid(id) != *pid && s.is_ready(id))
	});
	println!(
		"MEASURED concurrent: four services back in {} ms",
		took.as_millis()
	);
	assert_eq!(s.pid("cosmic-settings-daemon"), bystander);
	assert_eq!(s.history().len(), 4);
}

#[test]
fn user_stop_overrides_recovery_and_start_brings_it_back() {
	let s = Session::start("stop");
	let pid = s.pid("cosmic-osd");
	assert_eq!(s.call("Stop", "cosmic-osd"), "b true");
	s.wait("stopped", 4_000, |s| {
		s.service("cosmic-osd")["phase"] == "stopped"
	});
	assert!(!alive(pid));
	assert_eq!(s.service("cosmic-osd")["desired"], "stopped");
	assert!(s.history().is_empty(), "a requested stop is not a failure");
	std::thread::sleep(Duration::from_millis(1_500));
	assert_eq!(
		s.starts("cosmic-osd").len(),
		1,
		"restarted against the user's stop"
	);
	assert_eq!(s.call("Start", "cosmic-osd"), "b true");
	s.wait("started again", 4_000, |s| s.is_ready("cosmic-osd"));

	// The race: a crash and the user's stop at the same moment, many times.
	for round in 0..8 {
		s.wait("ready", 4_000, |s| s.is_ready("cosmic-bg"));
		let starts = s.starts("cosmic-bg").len();
		signal(s.pid("cosmic-bg"), "KILL");
		if round % 2 == 0 {
			std::thread::sleep(Duration::from_millis(50 * (round as u64 / 2)));
		}
		assert_eq!(s.call("Stop", "cosmic-bg"), "b true");
		s.wait("stopped for good", 4_000, |s| {
			s.service("cosmic-bg")["phase"] == "stopped"
		});
		std::thread::sleep(Duration::from_millis(600));
		let service = s.service("cosmic-bg");
		assert_eq!(service["phase"], "stopped", "round {round}");
		assert_eq!(service["pid"], Value::Null, "round {round}");
		assert!(s.starts("cosmic-bg").len() <= starts + 1, "round {round}");
		assert_eq!(s.call("Start", "cosmic-bg"), "b true");
	}
}

#[test]
fn session_end_stops_everything_and_recovers_nothing() {
	let mut s = Session::start("end");
	s.behave("cosmic-osk", "ignore-term");
	signal(s.pid("cosmic-osk"), "KILL");
	s.wait("stubborn osk up", 5_000, |s| {
		s.is_ready("cosmic-osk") && s.starts("cosmic-osk").len() == 2
	});
	// One service is mid-recovery when the session ends.
	segv(s.pid("cosmic-bg"));
	let pids: Vec<i32> = COMPONENTS
		.iter()
		.map(|id| s.pid(id))
		.filter(|p| *p > 1)
		.collect();
	let comp: i32 = s.starts("fake-comp")[0]
		.split(' ')
		.nth(1)
		.unwrap()
		.parse()
		.unwrap();
	let starts_before = std::fs::read_to_string(s.dir.join("starts.log"))
		.unwrap()
		.lines()
		.count();
	let failures_before = s.history().len();
	let begin = Instant::now();
	let status = s.end();
	println!("MEASURED session end: {} ms", begin.elapsed().as_millis());
	assert!(status.success(), "session exit status {status:?}");
	for pid in pids {
		assert!(!alive(pid), "pid {pid} survived the session");
	}
	assert!(!alive(comp), "the compositor survived the session");
	// The one that ignores SIGTERM was killed, not waited for forever.
	assert!(s.session_log().contains("cosmic-osk: did not stop in time"));
	let starts_after = std::fs::read_to_string(s.dir.join("starts.log"))
		.unwrap()
		.lines()
		.count();
	assert!(
		starts_after <= starts_before + 1,
		"services started during shutdown"
	);
	// Stopping for the session end is not booked as failure (the SEGV above is).
	assert!(s.history().len() <= failures_before + 1);
	assert!(
		s.history()
			.iter()
			.all(|r| r["service"] == "cosmic-bg" || r["service"] == "cosmic-osk")
	);
}

#[test]
fn compositor_crash_restarts_the_session_once_and_restores_services() {
	let s = Session::start("comp");
	let comp: i32 = s.starts("fake-comp")[0]
		.split(' ')
		.nth(1)
		.unwrap()
		.parse()
		.unwrap();
	let old: Vec<i32> = COMPONENTS.iter().map(|id| s.pid(id)).collect();
	let begin = Instant::now();
	signal(comp, "KILL");
	s.wait("session restored", 20_000, |s| {
		s.starts("fake-comp").len() >= 2
			&& COMPONENTS
				.iter()
				.zip(&old)
				.all(|(id, pid)| s.pid(id) != *pid && s.is_ready(id))
	});
	println!(
		"MEASURED compositor crash: desktop services back {} ms after the compositor died",
		begin.elapsed().as_millis()
	);
	std::thread::sleep(Duration::from_millis(500));
	// Exactly one new compositor: no second one racing the session restart.
	assert_eq!(s.starts("fake-comp").len(), 2);
	for (id, pid) in COMPONENTS.iter().zip(old) {
		assert!(!alive(pid), "{id}: old process survived");
		assert_eq!(s.starts(id).len(), 2, "{id}");
	}
	// The services did not fail: their session went away under them.
	assert!(
		s.history()
			.iter()
			.all(|r| r["class"] == "dependency_unavailable"),
		"{:?}",
		s.history()
	);
	assert_eq!(s.ledger()["external"][0]["available"], true);
}

#[test]
fn lock_screen_that_leaves_cleanly_is_not_started_again() {
	// What cosmic-greeter does without logind: lock at once, exit 0 after
	// the unlock. Restarting it would lock the screen again.
	let mut s = Session::start_with("locker", |dir| {
		std::fs::write(dir.join("behave/cosmic-greeter"), "exit 0 after 1500").unwrap();
	});
	s.wait("locker finished", 8_000, |s| {
		s.service("cosmic-greeter")["phase"] == "finished"
	});
	std::thread::sleep(Duration::from_millis(2_000));
	assert_eq!(
		s.starts("cosmic-greeter").len(),
		1,
		"the lock screen came back"
	);
	assert_eq!(s.service("cosmic-greeter")["desired"], "running");
	assert_eq!(s.service("cosmic-greeter")["pid"], Value::Null);
	assert!(
		s.history().is_empty(),
		"a declared clean exit is not a failure"
	);
	// It is started again with the next session, like everything else.
	assert!(s.end().success());
	s.launch();
	s.wait("locker started in the new session", 8_000, |s| {
		s.starts("cosmic-greeter").len() == 2
	});
}

#[test]
fn compositor_crash_loop_is_backed_off() {
	let s = Session::start("comploop");
	let begin = Instant::now();
	// Kill each new compositor as soon as it appears, five times.
	for n in 1..=5usize {
		s.wait("next compositor", 20_000, |s| {
			s.starts("fake-comp").len() >= n
		});
		let pid: i32 = s.starts("fake-comp")[n - 1]
			.split(' ')
			.nth(1)
			.unwrap()
			.parse()
			.unwrap();
		signal(pid, "KILL");
	}
	s.wait("sixth compositor", 20_000, |s| {
		s.starts("fake-comp").len() >= 6
	});
	let took = begin.elapsed().as_millis();
	println!("MEASURED compositor crash loop: 5 crashes, 6th start after {took} ms");
	// Test policy: restarts 2..5 wait 200+400+800+800 ms. Not a tight loop,
	// and not slower than the cap allows.
	assert!(took >= 2_200, "restarted in a tight loop: {took} ms");
	assert!(took < 15_000, "{took} ms");
	assert!(s.session_log().contains("session restart 5 in a row"));
	s.wait_all_ready();
}

#[test]
fn unreadable_ledger_is_kept_aside_and_history_survives_sessions() {
	let mut s = Session::start_with("ledger", |dir| {
		let folder = dir.join("state/mesmerize/recovery");
		std::fs::create_dir_all(&folder).unwrap();
		std::fs::write(folder.join("ledger.json"), "{ not json").unwrap();
	});
	s.wait_all_ready();
	let aside = s.ledger_path().with_extension("json.unreadable");
	assert_eq!(std::fs::read_to_string(aside).unwrap(), "{ not json");
	segv(s.pid("cosmic-osd"));
	s.wait("recovered", 5_000, |s| {
		last_failure(s, "cosmic-osd")["recovered"]["verified"] == true
	});
	assert!(s.end().success());
	// Next login: the history is still there, the service table is new.
	s.launch();
	s.wait_all_ready();
	assert_eq!(s.history().len(), 1);
	assert_eq!(last_failure(&s, "cosmic-osd")["class"], "crash");
	assert_eq!(s.service("cosmic-osd")["failures"], 0);
	// No stray temporary file is left beside the ledger.
	assert!(!s.ledger_path().with_extension("json.tmp").exists());
}
