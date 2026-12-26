// SPDX-License-Identifier: GPL-3.0-only
//! Carries out what the engine decides: spawns and stops processes, checks
//! readiness and health, keeps the ledger and tells the user.
//!
//! cosmic-session is the one supervisor of the services declared in
//! `services.rs`. They are spawned here rather than through launch-pad because
//! launch-pad does not restart a process that exits with status 0, does not
//! report the signal that ended a process, and has no per-service budget.

use super::engine::{
	Action, Engine, ExitInfo, Failure, FailureClass, HealthProbe, Millis, Notice, Phase, Policy,
	Readiness, SIGKILL,
};
use super::ledger::{Binary, FailureRecord, Ledger, Recovered, ServiceEntry};
use super::services::ServiceDef;
use std::collections::{BTreeMap, VecDeque};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tracing::Instrument;

/// The dependency every session service has and this supervisor does not own.
pub const COMPOSITOR: &str = "compositor";

/// An exit is held back this long before it is judged, so that the loss of
/// the compositor or the end of the session, which make services exit a
/// moment before the supervisor hears of it, is not booked as their failure.
const EXIT_SETTLE: Duration = Duration::from_millis(100);

enum Ctl {
	Terminate,
	Kill,
}

enum Msg {
	StartSession(Vec<(String, String)>),
	EndSession(oneshot::Sender<()>),
	CompositorLost,
	UserStart(String),
	UserStop(String),
	Retry(String),
	SetProtection(bool),
	Exited {
		id: String,
		generation: u64,
		exit: ExitInfo,
	},
	Ready {
		id: String,
		generation: u64,
	},
	Probe {
		id: String,
		generation: u64,
		ok: bool,
	},
	/// The service uses more memory than it declares to need.
	Overgrown {
		id: String,
		generation: u64,
		mib: u64,
		limit: u64,
	},
	/// The service said that the socket to its peer is dead.
	LinkLost {
		id: String,
		generation: u64,
	},
	Package {
		id: String,
		binary: Binary,
		package: String,
	},
	CoreDump {
		seq: u64,
		path: String,
	},
	Snapshot(oneshot::Sender<String>),
}

/// The way the rest of cosmic-session talks to the supervisor.
#[derive(Clone)]
pub struct Handle {
	tx: mpsc::UnboundedSender<Msg>,
	ids: Arc<Vec<String>>,
	stop_timeout: Duration,
}

impl Handle {
	/// The compositor is up and has said which environment clients need.
	pub fn start_session(&self, env: Vec<(String, String)>) {
		_ = self.tx.send(Msg::StartSession(env));
	}

	/// Logout, shutdown or session restart. Returns when every managed
	/// process is gone (or the stop timeout has passed twice).
	pub async fn end_session(&self) {
		let (tx, rx) = oneshot::channel();
		if self.tx.send(Msg::EndSession(tx)).is_ok() {
			_ = tokio::time::timeout(self.stop_timeout * 2 + Duration::from_secs(1), rx).await;
		}
	}

	pub fn compositor_lost(&self) {
		_ = self.tx.send(Msg::CompositorLost);
	}

	pub fn knows(&self, id: &str) -> bool {
		self.ids.iter().any(|known| known == id)
	}

	pub fn user_start(&self, id: &str) {
		_ = self.tx.send(Msg::UserStart(id.to_string()));
	}

	pub fn user_stop(&self, id: &str) {
		_ = self.tx.send(Msg::UserStop(id.to_string()));
	}

	pub fn retry(&self, id: &str) {
		_ = self.tx.send(Msg::Retry(id.to_string()));
	}

	pub fn set_protection(&self, on: bool) {
		_ = self.tx.send(Msg::SetProtection(on));
	}

	/// The ledger as JSON, as it is right now.
	pub async fn ledger_json(&self) -> String {
		let (tx, rx) = oneshot::channel();
		if self.tx.send(Msg::Snapshot(tx)).is_err() {
			return String::from("{}");
		}
		rx.await.unwrap_or_else(|_| String::from("{}"))
	}
}

struct Proc {
	generation: u64,
	pid: u32,
	ctl: mpsc::UnboundedSender<Ctl>,
	watch: Option<JoinHandle<()>>,
	stderr: Arc<Mutex<VecDeque<String>>>,
	/// A restart for a dead peer socket has been asked for (once per process).
	relinking: bool,
	/// Why it is being stopped for its memory.
	overgrown: Option<String>,
	binary: Option<Binary>,
}

#[derive(Default)]
struct Info {
	binary: Option<Binary>,
	package: Option<(Binary, String)>,
	/// The last failure record of the current outage.
	last_seq: Option<u64>,
	/// The executable as it was at the last failure (quarantine watches it).
	failed_binary: Option<Binary>,
	/// Facts about the process that just ended, for its failure record.
	ended: Option<(Option<u32>, Vec<String>, Option<Binary>)>,
}

