// SPDX-License-Identifier: GPL-3.0-only
#[macro_use]
extern crate tracing;

mod a11y;
mod comp;
mod recovery;
mod service;
#[cfg(feature = "systemd")]
mod systemd;

use color_eyre::Result;
use color_eyre::eyre::WrapErr;
use launch_pad::ProcessManager;
use service::SessionRequest;
use std::env;
#[cfg(any(feature = "autostart", feature = "systemd"))]
use std::{path::Path, sync::OnceLock};
#[cfg(feature = "systemd")]
use systemd::get_systemd_env;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use tracing::metadata::LevelFilter;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{EnvFilter, fmt};
#[cfg(feature = "autostart")]
use {
	std::collections::HashSet,
	std::path::PathBuf,
	std::process::{Command, Stdio},
};

#[cfg(feature = "autostart")]
const AUTOSTART_DIR: &str = "autostart";
#[cfg(feature = "autostart")]
const ENVIRONMENT_NAME: &str = "COSMIC";

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
	if let Some(arg) = env::args().nth(1)
		&& (arg == "--version" || arg == "-V")
	{
		println!("cosmic-session {}", env!("CARGO_PKG_VERSION"));
		return Ok(());
	}

	color_eyre::install().wrap_err("failed to install color_eyre error handler")?;

	let trace = tracing_subscriber::registry();
	let env_filter = EnvFilter::builder()
		.with_default_directive(LevelFilter::INFO.into())
		.from_env_lossy();

	#[cfg(feature = "systemd")]
	if let Ok(journald) = tracing_journald::layer() {
		trace
			.with(journald)
			.with(env_filter)
			.try_init()
			.wrap_err("failed to initialize logger")?;
	} else {
		trace
			.with(fmt::layer())
			.with(env_filter)
			.try_init()
			.wrap_err("failed to initialize logger")?;
		warn!("failed to connect to journald")
	}

	#[cfg(not(feature = "systemd"))]
	trace
		.with(fmt::layer())
		.with(env_filter)
		.try_init()
		.wrap_err("failed to initialize logger")?;

	log_panics::init();

	let (session_tx, mut session_rx) = tokio::sync::mpsc::channel(10);
	let session_tx_clone = session_tx.clone();
	let conn = zbus::connection::Builder::session()
		.name("com.system76.CosmicSession")
		.serve_at(
			"/com/system76/CosmicSession",
			service::SessionService { session_tx },
		)
		.build()
		.await?;

	#[cfg(feature = "systemd")]
	let use_scopes = *is_systemd_used();
	#[cfg(not(feature = "systemd"))]
	let use_scopes = false;
	let recovery = recovery::runtime::spawn(
		recovery::runtime::load_policy(),
		recovery::services::session_services(),
		Some(conn.clone()),
		use_scopes,
	);
	conn.object_server()
		.at(
			service::RECOVERY_PATH,
			service::RecoveryService {
				recovery: recovery.clone(),
			},
		)
		.await?;
	if let Err(err) = conn.request_name(service::RECOVERY_NAME).await {
		warn!(
			"could not take the bus name {}: {err}",
			service::RECOVERY_NAME
		);
	}

	// The compositor is recovered by restarting the session. That, too, is
	// bounded: the first restart is immediate, repeated ones back off (capped),
	// and a session that lasted a minute clears the count. There is no
	// quarantine here: without a compositor there is no desktop to report to.
	let backoff = recovery::runtime::load_policy();
	let mut quick_restarts: u32 = 0;
	loop {
		let began = std::time::Instant::now();
		match start(session_tx_clone.clone(), &mut session_rx, &recovery).await {
			Ok(Status::Exited) => {
				info!("Exited cleanly");
				break;
			}
			Ok(Status::Restarted) => {
				info!("Restarting");
			}
			Err(error) => {
				error!("Restarting after error: {:?}", error);
			}
		};
		if began.elapsed() >= std::time::Duration::from_millis(backoff.healthy_reset_ms) {
			quick_restarts = 0;
		}
		if quick_restarts > 0 {
			let delay = backoff.backoff(quick_restarts + 1);
			warn!(
				"session restart {} in a row: waiting {delay} ms before starting the compositor again",
				quick_restarts + 1
			);
			tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
		}
		quick_restarts = quick_restarts.saturating_add(1);
		// Drain the session channel.
		while session_rx.try_recv().is_ok() {}
	}
	Ok(())
}

