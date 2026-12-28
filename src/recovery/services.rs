// SPDX-License-Identifier: GPL-3.0-only
//! The services cosmic-session supervises, with the readiness and health
//! criteria each one declares.
//!
//! The bus names were read from a running COSMIC 1.12.0 session (each name
//! owned by the component's own process, each answering Peer.Ping, except
//! cosmic-osd: see `osd`). Names
//! that other software may hold instead (FileManager1, ScreenSaver) are not
//! used as criteria. Components without a name of their own can only declare
//! "has stayed up": their health stays unverified, and is shown as such.

use super::engine::{HealthProbe, Readiness, Spec};

pub const PANEL_NOTIFICATIONS_FD: &str = "PANEL_NOTIFICATIONS_FD";
pub const DAEMON_NOTIFICATIONS_FD: &str = "DAEMON_NOTIFICATIONS_FD";
pub const SCREEN_READER: &str = "screen-reader";

const ORCA: Option<&'static str> = option_env!("ORCA");
/// "Has stayed up this long" for components with nothing better to show.
const ALIVE_MS: u64 = 3_000;

/// A service and the socket-pair partner it must be restarted together with.
#[derive(Clone, Debug)]
pub struct Peer {
	pub id: String,
	/// Environment variable that tells the service its end of the socket.
	pub fd_env: String,
	/// What the service prints on stderr when its end of the socket has no
	/// one at the other end any more. The supervisor then restarts the pair
	/// with a new socket. `None`: the service does not say.
	pub link_lost_line: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ServiceDef {
	pub spec: Spec,
	pub executable: String,
	pub args: Vec<String>,
	pub peer: Option<Peer>,
}

fn named(id: &str, bus_name: &str) -> ServiceDef {
	ServiceDef {
		spec: Spec {
			id: id.to_string(),
			readiness: Readiness::DbusName(bus_name.to_string()),
			probe: HealthProbe::DbusPing(bus_name.to_string()),
			requires: Vec::new(),
			starts_first: false,
			// Not restarted on a failing probe until that has been
			// qualified on a real session: reported as degraded instead.
			restart_on_hang: false,
			memory_limit_mib: None,
			config_exit_codes: vec![78],
			autostart: true,
			clean_exit_finishes: false,
		},
		executable: id.to_string(),
		args: Vec::new(),
		peer: None,
	}
}

fn unnamed(id: &str) -> ServiceDef {
	let mut def = named(id, "");
	def.spec.readiness = Readiness::AliveFor(ALIVE_MS);
	def.spec.probe = HealthProbe::None;
	def
}

fn with_peer(mut def: ServiceDef, peer: &str, fd_env: &str) -> ServiceDef {
	def.peer = Some(Peer {
		id: peer.to_string(),
		fd_env: fd_env.to_string(),
		link_lost_line: None,
	});
	def
}

/// cosmic-panel hands its end of the notifications socket to the applet it
/// starts. When the panel restarts its applets (any change to an applet
/// list does that) the new applet has no socket, and every notification
/// from then on only produces this line in cosmic-notifications
/// (subscriptions/notifications.rs). Seen on a real session.
fn notifications() -> ServiceDef {
	let mut def = with_peer(
		named("cosmic-notifications", "org.freedesktop.Notifications"),
		"cosmic-panel",
		DAEMON_NOTIFICATIONS_FD,
	);
	if let Some(peer) = &mut def.peer {
		peer.link_lost_line = Some("Failed to notify applet".to_string());
	}
	def
}

/// The in-session lock screen. With logind it stays resident and waits for
/// lock signals. Without logind it locks at once and leaves with status 0
/// after the unlock (cosmic-greeter src/locker.rs, "exit immediately after
/// unlocking"): there a clean exit is the end of its work, and starting it
/// again would lock the screen again.
fn locker() -> ServiceDef {
	let mut def = unnamed("cosmic-greeter");
	def.spec.clean_exit_finishes = true;
	def
}

/// cosmic-osd holds `com.system76.CosmicOsd` on a connection that serves no
/// objects, so nothing answers a Ping sent there (seen on the first real
/// login: a wrong "not responding" notice). The name still shows that it has
/// come up. Its application connection, which holds
/// `com.system76.CosmicOnScreenDisplay`, does answer.
fn osd() -> ServiceDef {
	let mut def = named("cosmic-osd", "com.system76.CosmicOsd");
	def.spec.probe = HealthProbe::DbusPing("com.system76.CosmicOnScreenDisplay".to_string());
	def
}

/// The on-screen keyboard. It keeps nothing worth saving, so starting it again
/// costs nothing, while a broken one is costly: left without its display it
/// was seen to loop until it held 18.5 GB. It uses 20 to 64 MiB in a real
/// session. One that stops answering is started again too.
fn osk() -> ServiceDef {
	let mut def = named("cosmic-osk", "com.system76.CosmicOSK");
	def.spec.restart_on_hang = true;
	def.spec.memory_limit_mib = Some(768);
	def
}

/// Mesmerize's desktop widgets: feeds the widgets and keeps their eww going,
/// which it starts again itself when it comes back. It keeps nothing that is
/// not on disk, so one that hangs is started again. Only where they are
/// installed, and not in safe mode, which is the desktop without additions.
/// The package's own systemd unit steps aside for this.
fn widgets() -> ServiceDef {
	let mut def = named("mesmerize-widgets", "net.mesmerize.Widgets");
	def.args = vec!["watch".to_string()];
	def.spec.restart_on_hang = true;
	def.spec.memory_limit_mib = Some(1024);
	def
}

fn installed(def: &ServiceDef) -> bool {
	std::env::var_os("PATH").is_some_and(|path| {
		std::env::split_paths(&path).any(|dir| dir.join(&def.executable).is_file())
	})
}

/// Every other component asks this daemon for its settings watchers as soon as
/// it starts. Started in the same millisecond, they asked before the daemon had
/// its bus name: at every login each logged "Failed to create watcher" for each
/// of its settings, and did not see changes until a later retry.
fn settings_daemon() -> ServiceDef {
	let mut def = named(
		"cosmic-settings-daemon",
		"com.system76.CosmicSettingsDaemon",
	);
	def.spec.starts_first = true;
	def
}

/// In start order (the order upstream cosmic-session uses).
pub fn session_services() -> Vec<ServiceDef> {
	let mut screen_reader = unnamed(SCREEN_READER);
	screen_reader.executable = ORCA.unwrap_or("/usr/bin/orca").to_string();
	// Runs only while the accessibility setting asks for it.
	screen_reader.spec.autostart = false;

	let mut services = vec![
		settings_daemon(),
		notifications(),
		with_peer(
			unnamed("cosmic-panel"),
			"cosmic-notifications",
			PANEL_NOTIFICATIONS_FD,
		),
		named("cosmic-app-library", "com.system76.CosmicAppLibrary"),
		named("cosmic-launcher", "com.system76.CosmicLauncher"),
		named("cosmic-workspaces", "com.system76.CosmicWorkspaces"),
		osd(),
		osk(),
		unnamed("cosmic-bg"),
		locker(),
		unnamed("cosmic-files-applet"),
		unnamed("cosmic-idle"),
		screen_reader,
	];
	if std::env::var_os("MESMERIZE_SAFE_MODE").is_none() {
		services.extend(Some(widgets()).filter(installed));
	}
	services
}