struct Supervisor {
	engine: Engine,
	defs: BTreeMap<String, ServiceDef>,
	procs: BTreeMap<String, Proc>,
	info: BTreeMap<String, Info>,
	pending_fds: BTreeMap<String, OwnedFd>,
	generation: u64,
	env: Vec<(String, String)>,
	compositor_up: bool,
	ledger: Ledger,
	ledger_path: PathBuf,
	last_saved: String,
	started: Instant,
	epoch_base_ms: u64,
	tx: mpsc::UnboundedSender<Msg>,
	conn: Option<zbus::Connection>,
	end_waiters: Vec<oneshot::Sender<()>>,
	use_scopes: bool,
}

/// The policy, or the one in the file `MESMERIZE_RECOVERY_POLICY` names (for
/// tests and diagnosis).
pub fn load_policy() -> Policy {
	let Some(path) = std::env::var_os("MESMERIZE_RECOVERY_POLICY") else {
		return Policy::default();
	};
	match std::fs::read_to_string(&path)
		.map_err(|e| e.to_string())
		.and_then(|text| serde_json::from_str::<Policy>(&text).map_err(|e| e.to_string()))
	{
		Ok(policy) => {
			warn!(
				"recovery policy read from {}",
				PathBuf::from(&path).display()
			);
			policy
		}
		Err(err) => {
			error!("recovery policy file ignored, defaults used: {err}");
			Policy::default()
		}
	}
}

/// Start the supervisor task. It lives as long as cosmic-session, across
/// session restarts.
pub fn spawn(
	policy: Policy,
	defs: Vec<ServiceDef>,
	conn: Option<zbus::Connection>,
	use_scopes: bool,
) -> Handle {
	let (tx, rx) = mpsc::unbounded_channel();
	let ids = Arc::new(defs.iter().map(|d| d.spec.id.clone()).collect::<Vec<_>>());
	let stop_timeout = Duration::from_millis(policy.stop_timeout_ms);
	let mut engine = Engine::new(policy, defs.iter().map(|d| d.spec.clone()).collect());
	let ledger_path = Ledger::path();
	let mut ledger = Ledger::load(&ledger_path);
	if !ledger.protection {
		warn!(
			"process protection is switched off (Settings, System & Accounts): failed services are not restarted"
		);
		_ = engine.set_protection(false, 0);
	}
	let now_unix_ms = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.map(|d| d.as_millis() as u64)
		.unwrap_or(0);
	ledger.supervisor = format!("cosmic-session {}", env!("CARGO_PKG_VERSION"));
	ledger.session_started_unix = now_unix_ms / 1000;
	let supervisor = Supervisor {
		engine,
		info: defs
			.iter()
			.map(|d| (d.spec.id.clone(), Info::default()))
			.collect(),
		defs: defs.into_iter().map(|d| (d.spec.id.clone(), d)).collect(),
		procs: BTreeMap::new(),
		pending_fds: BTreeMap::new(),
		generation: 0,
		env: Vec::new(),
		compositor_up: false,
		ledger,
		ledger_path,
		last_saved: String::new(),
		started: Instant::now(),
		epoch_base_ms: now_unix_ms,
		tx: tx.clone(),
		conn,
		end_waiters: Vec::new(),
		use_scopes,
	};
	tokio::spawn(supervisor.run(rx));
	Handle {
		tx,
		ids,
		stop_timeout,
	}
}

impl Supervisor {
	fn now(&self) -> Millis {
		self.started.elapsed().as_millis() as Millis
	}

	fn unix(&self, at: Millis) -> u64 {
		(self.epoch_base_ms + at) / 1000
	}