#[derive(Debug)]
pub enum Status {
	Restarted,
	Exited,
}

async fn start(
	session_tx: Sender<SessionRequest>,
	session_rx: &mut Receiver<SessionRequest>,
	recovery: &recovery::runtime::Handle,
) -> Result<Status> {
	info!("Starting cosmic-session");

	let mut args = env::args().skip(1);
	let (executable, args) = (
		args.next().unwrap_or_else(|| String::from("cosmic-comp")),
		args.collect::<Vec<_>>(),
	);

	// launch-pad now runs the compositor only. It must not restart it: a
	// compositor exit restarts the whole session below, and a second
	// compositor started by launch-pad would race with that one.
	let process_manager = ProcessManager::new().await;
	_ = process_manager.set_max_restarts(0).await;
	let token = CancellationToken::new();
	let (env_tx, env_rx) = oneshot::channel();

	#[cfg(feature = "systemd")]
	let systemd_env = if *is_systemd_used() {
		get_systemd_env().await
	} else {
		Vec::new()
	};
	#[cfg(not(feature = "systemd"))]
	let systemd_env = Vec::new();
	let compositor_handle = comp::run_compositor(
		&process_manager,
		executable.clone(),
		args,
		systemd_env.clone(),
		token.child_token(),
		env_tx,
		session_tx,
		recovery.clone(),
	)
	.wrap_err("failed to start compositor")?;

	let mut env_vars = env_rx
		.await
		.expect("failed to receive environmental variables")
		.into_iter()
		.collect::<Vec<_>>();
	info!(
		"got environmental variables from cosmic-comp: {:?}",
		env_vars
	);

	// now that cosmic-comp is ready, set XDG_SESSION_TYPE=wayland for new
	// processes
	env_vars.extend(
		systemd_env
			.into_iter()
			.chain([("XDG_SESSION_TYPE".to_string(), "wayland".to_string())]),
	);
	#[cfg(feature = "systemd")]
	systemd::set_systemd_environment("XDG_SESSION_TYPE", "wayland").await;

	// expose the session version
	env_vars.push((
		"COSMIC_VERSION".to_string(),
		env!("CARGO_PKG_VERSION").to_string(),
	));
	#[cfg(feature = "systemd")]
	systemd::set_systemd_environment("COSMIC_VERSION", env!("CARGO_PKG_VERSION")).await;

	#[cfg(feature = "logind")]
	let _inhibit_fd = match zbus::Connection::system().await {
		Ok(connection) => match cosmic_login1_zbus::manager::ManagerProxy::new(&connection).await {
			Ok(proxy) => match proxy
				.inhibit(
					cosmic_login1_zbus::manager::InhibitType::HandlePowerKey,
					"Cosmic Session",
					"Show confirmation dialog.",
					"block",
				)
				.await
			{
				Ok(fd) => Some(fd),
				Err(err) => {
					error!("Failed to inhibit power key {err:?}");
					None
				}
			},
			Err(err) => {
				error!("Failed to connect to logind manager {err:?}");
				None
			}
		},
		Err(err) => {
			error!("Failed to connect to system dbus {err:?}");
			None
		}
	};

	// Everything else in the session is started, watched and recovered by
	// the recovery supervisor (see src/recovery).
	recovery.start_session(env_vars.clone());

	// notifying the user service manager that we've reached the
	// graphical-session.target, which should only happen after:
	// - cosmic-comp is ready
	// - we've set any related variables
	// - cosmic-settings-daemon is ready
	#[cfg(feature = "systemd")]
	systemd::start_systemd_target().await;
	// Always stop the target when the process exits or panics.
	#[cfg(feature = "systemd")]
	scopeguard::defer! {
		systemd::stop_systemd_target();
	}

	// start a11y if configured
	tokio::spawn(a11y::start_a11y(recovery.clone()));

	#[cfg(feature = "autostart")]
	if !*is_systemd_used() {
		info!("looking for autostart folders");
		let mut directories_to_scan = Vec::new();

		// we start by taking user specific directories, so that we can
		// deduplicate and ensure user overrides are respected

		// user specific directories
		if let Some(user_config_dir) = dirs::config_dir() {
			directories_to_scan.push(user_config_dir.join(AUTOSTART_DIR));
		}

		// system-wide directories
		if let Some(xdg_config_dirs) = env::var_os("XDG_CONFIG_DIRS") {
			let xdg_config_dirs = xdg_config_dirs
				.into_string()
				.expect("Invalid XDG_CONFIG_DIRS");
			let dir_list = xdg_config_dirs.split(":");

			for dir in dir_list {
				directories_to_scan.push(PathBuf::from(dir).join(AUTOSTART_DIR));
			}
		} else {
			directories_to_scan.push(PathBuf::from("/etc/xdg/").join(AUTOSTART_DIR));
		}

		info!("found autostart folders: {:?}", directories_to_scan);

		let mut dedupe = HashSet::new();

		let iter = freedesktop_desktop_entry::Iter::new(directories_to_scan.into_iter());
		let autostart_env = env_vars.clone();
		for entry in iter.entries::<&str>(None) {
			// we've already tried to execute this!
			if dedupe.contains(&entry.appid) {
				continue;
			}

			// skip if we have an OnlyShowIn entry that doesn't include COSMIC
			if let Some(only_show_in) = entry.only_show_in()
				&& !only_show_in.contains(&ENVIRONMENT_NAME)
			{
				continue;
			}

			// ... OR we have a NotShowIn entry that includes COSMIC
			if let Some(not_show_in) = entry.not_show_in()
				&& not_show_in.contains(&ENVIRONMENT_NAME)
			{
				continue;
			}

			info!(
				"trying to start appid {} ({})",
				entry.appid,
				entry.path.display()
			);

			if let Some(exec_raw) = entry.exec() {
				let mut exec_words = exec_raw.split(" ");

				if let Some(program_name) = exec_words.next() {
					// filter out any placeholder args, since we might not be
					// able to deal with them
					let filtered_args = exec_words
						.filter(|s| !s.starts_with("%"))
						.collect::<Vec<_>>();

					// escape them
					let escaped_args = shell_words::split(&filtered_args.join(" "));
					if let Ok(args) = escaped_args {
						info!("trying to start {} {}", program_name, args.join(" "));

						let mut command = Command::new(program_name);
						command.args(args);

						// add relevant envs
						for (k, v) in &autostart_env {
							command.env(k, v);
						}

						// detach stdin/out/err (should we?)
						let child = command
							.stdin(Stdio::null())
							.stdout(Stdio::null())
							.stderr(Stdio::null())
							.spawn();

						if let Ok(child) = child {
							info!(
								"successfully started program {} {}",
								entry.appid,
								child.id()
							);
							dedupe.insert(entry.appid);
						} else {
							info!("could not start program {}", entry.appid);
						}
					} else {
						let why = escaped_args.unwrap_err();
						error!(?why, "could not parse arguments");
					}
				}
			}
		}
		info!("started {} programs", dedupe.len());
	}

	let mut sigterm = signal(SignalKind::terminate()).expect("Failed to bind SIGTERM handler");
	let mut sigint = signal(SignalKind::interrupt()).expect("Failed to bind SIGINT handler");
	let mut status = Status::Exited;
	let session_dbus_rx_next = session_rx.recv();
	tokio::select! {
		res = session_dbus_rx_next => {
			match res {
				Some(service::SessionRequest::Exit) => {
					info!("EXITING: session exited by request");
				}
				Some(service::SessionRequest::Restart) => {
					info!("RESTARTING: session restarted by request");
					status = Status::Restarted;
				}
				None => {
					warn!("exit channel dropped session");
				}
			}
		},
		_ = sigterm.recv() => {
			info!("EXITING: received SIGTERM request to terminate");
		},
		_ = sigint.recv() => {
			info!("EXITING: received SIGINT request to terminate");
		}
	}

	#[cfg(feature = "systemd")]
	if *is_systemd_used() {
		systemd::stop_portals().await;
	}
	compositor_handle.abort();
	token.cancel();
	// Logout, shutdown or session restart: stop every managed service. This
	// overrides any recovery that is pending.
	recovery.end_session().await;

	// Upstream slept two seconds here to let the children die. The line
	// above has already waited for each of them (bounded by the stop
	// timeout), so the session can end or restart at once.
	Ok(status)
}

/// Determine if systemd is used as the init system. This should work on all
/// linux distributions.
#[cfg(any(feature = "autostart", feature = "systemd"))]
fn is_systemd_used() -> &'static bool {
	static IS_SYSTEMD_USED: OnceLock<bool> = OnceLock::new();
	IS_SYSTEMD_USED.get_or_init(|| Path::new("/run/systemd/system").exists())
}
