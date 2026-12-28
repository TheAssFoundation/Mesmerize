// SPDX-License-Identifier: GPL-3.0-only
//! Stand-in for the compositor and for every session component, for the
//! recovery fault-injection tests. What it does is decided by the name it is
//! run under and by a line in `$FAULT_DIR/behave/<name>`, read at each start:
//!
//!   exit N [after MS]     leave with status N
//!   grow MIB             take that much memory and keep it
//!   noname                run, but never take the bus name
//!   ignore-term           do not react to SIGTERM
//!   stderr TEXT           print TEXT on stderr first (may be combined: one
//!                         directive per line)
//!
//! With no such file it behaves: takes its bus name and stays up.

use std::io::Write;
use std::os::fd::BorrowedFd;
use std::time::Duration;

fn bus_name(name: &str) -> Option<&'static str> {
	Some(match name {
		"cosmic-settings-daemon" => "com.system76.CosmicSettingsDaemon",
		"cosmic-notifications" => "org.freedesktop.Notifications",
		"cosmic-app-library" => "com.system76.CosmicAppLibrary",
		"cosmic-launcher" => "com.system76.CosmicLauncher",
		"cosmic-workspaces" => "com.system76.CosmicWorkspaces",
		"cosmic-osd" => "com.system76.CosmicOsd",
		"cosmic-osk" => "com.system76.CosmicOSK",
		"mesmerize-widgets" => "net.mesmerize.Widgets",
		_ => return None,
	})
}

fn log(dir: &str, file: &str, line: &str) {
	if let Ok(mut f) = std::fs::OpenOptions::new()
		.create(true)
		.append(true)
		.open(format!("{dir}/{file}"))
	{
		// One write per line: many stand-ins append to this file at once.
		_ = f.write_all(format!("{line}\n").as_bytes());
	}
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
	// A stand-in that is killed with SIGSEGV must not leave a core dump.
	_ = rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable);
	let name = std::env::args()
		.next()
		.and_then(|a| a.rsplit('/').next().map(str::to_string))
		.unwrap_or_default();
	let dir = std::env::var("FAULT_DIR").expect("FAULT_DIR");
	let pid = std::process::id();

	if name == "fake-comp" {
		let mut sock = cosmic_comp_ipc::find_ipc_socket()
			.expect("ipc socket")
			.expect("COSMIC_SESSION_SOCK");
		let variables = [("WAYLAND_DISPLAY".to_string(), "fake-wayland-0".to_string())]
			.into_iter()
			.collect();
		cosmic_comp_ipc::write_msg_blocking(
			&mut sock,
			&cosmic_comp_ipc::Message::SetEnv { variables },
		)
		.expect("SetEnv");
		log(&dir, "starts.log", &format!("{name} {pid}"));
		std::future::pending::<()>().await;
	}

	let behave = std::fs::read_to_string(format!("{dir}/behave/{name}")).unwrap_or_default();
	let mut exit: Option<(i32, u64)> = None;
	let mut take_name = true;
	for line in behave.lines() {
		let words: Vec<&str> = line.split_whitespace().collect();
		match words.as_slice() {
			["exit", code] => exit = Some((code.parse().unwrap(), 0)),
			["exit", code, "after", ms] => {
				exit = Some((code.parse().unwrap(), ms.parse().unwrap()))
			}
			["noname"] => take_name = false,
			["grow", mib] => {
				let grown = vec![1u8; mib.parse::<usize>().unwrap() << 20];
				std::mem::forget(std::hint::black_box(grown));
			}
			["ignore-term"] => {
				// tokio keeps its handler installed, so SIGTERM no longer ends us.
				_ = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate());
			}
			["stderr", ..] => eprintln!("{}", line.trim_start_matches("stderr").trim()),
			_ => {}
		}
	}

	// SIGUSR1: say what the real cosmic-notifications says when the applet at the
	// other end of its socket is gone.
	if name == "cosmic-notifications"
		&& let Ok(mut usr1) =
			tokio::signal::unix::signal(tokio::signal::unix::SignalKind::user_defined1())
	{
		tokio::spawn(async move {
			while usr1.recv().await.is_some() {
				eprintln!(
					"Failed to notify applet of notification I/O error: Broken pipe (stand-in)"
				);
			}
		});
	}

	// Which socket end did the supervisor hand over, and is it a live fd?
	let fd = ["PANEL_NOTIFICATIONS_FD", "DAEMON_NOTIFICATIONS_FD"]
		.iter()
		.find_map(|key| std::env::var(key).ok())
		.map(|value| {
			let ok = value
				.parse::<i32>()
				.ok()
				.map(|raw| unsafe { rustix::io::fcntl_getfd(BorrowedFd::borrow_raw(raw)).is_ok() })
				.unwrap_or(false);
			format!("fd={value}:{}", if ok { "open" } else { "bad" })
		})
		.unwrap_or_else(|| "fd=none".to_string());
	let wayland = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
	log(
		&dir,
		"starts.log",
		&format!("{name} {pid} {fd} wayland={wayland}"),
	);

	let _conn = match (take_name, bus_name(&name)) {
		(true, Some(bus)) => Some(
			zbus::connection::Builder::session()
				.name(bus)
				.build()
				.await
				.expect("bus name"),
		),
		_ => None,
	};
	// zbus answers Peer.Ping only once its object server runs, as it does in
	// the real components (they all serve objects).
	// cosmic-osd is the exception, and the stand-in copies it: nothing answers
	// on the connection that holds CosmicOsd; its application connection
	// (CosmicOnScreenDisplay) does.
	let mut _app_conn = None;
	if name == "cosmic-osd" {
		if _conn.is_some() {
			let app = zbus::connection::Builder::session()
				.name("com.system76.CosmicOnScreenDisplay")
				.build()
				.await
				.expect("bus name");
			_ = app.object_server();
			_app_conn = Some(app);
		}
	} else if let Some(conn) = &_conn {
		_ = conn.object_server();
	}
	if let Some((code, after)) = exit {
		tokio::time::sleep(Duration::from_millis(after)).await;
		std::process::exit(code);
	}
	std::future::pending::<()>().await;
}