	async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Msg>) {
		let mut binary_poll = tokio::time::interval(Duration::from_millis(
			self.engine.policy.binary_poll_ms.max(100),
		));
		binary_poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
		loop {
			let deadline = self
				.engine
				.next_deadline()
				.map(|at| self.started + Duration::from_millis(at));
			let quarantined = self
				.engine
				.services()
				.any(|s| s.phase == Phase::Quarantined);
			let actions = tokio::select! {
				msg = rx.recv() => match msg {
					Some(msg) => self.message(msg),
					None => break,
				},
				_ = tokio::time::sleep_until(deadline.unwrap_or_else(Instant::now).into()),
					if deadline.is_some() =>
				{
					let now = self.now();
					self.engine.tick(now)
				}
				_ = binary_poll.tick(), if quarantined => self.poll_binaries(),
			};
			self.apply(actions);
			self.save();
			if self.engine.session_ending() && self.procs.is_empty() {
				for waiter in self.end_waiters.drain(..) {
					_ = waiter.send(());
				}
			}
		}
	}

	fn message(&mut self, msg: Msg) -> Vec<Action> {
		let now = self.now();
		match msg {
			Msg::StartSession(env) => {
				self.env = env;
				self.compositor_up = true;
				let mut actions = self.engine.start_session(now);
				actions.extend(self.engine.external_ready(COMPOSITOR, now));
				actions
			}
			Msg::EndSession(done) => {
				self.end_waiters.push(done);
				self.pending_fds.clear();
				self.engine.end_session(now)
			}
			Msg::CompositorLost => {
				self.compositor_up = false;
				Vec::new()
			}
			Msg::UserStart(id) => self.engine.user_start(&id, now),
			Msg::UserStop(id) => self.engine.user_stop(&id, now),
			Msg::Retry(id) => self.engine.retry(&id, now),
			Msg::SetProtection(on) => {
				if on != self.engine.protection() {
					warn!(
						"process protection switched {} by the user",
						if on { "on" } else { "off" }
					);
				}
				self.ledger.protection = on;
				self.engine.set_protection(on, now)
			}
			Msg::Exited {
				id,
				generation,
				mut exit,
			} => {
				let Some(proc) = self.procs.get(&id) else {
					return Vec::new();
				};
				if proc.generation != generation {
					return Vec::new();
				}
				let proc = self.procs.remove(&id).unwrap();
				if let Some(watch) = proc.watch {
					watch.abort();
				}
				let tail = proc.stderr.lock().unwrap().iter().cloned().collect();
				if let Some(info) = self.info.get_mut(&id) {
					info.ended = Some((Some(proc.pid), tail, proc.binary));
				}
				if let Some(evidence) = proc.overgrown {
					exit.evidence.push(evidence);
				}
				if !self.compositor_up {
					exit.external_down.push(COMPOSITOR.to_string());
					exit.evidence
						.push("the compositor was not running when it ended".to_string());
				}
				self.engine.exited(&id, exit, now)
			}
			Msg::Ready { id, generation } => {
				if self
					.procs
					.get(&id)
					.is_some_and(|p| p.generation == generation)
				{
					self.engine.ready(&id, now)
				} else {
					Vec::new()
				}
			}
			Msg::Probe { id, generation, ok } => {
				if self
					.procs
					.get(&id)
					.is_some_and(|p| p.generation == generation)
				{
					self.engine.probe(&id, ok, now)
				} else {
					Vec::new()
				}
			}
			Msg::Overgrown {
				id,
				generation,
				mib,
				limit,
			} => {
				let Some(proc) = self
					.procs
					.get_mut(&id)
					.filter(|p| p.generation == generation)
				else {
					return Vec::new();
				};
				let evidence = format!("it used {mib} MiB of memory; it should never need {limit}");
				warn!("{id}: {evidence}");
				proc.overgrown = Some(evidence);
				self.engine.overgrown(&id, now)
			}
			Msg::LinkLost { id, generation } => {
				// Once per process: the restart gives both sides a new socket,
				// and lines still in flight from the old process are ignored.
				if self.procs.get_mut(&id).is_some_and(|p| {
					p.generation == generation && !std::mem::replace(&mut p.relinking, true)
				}) {
					warn!(
						"{id}: its socket to {} is dead; restarting both with a new one",
						self.defs
							.get(&id)
							.and_then(|d| d.peer.as_ref())
							.map_or("its peer", |p| p.id.as_str())
					);
					self.engine.peer_restart(&id, now)
				} else {
					Vec::new()
				}
			}
			Msg::Package {
				id,
				binary,
				package,
			} => {
				for record in self.ledger.history.iter_mut() {
					if record.service == id
						&& record.package.is_none()
						&& record.binary.as_ref() == Some(&binary)
					{
						record.package = Some(package.clone());
					}
				}
				if let Some(info) = self.info.get_mut(&id) {
					info.package = Some((binary, package));
				}
				Vec::new()
			}
			Msg::CoreDump { seq, path } => {
				if let Some(record) = self.ledger.record_mut(seq) {
					record.core_dump = Some(path);
				}
				Vec::new()
			}
			Msg::Snapshot(reply) => {
				self.refresh_ledger();
				_ = reply.send(serde_json::to_string(&self.ledger).unwrap_or_default());
				Vec::new()
			}
		}
	}

	/// A quarantined service whose executable changed on disk gets a new try.
	fn poll_binaries(&mut self) -> Vec<Action> {
		let now = self.now();
		let changed: Vec<String> = self
			.engine
			.services()
			.filter(|s| s.phase == Phase::Quarantined)
			.filter(|s| {
				let current = self
					.defs
					.get(&s.spec.id)
					.and_then(|d| Binary::find(&d.executable));
				let failed = self
					.info
					.get(&s.spec.id)
					.and_then(|i| i.failed_binary.clone());
				current.is_some() && current != failed
			})
			.map(|s| s.spec.id.clone())
			.collect();
		let mut actions = Vec::new();
		for id in changed {
			info!("{id}: executable changed while quarantined, trying again");
			actions.extend(self.engine.binary_changed(&id, now));
		}
		actions
	}

	fn apply(&mut self, actions: Vec<Action>) {
		let mut queue: VecDeque<Action> = actions.into();
		while let Some(action) = queue.pop_front() {
			match action {
				Action::Spawn { id } => queue.extend(self.spawn(&id)),
				Action::Terminate { id } => {
					if let Some(proc) = self.procs.get(&id) {
						_ = proc.ctl.send(Ctl::Terminate);
					}
				}
				Action::Kill { id } => {
					if let Some(proc) = self.procs.get(&id) {
						warn!("{id}: did not stop in time, killing it");
						_ = proc.ctl.send(Ctl::Kill);
					}
				}
				Action::Watch { id } => self.watch(&id),
				Action::Notify { id, notice } => self.notify(&id, notice),
				Action::Failure { id, failure } => self.record_failure(&id, failure),
				Action::RecoveredIn {
					id,
					duration_ms,
					verified,
				} => {
					let unix_time = self.unix(self.now());
					info!(
						"{id}: back in service after {duration_ms} ms ({})",
						if verified {
							"health probe passed"
						} else {
							"ready; health unverified"
						}
					);
					if let Some(seq) = self.info.get_mut(&id).and_then(|i| i.last_seq.take())
						&& let Some(record) = self.ledger.record_mut(seq)
					{
						record.recovered = Some(Recovered {
							unix_time,
							duration_ms,
							verified,
						});
					}
				}
			}
		}
	}

	/// Spawn the service's process, or report why that was not possible.
	fn spawn(&mut self, id: &str) -> Vec<Action> {
		let now = self.now();
		let mut actions = Vec::new();
		let Some(def) = self.defs.get(id) else {
			return actions;
		};
		if !self.compositor_up {
			let exit = ExitInfo {
				external_down: vec![COMPOSITOR.to_string()],
				evidence: vec!["not started: the compositor is not running".to_string()],
				..ExitInfo::default()
			};
			return self.engine.exited(id, exit, now);
		}

		let mut env = self.env.clone();
		let mut passed_fd = None;
		if let Some(peer) = &def.peer {
			// The service and its peer talk over a socket pair made by the
			// supervisor. Whoever starts without an end waiting for it gets
			// a new pair, and the peer is restarted to take the other end.
			let fd = match self.pending_fds.remove(id) {
				Some(fd) => fd,
				None => match socket_pair() {
					Ok((mine, theirs)) => {
						self.pending_fds.insert(peer.id.clone(), theirs);
						actions.extend(self.engine.peer_restart(&peer.id, now));
						mine
					}
					Err(err) => {
						let exit = ExitInfo {
							spawn_failed: true,
							evidence: vec![format!("could not create the peer socket: {err}")],
							..ExitInfo::default()
						};
						actions.extend(self.engine.exited(id, exit, now));
						return actions;
					}
				},
			};
			env.retain(|(key, _)| key != &peer.fd_env && key != "WAYLAND_SOCKET");
			env.push((peer.fd_env.clone(), fd.as_raw_fd().to_string()));
			passed_fd = Some(fd);
		}

		let binary = Binary::find(&def.executable);
		if let Some(info) = self.info.get_mut(id) {
			info.binary = binary.clone();
		}
		let mut command = Command::new(&def.executable);
		command
			.args(&def.args)
			.envs(env)
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.stderr(Stdio::piped())
			.kill_on_drop(true);
		if let Some(fd) = &passed_fd {
			let raw = fd.as_raw_fd();
			unsafe {
				command.pre_exec(move || {
					let fd = std::os::fd::BorrowedFd::borrow_raw(raw);
					let flags = rustix::io::fcntl_getfd(fd)?;
					rustix::io::fcntl_setfd(fd, flags.difference(rustix::io::FdFlags::CLOEXEC))?;
					Ok(())
				});
			}
		}
		let mut child = match command.spawn() {
			Ok(child) => child,
			Err(err) => {
				error!("{id}: could not start {}: {err}", def.executable);
				if let Some(info) = self.info.get_mut(id) {
					info.ended = Some((None, Vec::new(), binary));
				}
				let exit = ExitInfo {
					spawn_failed: true,
					evidence: vec![format!("could not start {}: {err}", def.executable)],
					..ExitInfo::default()
				};
				actions.extend(self.engine.exited(id, exit, now));
				return actions;
			}
		};
		drop(passed_fd);
		let pid = child.id().unwrap_or(0);
		self.generation += 1;
		let generation = self.generation;
		info!("{id}: started {} (pid {pid})", def.executable);

		let span = info_span!(parent: None, "service", name = %id);
		let stderr_tail = Arc::new(Mutex::new(VecDeque::new()));
		if let Some(stdout) = child.stdout.take() {
			let span = span.clone();
			tokio::spawn(
				async move {
					let mut lines = BufReader::new(stdout).lines();
					while let Ok(Some(line)) = lines.next_line().await {
						info!("{}", line);
					}
				}
				.instrument(span),
			);
		}
		if let Some(stderr) = child.stderr.take() {
			let tail = stderr_tail.clone();
			let link_lost = def.peer.as_ref().and_then(|p| p.link_lost_line.clone());
			let tx = self.tx.clone();
			let link_id = id.to_string();
			tokio::spawn(
				async move {
					let mut lines = BufReader::new(stderr).lines();
					while let Ok(Some(line)) = lines.next_line().await {
						warn!("{}", line);
						if link_lost.as_deref().is_some_and(|mark| line.contains(mark)) {
							_ = tx.send(Msg::LinkLost {
								id: link_id.clone(),
								generation,
							});
						}
						let mut tail = tail.lock().unwrap();
						if tail.len() >= super::ledger::STDERR_LINES {
							tail.pop_front();
						}
						tail.push_back(line);
					}
				}
				.instrument(span),
			);
		}

		let scope = self.use_scopes.then(|| scope_name(&def.executable));
		#[cfg(feature = "systemd")]
		if self.use_scopes {
			let executable = def.executable.clone();
			tokio::spawn(async move {
				if let Err(err) = crate::systemd::spawn_scope(executable.clone(), vec![pid]).await {
					warn!("Failed to spawn scope for {executable}: {err}");
				}
			});
		}

		let (ctl_tx, ctl_rx) = mpsc::unbounded_channel();
		tokio::spawn(child_task(
			child,
			ctl_rx,
			self.tx.clone(),
			id.to_string(),
			generation,
			scope,
		));
		self.procs.insert(
			id.to_string(),
			Proc {
				generation,
				pid,
				ctl: ctl_tx,
				watch: None,
				stderr: stderr_tail,
				binary,
				relinking: false,
				overgrown: None,
			},
		);
		actions.extend(self.engine.spawned(id, now));
		actions
	}

	fn watch(&mut self, id: &str) {
		let (Some(def), Some(proc)) = (self.defs.get(id), self.procs.get_mut(id)) else {
			return;
		};
		let task = watch_task(
			self.conn.clone(),
			def.spec.readiness.clone(),
			def.spec.probe.clone(),
			def.spec.memory_limit_mib,
			proc.pid,
			self.engine.policy.clone(),
			self.tx.clone(),
			id.to_string(),
			proc.generation,
		);
		if let Some(old) = proc.watch.replace(tokio::spawn(task)) {
			old.abort();
		}
	}

	fn record_failure(&mut self, id: &str, failure: Failure) {
		let now = self.now();
		let unix_time = self.unix(now);
		let executable = self
			.defs
			.get(id)
			.map(|d| d.executable.clone())
			.unwrap_or_default();
		let on_disk = Binary::find(&executable);
		let Some(info) = self.info.get_mut(id) else {
			return;
		};
		let (pid, stderr_tail, ran) = info.ended.take().unwrap_or((None, Vec::new(), None));
		let binary_replaced_while_running = ran.is_some() && on_disk.is_some() && ran != on_disk;
		info.failed_binary = on_disk.clone();
		let package = info
			.package
			.as_ref()
			.filter(|(binary, _)| Some(binary) == ran.as_ref())
			.map(|(_, package)| package.clone());
		let mut evidence = failure.exit.evidence.clone();
		if failure.exit.oom_killed {
			evidence.push("systemd reports the service's scope as OOM-killed".to_string());
		}
		if binary_replaced_while_running {
			evidence.push("the executable on disk was replaced while the service ran".to_string());
		}
		error!(
			"{id}: failed ({:?}; exit code {:?}, signal {:?}; failure {} of this episode, up {} ms)",
			failure.class,
			failure.exit.code,
			failure.exit.signal,
			failure.attempt,
			failure.uptime_ms
		);
		let seq = self.ledger.push(FailureRecord {
			seq: 0,
			unix_time,
			service: id.to_string(),
			class: failure.class,
			evidence,
			exit_code: failure.exit.code,
			signal: failure.exit.signal,
			attempt: failure.attempt,
			uptime_ms: failure.uptime_ms,
			pid,
			dependencies_not_ready: failure.waiting_on,
			binary: ran.clone(),
			package: package.clone(),
			binary_replaced_while_running,
			stderr_tail,
			core_dump: None,
			recovered: None,
		});
		info.last_seq = Some(seq);

		if package.is_none()
			&& let Some(binary) = ran
		{
			tokio::spawn(package_task(self.tx.clone(), id.to_string(), binary));
		}
		if failure.class == FailureClass::Crash
			&& let Some(pid) = pid
		{
			tokio::spawn(core_dump_task(self.tx.clone(), seq, pid));
		}
	}

	fn notify(&self, id: &str, notice: Notice) {
		let Some(service) = self.engine.service(id) else {
			return;
		};
		let class = service
			.last_class
			.map(|c| format!("{c:?}"))
			.unwrap_or_else(|| "unknown".to_string());
		let (summary, body) = match notice {
			Notice::Quarantined => {
				let minutes = service
					.deadline
					.map(|at| at.saturating_sub(self.now()).div_ceil(60_000))
					.unwrap_or(0);
				(
					format!("{id} keeps failing"),
					format!(
						"It failed {} times in a row (last cause: {class}). It stays enabled; \
						 automatic restarts are paused and it will be tried again in about \
						 {minutes} min.",
						service.failures
					),
				)
			}
			Notice::Prolonged => (
				format!("{id} is still recovering"),
				format!("It failed (cause: {class}) and is not back yet."),
			),
			Notice::Degraded => (
				format!("{id} is not responding"),
				"It is running but does not answer its health check.".to_string(),
			),
			Notice::Overgrown => (
				format!("{id} uses far too much memory"),
				"It was not restarted, because Process protection is switched off. Switch it on in \
				 Settings, System & Accounts, to have it stopped and started again."
					.to_string(),
			),
			Notice::Unprotected => (
				format!("{id} stopped working"),
				format!(
					"It failed (cause: {class}) and was not restarted, because Process protection \
					 is switched off. Switch it on in Settings, System & Accounts, to bring it back."
				),
			),
			Notice::Recovered => (
				format!("{id} is working again"),
				match service.spec.probe {
					HealthProbe::None => {
						"It is running and ready. Its health cannot be checked further.".to_string()
					}
					_ => "It is running and its health check passes.".to_string(),
				},
			),
		};
		warn!("notice: {summary}: {body}");
		let Some(conn) = self.conn.clone() else {
			return;
		};
		tokio::spawn(async move {
			if let Err(err) = tokio::time::timeout(
				Duration::from_secs(3),
				send_notification(&conn, &summary, &body),
			)
			.await
			.map_err(|_| "timed out".to_string())
			.and_then(|r| r.map_err(|e| e.to_string()))
			{
				warn!("could not show the notification: {err}");
			}
		});
	}

	fn refresh_ledger(&mut self) {
		let now = self.now();
		self.ledger.updated_unix = self.unix(now);
		self.ledger.external = vec![super::ledger::External {
			name: COMPOSITOR.to_string(),
			available: self.compositor_up,
		}];
		self.ledger.services = self
			.engine
			.services()
			.map(|s| {
				let id = &s.spec.id;
				let info = self.info.get(id);
				let binary = info.and_then(|i| i.binary.clone());
				ServiceEntry {
					id: id.clone(),
					executable: self
						.defs
						.get(id)
						.map(|d| d.executable.clone())
						.unwrap_or_default(),
					package: info
						.and_then(|i| i.package.as_ref())
						.filter(|(b, _)| Some(b) == binary.as_ref())
						.map(|(_, p)| p.clone()),
					binary,
					desired: s.desired,
					phase: s.phase.clone(),
					health: s.health.clone(),
					readiness: s.spec.readiness.clone(),
					probe: s.spec.probe.clone(),
					requires: s.spec.requires.clone(),
					waiting_on: s.waiting_on.clone(),
					pid: self.procs.get(id).map(|p| p.pid),
					started_unix: s.started_at.map(|t| self.unix(t)),
					ready_unix: s
						.ready_at
						.filter(|_| s.phase == Phase::Ready)
						.map(|t| self.unix(t)),
					failures: s.failures,
					restart_budget: self.engine.policy.restart_budget,
					failures_this_session: s.total_failures,
					next_attempt_unix: s
						.deadline
						.filter(|_| matches!(s.phase, Phase::Backoff | Phase::Quarantined))
						.map(|t| self.unix(t)),
					quarantine_retries: s.quarantine_retries,
					last_failure_class: s.last_class,
					last_recovery_ms: s.last_recovery_ms,
					consecutive_probe_failures: s.probe_failures,
				}
			})
			.collect();
	}

	fn save(&mut self) {
		self.refresh_ledger();
		// The time stamp alone is no reason to write.
		let mut comparable = self.ledger.clone();
		comparable.updated_unix = 0;
		let text = serde_json::to_string(&comparable).unwrap_or_default();
		if text == self.last_saved {
			return;
		}
		match self.ledger.save(&self.ledger_path) {
			Ok(()) => self.last_saved = text,
			Err(err) => warn!(
				"could not write the recovery ledger {}: {err}",
				self.ledger_path.display()
			),
		}
	}
}

fn socket_pair() -> std::io::Result<(OwnedFd, OwnedFd)> {
	let (a, b) = std::os::unix::net::UnixStream::pair()?;
	a.set_nonblocking(true)?;
	b.set_nonblocking(true)?;
	Ok((OwnedFd::from(a), OwnedFd::from(b)))
}

fn scope_name(executable: &str) -> String {
	format!(
		"{}.scope",
		executable.rsplit('/').next().unwrap_or(executable)
	)
}

/// Owns the child: waits for it, and signals it only while it is unreaped, so
/// a signal can never reach a process that reused the pid.
async fn child_task(
	mut child: Child,
	mut ctl: mpsc::UnboundedReceiver<Ctl>,
	tx: mpsc::UnboundedSender<Msg>,
	id: String,
	generation: u64,
	scope: Option<String>,
) {
	let pid = child.id();
	let status = loop {
		tokio::select! {
			status = child.wait() => break status,
			Some(request) = ctl.recv() => match request {
				Ctl::Terminate => {
					if let Some(pid) = pid.and_then(|p| rustix::process::Pid::from_raw(p as i32))
						&& let Err(err) =
							rustix::process::kill_process(pid, rustix::process::Signal::TERM)
					{
						warn!("{id}: could not send SIGTERM: {err}");
					}
				}
				Ctl::Kill => {
					if let Err(err) = child.start_kill() {
						warn!("{id}: could not send SIGKILL: {err}");
					}
				}
			},
		}
	};
	let mut exit = ExitInfo::default();
	match status {
		Ok(status) => {
			exit.code = status.code();
			exit.signal = status.signal();
		}
		Err(err) => exit
			.evidence
			.push(format!("waiting for the process failed: {err}")),
	}
	if exit.signal == Some(SIGKILL)
		&& let Some(scope) = scope
	{
		exit.oom_killed = scope_oom_killed(&scope).await;
	}
	tokio::time::sleep(EXIT_SETTLE).await;
	_ = tx.send(Msg::Exited {
		id,
		generation,
		exit,
	});
}

/// Whether systemd recorded an OOM kill against the service's scope. The
/// failed scope is then cleared so that the next start can use the name.
async fn scope_oom_killed(scope: &str) -> bool {
	let show = Command::new("systemctl")
		.args(["--user", "show", scope, "-p", "Result", "--value"])
		.stdin(Stdio::null())
		.stderr(Stdio::null())
		.output();
	let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(2), show).await else {
		return false;
	};
	if String::from_utf8_lossy(&output.stdout).trim() != "oom-kill" {
		return false;
	}
	let reset = Command::new("systemctl")
		.args(["--user", "reset-failed", scope])
		.stdin(Stdio::null())
		.stderr(Stdio::null())
		.status();
	_ = tokio::time::timeout(Duration::from_secs(2), reset).await;
	true
}

async fn owner_pid(conn: &zbus::Connection, name: &str) -> Option<u32> {
	let proxy = zbus::fdo::DBusProxy::new(conn).await.ok()?;
	let name = zbus::names::BusName::try_from(name).ok()?;
	proxy.get_connection_unix_process_id(name).await.ok()
}

/// A bounded round trip to the service. Any answer from the service itself
/// counts, an error reply included: it shows that its bus dispatch is alive.
async fn ping(conn: &zbus::Connection, name: &str, pid: u32) -> bool {
	if owner_pid(conn, name).await != Some(pid) {
		return false;
	}
	match conn
		.call_method(
			Some(name),
			"/",
			Some("org.freedesktop.DBus.Peer"),
			"Ping",
			&(),
		)
		.await
	{
		Ok(_) => true,
		Err(zbus::Error::MethodError(error, _, _)) => !matches!(
			error.as_str(),
			"org.freedesktop.DBus.Error.ServiceUnknown"
				| "org.freedesktop.DBus.Error.NameHasNoOwner"
				| "org.freedesktop.DBus.Error.NoReply"
				| "org.freedesktop.DBus.Error.Timeout"
				| "org.freedesktop.DBus.Error.TimedOut"
				| "org.freedesktop.DBus.Error.Disconnected"
		),
		Err(_) => false,
	}
}

#[allow(clippy::too_many_arguments)]
async fn watch_task(
	conn: Option<zbus::Connection>,
	readiness: Readiness,
	probe: HealthProbe,
	memory_limit_mib: Option<u64>,
	pid: u32,
	policy: Policy,
	tx: mpsc::UnboundedSender<Msg>,
	id: String,
	generation: u64,
) {
	match readiness {
		Readiness::AliveFor(ms) => tokio::time::sleep(Duration::from_millis(ms)).await,
		Readiness::DbusName(name) => {
			let Some(conn) = &conn else {
				warn!("{id}: no session bus, readiness cannot be shown");
				return;
			};
			let mut wait = Duration::from_millis(100);
			while owner_pid(conn, &name).await != Some(pid) {
				tokio::time::sleep(wait).await;
				wait = (wait * 2).min(Duration::from_secs(2));
			}
		}
	}
	if tx
		.send(Msg::Ready {
			id: id.clone(),
			generation,
		})
		.is_err()
	{
		return;
	}
	let watch_memory = {
		let (tx, id, policy) = (tx.clone(), id.clone(), policy.clone());
		async move {
			if let Some(limit) = memory_limit_mib {
				watch_memory(limit, pid, &policy, &tx, &id, generation).await;
			}
		}
	};
	tokio::join!(
		watch_memory,
		watch_health(conn, probe, pid, &policy, &tx, &id, generation)
	);
}

/// Resident and swapped memory of a process, MiB.
fn memory_mib(pid: u32) -> Option<u64> {
	let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
	let kib: u64 = status
		.lines()
		.filter(|l| l.starts_with("VmRSS:") || l.starts_with("VmSwap:"))
		.filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
		.sum();
	Some(kib / 1024)
}

/// Reports once, then leaves: the supervisor stops the process, or the user
/// has switched that off and is told once.
async fn watch_memory(
	limit: u64,
	pid: u32,
	policy: &Policy,
	tx: &mpsc::UnboundedSender<Msg>,
	id: &str,
	generation: u64,
) {
	let mut strikes = 0;
	loop {
		tokio::time::sleep(Duration::from_millis(policy.memory_interval_ms)).await;
		let Some(mib) = memory_mib(pid) else {
			return;
		};
		strikes = if mib > limit { strikes + 1 } else { 0 };
		if strikes >= policy.memory_strikes.max(1) {
			_ = tx.send(Msg::Overgrown {
				id: id.to_string(),
				generation,
				mib,
				limit,
			});
			return;
		}
	}
}

async fn watch_health(
	conn: Option<zbus::Connection>,
	probe: HealthProbe,
	pid: u32,
	policy: &Policy,
	tx: &mpsc::UnboundedSender<Msg>,
	id: &str,
	generation: u64,
) {
	let HealthProbe::DbusPing(name) = probe else {
		return;
	};
	let Some(conn) = conn else {
		return;
	};
	loop {
		let ok = tokio::time::timeout(
			Duration::from_millis(policy.probe_timeout_ms),
			ping(&conn, &name, pid),
		)
		.await
		.unwrap_or(false);
		if tx
			.send(Msg::Probe {
				id: id.to_string(),
				generation,
				ok,
			})
			.is_err()
		{
			return;
		}
		tokio::time::sleep(Duration::from_millis(policy.probe_interval_ms)).await;
	}
}

/// Ask pacman which package owns the executable. Off the recovery path; a
/// system without pacman simply has no package information.
async fn package_task(tx: mpsc::UnboundedSender<Msg>, id: String, binary: Binary) {
	let query = Command::new("pacman")
		.arg("-Qo")
		.arg(&binary.path)
		.env("LC_ALL", "C")
		.stdin(Stdio::null())
		.stderr(Stdio::null())
		.output();
	let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(5), query).await else {
		return;
	};
	if !output.status.success() {
		return;
	}
	let text = String::from_utf8_lossy(&output.stdout);
	if let Some((_, owner)) = text.trim().rsplit_once(" is owned by ") {
		_ = tx.send(Msg::Package {
			id,
			binary,
			package: owner.to_string(),
		});
	}
}

/// Look for the core dump systemd-coredump keeps for this pid.
async fn core_dump_task(tx: mpsc::UnboundedSender<Msg>, seq: u64, pid: u32) {
	tokio::time::sleep(Duration::from_secs(3)).await;
	let needle = format!(".{pid}.");
	let Ok(entries) = std::fs::read_dir("/var/lib/systemd/coredump") else {
		return;
	};
	for entry in entries.flatten() {
		let name = entry.file_name().to_string_lossy().into_owned();
		if name.starts_with("core.") && name.contains(&needle) {
			_ = tx.send(Msg::CoreDump {
				seq,
				path: entry.path().display().to_string(),
			});
			return;
		}
	}
}

async fn send_notification(conn: &zbus::Connection, summary: &str, body: &str) -> zbus::Result<()> {
	// Never let this call start some other notification daemon.
	let proxy = zbus::fdo::DBusProxy::new(conn).await?;
	let name = zbus::names::BusName::try_from("org.freedesktop.Notifications")?;
	if !proxy.name_has_owner(name).await? {
		return Err(zbus::Error::Failure(
			"no notification service is running".to_string(),
		));
	}
	let hints: std::collections::HashMap<&str, zbus::Variant<'_>> =
		std::collections::HashMap::new();
	conn.call_method(
		Some("org.freedesktop.Notifications"),
		"/org/freedesktop/Notifications",
		Some("org.freedesktop.Notifications"),
		"Notify",
		&(
			"Mesmerize",
			0u32,
			"dialog-warning-symbolic",
			summary,
			body,
			Vec::<&str>::new(),
			hints,
			-1i32,
		),
	)
	.await?;
	Ok(())
}

#[cfg(test)]
mod live_tests {
	use super::*;

	/// Needs the real systemd user manager, so it is not part of the
	/// isolated suite: `cargo test --no-default-features -- --ignored oom`.
	/// It starts one scope with a 48 MiB limit and a few seconds of life.
	#[tokio::test]
	#[ignore]
	async fn oom_kill_is_read_from_the_scope_and_the_scope_is_cleared() {
		let unit = format!("mz-recovery-oomtest-{}", std::process::id());
		let scope = format!("{unit}.scope");
		let status = Command::new("systemd-run")
			.args([
				"--user",
				"--scope",
				"-q",
				"-p",
				"MemoryMax=48M",
				"-p",
				"MemorySwapMax=0",
			])
			.arg(format!("--unit={unit}"))
			.args([
				"python3",
				"-c",
				"b=[]\nwhile True: b.append(bytearray(8<<20))",
			])
			.stderr(Stdio::null())
			.status()
			.await
			.unwrap();
		assert_eq!(
			status.signal(),
			Some(SIGKILL),
			"the hog was not killed: {status:?}"
		);
		assert!(
			scope_oom_killed(&scope).await,
			"OOM kill not read from {scope}"
		);
		// Cleared: a second look finds nothing, and the name is free again.
		assert!(!scope_oom_killed(&scope).await);

		// Control: SIGKILL without memory pressure is not called an OOM kill.
		let unit = format!("mz-recovery-killtest-{}", std::process::id());
		let status = Command::new("systemd-run")
			.args(["--user", "--scope", "-q"])
			.arg(format!("--unit={unit}"))
			.args([
				"python3",
				"-c",
				"import os,signal; os.kill(os.getpid(), signal.SIGKILL)",
			])
			.stderr(Stdio::null())
			.status()
			.await
			.unwrap();
		assert_eq!(status.signal(), Some(SIGKILL));
		assert!(!scope_oom_killed(&format!("{unit}.scope")).await);
	}
}
