// SPDX-License-Identifier: GPL-3.0-only
//! The recovery decisions, as a state machine with no I/O and no clock of its
//! own: every call is given the current time, and answers with the actions the
//! runtime must carry out. This is what makes the fault-injection tests
//! deterministic.
//!
//! Policy: docs/architecture/process-recovery.md in the Mesmerize repository.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Milliseconds on the supervisor's monotonic clock.
pub type Millis = u64;

pub const SIGKILL: i32 = 9;
pub const SIGTERM: i32 = 15;
/// What a service waits on (`waiting_on`) while the first ones come up.
pub const START_ORDER: &str = "start order";
const SIGHUP: i32 = 1;
const SIGINT: i32 = 2;
const SIGQUIT: i32 = 3;
const SIGILL: i32 = 4;
const SIGTRAP: i32 = 5;
const SIGABRT: i32 = 6;
const SIGBUS: i32 = 7;
const SIGFPE: i32 = 8;
const SIGSEGV: i32 = 11;
const SIGSYS: i32 = 31;

/// Timing and budgets. One set for the whole supervisor.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
	/// Failures allowed inside one episode before the service is quarantined.
	pub restart_budget: u32,
	/// Delay before the first restart; doubles with each further failure.
	pub backoff_base_ms: Millis,
	/// Upper bound of that delay.
	pub backoff_cap_ms: Millis,
	/// Uninterrupted verified-healthy time after which the budget is reset.
	pub healthy_reset_ms: Millis,
	/// The same for services whose health cannot be verified (ready only).
	pub unverified_reset_ms: Millis,
	/// First automatic retry out of quarantine; doubles with each failed retry.
	pub quarantine_retry_ms: Millis,
	/// Upper bound of that interval.
	pub quarantine_retry_cap_ms: Millis,
	/// A started service that is not ready after this long is degraded.
	pub ready_timeout_ms: Millis,
	/// How long the rest of the session waits for the `starts_first` services.
	pub first_start_ms: Millis,
	/// SIGTERM is followed by SIGKILL after this long.
	pub stop_timeout_ms: Millis,
	/// Time between health probes of one service.
	pub probe_interval_ms: Millis,
	/// One probe may take this long.
	pub probe_timeout_ms: Millis,
	/// Time between looks at the memory of a service that declares a limit.
	pub memory_interval_ms: Millis,
	/// Looks in a row above the limit before the service is stopped: one
	/// short peak is no reason.
	pub memory_strikes: u32,
	/// A service stopped for its memory gets its restart budget back only
	/// after running this long. It looks healthy while it grows, so the
	/// ordinary healthy time would let it grow and restart for ever.
	pub overgrown_reset_ms: Millis,
	/// Consecutive failed probes before the service counts as degraded.
	pub probe_failures: u32,
	/// A recovery that takes longer than this is reported to the user.
	pub prolonged_recovery_ms: Millis,
	/// How often the executables of quarantined services are checked for
	/// change (a package update ends quarantine).
	pub binary_poll_ms: Millis,
}

impl Default for Policy {
	fn default() -> Self {
		Self {
			restart_budget: 5,
			backoff_base_ms: 100,
			backoff_cap_ms: 30_000,
			healthy_reset_ms: 60_000,
			unverified_reset_ms: 300_000,
			quarantine_retry_ms: 300_000,
			quarantine_retry_cap_ms: 3_600_000,
			ready_timeout_ms: 15_000,
			first_start_ms: 1_000,
			stop_timeout_ms: 3_000,
			probe_interval_ms: 15_000,
			probe_timeout_ms: 2_000,
			memory_interval_ms: 5_000,
			memory_strikes: 3,
			overgrown_reset_ms: 3_600_000,
			probe_failures: 3,
			prolonged_recovery_ms: 20_000,
			binary_poll_ms: 30_000,
		}
	}
}

impl Policy {
	/// Delay before restart number `failures` (1 = first failure).
	pub fn backoff(&self, failures: u32) -> Millis {
		let shift = failures.saturating_sub(1).min(32);
		self.backoff_base_ms
			.saturating_mul(1u64 << shift)
			.min(self.backoff_cap_ms)
	}

	/// Interval before automatic retry number `retries` (0 = first) out of
	/// quarantine.
	pub fn quarantine_interval(&self, retries: u32) -> Millis {
		self.quarantine_retry_ms
			.saturating_mul(1u64 << retries.min(32))
			.min(self.quarantine_retry_cap_ms)
	}
}

/// How a service shows that it is ready.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
	/// The process itself owns this well-known session bus name.
	DbusName(String),
	/// Nothing better is known: the process has stayed up this long. Weak.
	AliveFor(Millis),
}

/// How a service's health is checked while it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthProbe {
	/// A bounded `org.freedesktop.DBus.Peer.Ping` round trip to this name,
	/// still owned by the process. Shows that its bus dispatch is alive; it
	/// is not proof that everything the service does works.
	DbusPing(String),
	/// No probe: health stays unverified.
	None,
}

/// What the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Desired {
	Running,
	Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
	/// No probe declared, or none has finished yet.
	Unverified,
	Healthy,
	/// Readiness or the probe is failing while the process runs.
	Degraded,
}

/// Why a failure happened, as far as the evidence goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureClass {
	/// A declared dependency was not ready when the service failed.
	DependencyUnavailable,
	/// The kernel's OOM killer is recorded against the service's own cgroup.
	MemoryPressure,
	/// It used more memory than it declares to need, several looks in a
	/// row, and the supervisor stopped it.
	Overgrown,
	/// The service exited with a status it declares as "bad configuration".
	ConfigurationFailure,
	/// The program could not be executed at all (missing, not executable,
	/// missing library).
	BinaryFailure,
	/// The health probe stopped answering and the supervisor restarted it.
	Hang,
	/// Ended by a fault signal (SIGSEGV, SIGABRT, ...). The cause of the
	/// fault is not known.
	Crash,
	/// Ended by a termination signal the supervisor did not send.
	ExternalTermination,
	/// Exit status 0 without any lifecycle request.
	UnexpectedCleanExit,
	/// A non-zero exit status and nothing else to go on.
	Unknown,
}

/// What the runtime saw when a process ended or could not be started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExitInfo {
	pub code: Option<i32>,
	pub signal: Option<i32>,
	/// The executable could not be spawned (the error's text is in
	/// `evidence`).
	pub spawn_failed: bool,
	/// The OOM killer is recorded against this service's own cgroup.
	pub oom_killed: bool,
	/// Dependencies outside the managed set (the compositor) that were down
	/// when the process ended.
	pub external_down: Vec<String>,
	/// Extra facts for the ledger, each one something that was observed.
	pub evidence: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
	/// Not started in this session yet.
	Idle,
	/// Waiting for declared dependencies to be ready.
	WaitingDependency,
	/// The runtime has been asked to spawn it.
	Spawning,
	/// The process exists; readiness not shown yet.
	Started,
	/// The readiness criterion is met.
	Ready,
	/// Waiting out the delay before the next restart.
	Backoff,
	/// Too many failures: still enabled, restarts paused.
	Quarantined,
	/// The supervisor asked it to stop and waits for the exit.
	Stopping,
	/// Not running, on request.
	Stopped,
	/// The service left with status 0 and declares that as "done for this
	/// session". Not a failure; started again with the next session.
	Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterStop {
	/// Stay stopped (user request or session end).
	Stay,
	/// Start again at once; not a failure (peer socket renewal).
	Respawn,
	/// Start again through failure accounting, as a hang.
	Hang,
	/// The same, for a service that used too much memory.
	Overgrown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
	/// Quarantined: the user may need to act.
	Quarantined,
	/// Recovery is taking long.
	Prolonged,
	/// The service runs but its probe fails.
	Degraded,
	/// It uses far too much memory and the user's switch is off.
	Overgrown,
	/// Back in service after one of the above was reported.
	Recovered,
	/// Failed while the user's switch was off: not restarted.
	Unprotected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
	Spawn {
		id: String,
	},
	/// SIGTERM now; the engine asks for `Kill` if it does not exit in time.
	Terminate {
		id: String,
	},
	Kill {
		id: String,
	},
	/// Start readiness checks and, once ready, health probes.
	Watch {
		id: String,
	},
	Notify {
		id: String,
		notice: Notice,
	},
	/// A failure to append to the ledger's history.
	Failure {
		id: String,
		failure: Failure,
	},
	/// The service is back: fill in the last failure's recovery fields.
	RecoveredIn {
		id: String,
		duration_ms: Millis,
		verified: bool,
	},
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
	pub class: FailureClass,
	pub exit: ExitInfo,
	/// Failures inside the current episode, this one included.
	pub attempt: u32,
	pub uptime_ms: Millis,
	pub waiting_on: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Spec {
	pub id: String,
	pub readiness: Readiness,
	pub probe: HealthProbe,
	/// Other managed services that must be ready first.
	pub requires: Vec<String>,
	/// Started ahead of the rest of the session. The others wait until it is
	/// ready, but only for `Policy::first_start_ms`: this is an order, not a
	/// dependency, and a broken service must not hold up the desktop.
	pub starts_first: bool,
	/// Restart when the probe keeps failing. Off: mark degraded and report.
	pub restart_on_hang: bool,
	/// Most memory (resident and swapped, MiB) it can have a use for. Above
	/// that it is stopped and started again. `None`: not looked at.
	pub memory_limit_mib: Option<u64>,
	/// Exit statuses the service documents as "bad configuration".
	pub config_exit_codes: Vec<i32>,
	/// Started with the session, or only on request.
	pub autostart: bool,
	/// The service declares that leaving with status 0 means it has done
	/// its work for this session. Without this declaration a clean exit
	/// nobody asked for is a failure like any other.
	pub clean_exit_finishes: bool,
}

#[derive(Clone, Debug)]
pub struct Service {
	pub spec: Spec,
	pub desired: Desired,
	pub phase: Phase,
	pub health: Health,
	/// Failures in the current episode.
	pub failures: u32,
	/// Failures since the session started.
	pub total_failures: u32,
	pub quarantine_retries: u32,
	pub phase_since: Millis,
	/// When the phase ends by itself (backoff, quarantine retry, stop
	/// timeout, readiness timeout).
	pub deadline: Option<Millis>,
	pub started_at: Option<Millis>,
	pub ready_at: Option<Millis>,
	pub healthy_since: Option<Millis>,
	pub failed_at: Option<Millis>,
	pub waiting_on: Vec<String>,
	pub last_class: Option<FailureClass>,
	pub last_recovery_ms: Option<Millis>,
	pub probe_failures: u32,
	after_stop: AfterStop,
	kill_sent: bool,
	notified: Option<Notice>,
	prolonged_checked: bool,
	recovery_reported: bool,
}

impl Service {
	fn new(spec: Spec) -> Self {
		let desired = if spec.autostart {
			Desired::Running
		} else {
			Desired::Stopped
		};
		Self {
			spec,
			desired,
			phase: Phase::Idle,
			health: Health::Unverified,
			failures: 0,
			total_failures: 0,
			quarantine_retries: 0,
			phase_since: 0,
			deadline: None,
			started_at: None,
			ready_at: None,
			healthy_since: None,
			failed_at: None,
			waiting_on: Vec::new(),
			last_class: None,
			last_recovery_ms: None,
			probe_failures: 0,
			after_stop: AfterStop::Stay,
			kill_sent: false,
			notified: None,
			prolonged_checked: false,
			recovery_reported: true,
		}
	}

	#[cfg(test)]
	pub fn has_process(&self) -> bool {
		matches!(self.phase, Phase::Started | Phase::Ready | Phase::Stopping)
	}

	fn set(&mut self, phase: Phase, now: Millis, deadline: Option<Millis>) {
		self.phase = phase;
		self.phase_since = now;
		self.deadline = deadline;
	}
}

pub struct Engine {
	pub policy: Policy,
	services: BTreeMap<String, Service>,
	/// Start order, as declared.
	order: Vec<String>,
	session_ending: bool,
	/// While the `starts_first` services come up: when the others start anyway.
	first_start_until: Option<Millis>,
	/// The user's switch. Off: a failed service is recorded and reported, and
	/// stays down until it is started by hand or the switch is on again.
	protection: bool,
}

impl Engine {
	pub fn new(policy: Policy, specs: Vec<Spec>) -> Self {
		let order = specs.iter().map(|s| s.id.clone()).collect();
		let services = specs
			.into_iter()
			.map(|s| (s.id.clone(), Service::new(s)))
			.collect();
		Self {
			policy,
			services,
			order,
			session_ending: false,
			first_start_until: None,
			protection: true,
		}
	}

	pub fn protection(&self) -> bool {
		self.protection
	}

	/// The user's switch for automatic recovery. Switching it on tries every
	/// service again that failed while it was off.
	pub fn set_protection(&mut self, on: bool, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let was = std::mem::replace(&mut self.protection, on);
		if on && !was {
			let held: Vec<String> = self
				.order
				.iter()
				.filter(|id| {
					self.services.get(*id).is_some_and(|s| {
						s.phase == Phase::Quarantined && s.notified == Some(Notice::Unprotected)
					})
				})
				.cloned()
				.collect();
			for id in held {
				self.launch(&id, now, &mut out);
			}
		}
		out
	}

	pub fn service(&self, id: &str) -> Option<&Service> {
		self.services.get(id)
	}

	pub fn services(&self) -> impl Iterator<Item = &Service> {
		self.order.iter().filter_map(|id| self.services.get(id))
	}

	pub fn session_ending(&self) -> bool {
		self.session_ending
	}

	/// The earliest time `tick` has something to do.
	pub fn next_deadline(&self) -> Option<Millis> {
		self.services
			.values()
			.flat_map(|s| {
				let reset = match (&s.phase, s.failures > 0 || !s.recovery_reported) {
					(Phase::Ready, true) => self.reset_due(s),
					_ => None,
				};
				let prolonged = (!s.prolonged_checked && !s.recovery_reported)
					.then(|| s.failed_at.map(|t| t + self.policy.prolonged_recovery_ms))
					.flatten();
				[s.deadline, reset, prolonged]
			})
			.flatten()
			.chain(self.first_start_until)
			.min()
	}

	fn reset_due(&self, s: &Service) -> Option<Millis> {
		if s.last_class == Some(FailureClass::Overgrown) {
			return s.started_at.map(|t| t + self.policy.overgrown_reset_ms);
		}
		match (&s.spec.probe, s.healthy_since, s.ready_at) {
			(HealthProbe::None, _, Some(ready)) => Some(ready + self.policy.unverified_reset_ms),
			(_, Some(healthy), _) => Some(healthy + self.policy.healthy_reset_ms),
			_ => None,
		}
	}

	fn deps_not_ready(&self, id: &str) -> Vec<String> {
		let Some(s) = self.services.get(id) else {
			return Vec::new();
		};
		s.spec
			.requires
			.iter()
			.filter(|dep| {
				self.services
					.get(*dep)
					.is_none_or(|d| d.phase != Phase::Ready)
			})
			.cloned()
			.collect()
	}

	/// Start `id` now, or park it until its dependencies are ready.
	fn launch(&mut self, id: &str, now: Millis, out: &mut Vec<Action>) {
		let missing = self.deps_not_ready(id);
		let Some(s) = self.services.get_mut(id) else {
			return;
		};
		if self.session_ending || s.desired != Desired::Running {
			return;
		}
		s.probe_failures = 0;
		s.health = Health::Unverified;
		s.healthy_since = None;
		s.ready_at = None;
		s.kill_sent = false;
		s.after_stop = AfterStop::Stay;
		if missing.is_empty() {
			s.waiting_on.clear();
			s.set(Phase::Spawning, now, None);
			out.push(Action::Spawn { id: id.to_string() });
		} else {
			s.waiting_on = missing;
			s.set(Phase::WaitingDependency, now, None);
		}
	}

	/// The session is up: start everything that is wanted.
	pub fn start_session(&mut self, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		self.session_ending = false;
		self.first_start_until = None;
		let (first, rest): (Vec<String>, Vec<String>) = self
			.order
			.iter()
			.filter(|id| {
				let s = &self.services[*id];
				s.desired == Desired::Running
					&& matches!(
						s.phase,
						Phase::Idle
							| Phase::Stopped
							| Phase::Finished
							| Phase::WaitingDependency
							| Phase::Quarantined
							| Phase::Backoff
					)
			})
			.cloned()
			.partition(|id| self.services[id].spec.starts_first);
		for id in &first {
			self.launch(id, now, &mut out);
		}
		if first.is_empty() {
			for id in rest {
				self.launch(&id, now, &mut out);
			}
		} else {
			self.first_start_until = Some(now + self.policy.first_start_ms);
			for id in rest {
				if let Some(s) = self.services.get_mut(&id) {
					s.waiting_on = vec![START_ORDER.to_string()];
					s.set(Phase::WaitingDependency, now, None);
				}
			}
		}
		out
	}

	/// The `starts_first` services are ready, or have had their time: start
	/// the rest of the session, in the declared order.
	fn finish_first_start(&mut self, now: Millis, out: &mut Vec<Action>) {
		self.first_start_until = None;
		for id in self.order.clone() {
			let s = &self.services[&id];
			if s.phase == Phase::WaitingDependency && s.waiting_on.iter().any(|w| w == START_ORDER)
			{
				self.launch(&id, now, out);
			}
		}
	}

	/// A dependency outside the managed set is available again.
	pub fn external_ready(&mut self, name: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let waiting: Vec<String> = self
			.services
			.values()
			.filter(|d| {
				d.phase == Phase::WaitingDependency && d.waiting_on.iter().any(|w| w == name)
			})
			.map(|d| d.spec.id.clone())
			.collect();
		for id in waiting {
			self.launch(&id, now, &mut out);
		}
		out
	}

	/// Logout, shutdown, session restart: overrides every pending recovery.
	pub fn end_session(&mut self, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		self.session_ending = true;
		self.first_start_until = None;
		let stop_timeout = self.policy.stop_timeout_ms;
		for s in self.services.values_mut() {
			match s.phase {
				Phase::Started | Phase::Ready => {
					s.after_stop = AfterStop::Stay;
					s.kill_sent = false;
					s.set(Phase::Stopping, now, Some(now + stop_timeout));
					out.push(Action::Terminate {
						id: s.spec.id.clone(),
					});
				}
				Phase::Stopping => s.after_stop = AfterStop::Stay,
				// A spawn in flight is dealt with in `spawned`.
				Phase::Spawning => {}
				_ => s.set(Phase::Stopped, now, None),
			}
		}
		out
	}

	/// The user (or a setting) wants the service running.
	pub fn user_start(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let Some(s) = self.services.get_mut(id) else {
			return out;
		};
		s.desired = Desired::Running;
		match s.phase {
			Phase::Idle
			| Phase::Stopped
			| Phase::Finished
			| Phase::Quarantined
			| Phase::Backoff => {
				if matches!(s.phase, Phase::Stopped | Phase::Idle | Phase::Finished) {
					s.failures = 0;
					s.quarantine_retries = 0;
				}
				self.launch(id, now, &mut out);
			}
			// It is on its way down from a user stop: come back up afterwards.
			Phase::Stopping => s.after_stop = AfterStop::Respawn,
			_ => {}
		}
		out
	}

	/// The user (or a setting) wants the service stopped. Overrides recovery.
	pub fn user_stop(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let stop_timeout = self.policy.stop_timeout_ms;
		let Some(s) = self.services.get_mut(id) else {
			return out;
		};
		s.desired = Desired::Stopped;
		match s.phase {
			Phase::Started | Phase::Ready => {
				s.after_stop = AfterStop::Stay;
				s.kill_sent = false;
				s.set(Phase::Stopping, now, Some(now + stop_timeout));
				out.push(Action::Terminate { id: id.to_string() });
			}
			Phase::Stopping => s.after_stop = AfterStop::Stay,
			Phase::Spawning => {}
			_ => {
				s.waiting_on.clear();
				s.set(Phase::Stopped, now, None);
			}
		}
		out
	}

	/// Explicit Retry: leave backoff or quarantine now.
	pub fn retry(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		if let Some(s) = self.services.get(id)
			&& matches!(s.phase, Phase::Quarantined | Phase::Backoff)
		{
			self.launch(id, now, &mut out);
		}
		out
	}

	/// The service's executable changed on disk (a package update, say).
	pub fn binary_changed(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		if let Some(s) = self.services.get(id)
			&& s.phase == Phase::Quarantined
		{
			self.launch(id, now, &mut out);
		}
		out
	}

	/// The peer that shares a socket with `id` is being started with a new
	/// socket: `id` must be restarted to take the other end. Not a failure.
	pub fn peer_restart(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let stop_timeout = self.policy.stop_timeout_ms;
		if let Some(s) = self.services.get_mut(id)
			&& matches!(s.phase, Phase::Started | Phase::Ready)
		{
			s.after_stop = AfterStop::Respawn;
			s.kill_sent = false;
			s.set(Phase::Stopping, now, Some(now + stop_timeout));
			out.push(Action::Terminate { id: id.to_string() });
		}
		out
	}

	/// The runtime spawned the process.
	pub fn spawned(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let stop_timeout = self.policy.stop_timeout_ms;
		let ready_timeout = self.policy.ready_timeout_ms;
		let ending = self.session_ending;
		let Some(s) = self.services.get_mut(id) else {
			return out;
		};
		if s.phase != Phase::Spawning {
			return out;
		}
		s.started_at = Some(now);
		if ending || s.desired == Desired::Stopped {
			// A stop arrived while the spawn was in flight: the stop wins.
			s.after_stop = AfterStop::Stay;
			s.set(Phase::Stopping, now, Some(now + stop_timeout));
			out.push(Action::Terminate { id: id.to_string() });
			return out;
		}
		s.set(Phase::Started, now, Some(now + ready_timeout));
		out.push(Action::Watch { id: id.to_string() });
		out
	}

	/// The readiness criterion is met.
	pub fn ready(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let Some(s) = self.services.get_mut(id) else {
			return out;
		};
		if s.phase != Phase::Started {
			return out;
		}
		s.ready_at = Some(now);
		if s.health == Health::Degraded {
			s.health = Health::Unverified;
		}
		s.set(Phase::Ready, now, None);
		if s.spec.probe == HealthProbe::None {
			Self::report_recovery(s, now, false, &mut out);
		}
		// Dependants that were waiting for this one.
		let waiting: Vec<String> = self
			.services
			.values()
			.filter(|d| d.phase == Phase::WaitingDependency && d.waiting_on.iter().any(|w| w == id))
			.map(|d| d.spec.id.clone())
			.collect();
		for dep in waiting {
			self.launch(&dep, now, &mut out);
		}
		if self.first_start_until.is_some()
			&& self.services.values().all(|s| {
				!s.spec.starts_first || s.desired == Desired::Stopped || s.phase == Phase::Ready
			}) {
			self.finish_first_start(now, &mut out);
		}
		// A dependency is back: quarantined dependants get another go.
		let quarantined: Vec<String> = self
			.services
			.values()
			.filter(|d| d.phase == Phase::Quarantined && d.spec.requires.iter().any(|r| r == id))
			.map(|d| d.spec.id.clone())
			.collect();
		for dep in quarantined {
			self.launch(&dep, now, &mut out);
		}
		out
	}

	fn report_recovery(s: &mut Service, now: Millis, verified: bool, out: &mut Vec<Action>) {
		if s.recovery_reported {
			return;
		}
		s.recovery_reported = true;
		let duration_ms = now.saturating_sub(s.failed_at.unwrap_or(now));
		s.last_recovery_ms = Some(duration_ms);
		out.push(Action::RecoveredIn {
			id: s.spec.id.clone(),
			duration_ms,
			verified,
		});
		// Only say "recovered" to the user when it is verified, or when
		// nothing better than readiness can be had for this service.
		if s.notified.is_some() && s.notified != Some(Notice::Quarantined) {
			s.notified = None;
			out.push(Action::Notify {
				id: s.spec.id.clone(),
				notice: Notice::Recovered,
			});
		}
	}

	/// One health probe finished.
	pub fn probe(&mut self, id: &str, ok: bool, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let limit = self.policy.probe_failures;
		let stop_timeout = self.policy.stop_timeout_ms;
		let Some(s) = self.services.get_mut(id) else {
			return out;
		};
		if s.phase != Phase::Ready {
			return out;
		}
		if ok {
			s.probe_failures = 0;
			if s.health != Health::Healthy {
				s.health = Health::Healthy;
				s.healthy_since = Some(now);
			}
			Self::report_recovery(s, now, true, &mut out);
			if s.notified == Some(Notice::Degraded) {
				s.notified = None;
				out.push(Action::Notify {
					id: id.to_string(),
					notice: Notice::Recovered,
				});
			}
			return out;
		}
		s.probe_failures += 1;
		if s.probe_failures < limit {
			return out;
		}
		s.health = Health::Degraded;
		s.healthy_since = None;
		if s.spec.restart_on_hang {
			s.after_stop = AfterStop::Hang;
			s.kill_sent = false;
			s.set(Phase::Stopping, now, Some(now + stop_timeout));
			out.push(Action::Terminate { id: id.to_string() });
		} else if s.probe_failures == limit && s.notified.is_none() {
			s.notified = Some(Notice::Degraded);
			out.push(Action::Notify {
				id: id.to_string(),
				notice: Notice::Degraded,
			});
		}
		out
	}

	/// The service uses more memory than it declares to need. Stopped and
	/// started again within the restart budget; with the user's switch off it
	/// is only reported.
	pub fn overgrown(&mut self, id: &str, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		let (ending, protection) = (self.session_ending, self.protection);
		let stop_timeout = self.policy.stop_timeout_ms;
		let Some(s) = self.services.get_mut(id) else {
			return out;
		};
		if ending || s.phase != Phase::Ready {
			return out;
		}
		s.health = Health::Degraded;
		s.healthy_since = None;
		if protection {
			s.after_stop = AfterStop::Overgrown;
			s.kill_sent = false;
			s.set(Phase::Stopping, now, Some(now + stop_timeout));
			out.push(Action::Terminate { id: id.to_string() });
		} else if s.notified.is_none() {
			s.last_class = Some(FailureClass::Overgrown);
			s.notified = Some(Notice::Overgrown);
			out.push(Action::Notify {
				id: id.to_string(),
				notice: Notice::Overgrown,
			});
		}
		out
	}

	/// The process ended, or could not be spawned.
	pub fn exited(&mut self, id: &str, exit: ExitInfo, now: Millis) -> Vec<Action> {
		let protection = self.protection;
		let mut out = Vec::new();
		let mut missing = self.deps_not_ready(id);
		missing.extend(exit.external_down.iter().cloned());
		let ending = self.session_ending;
		let Some(s) = self.services.get_mut(id) else {
			return out;
		};
		if !matches!(
			s.phase,
			Phase::Spawning | Phase::Started | Phase::Ready | Phase::Stopping
		) {
			return out;
		}
		let uptime_ms = now.saturating_sub(s.started_at.unwrap_or(now));
		let was_stopping = s.phase == Phase::Stopping;
		let after_stop = s.after_stop;
		s.after_stop = AfterStop::Stay;
		s.started_at = None;

		// An exit the supervisor asked for is not a failure, whatever the
		// status. An exit nobody asked for is one, even with status 0.
		if ending
			|| s.desired == Desired::Stopped
			|| (was_stopping && after_stop == AfterStop::Stay)
		{
			s.waiting_on.clear();
			s.set(Phase::Stopped, now, None);
			return out;
		}
		if was_stopping && after_stop == AfterStop::Respawn {
			self.launch(id, now, &mut out);
			return out;
		}
		// A declared "done": the service says a clean exit ends its work.
		if exit.code == Some(0) && !exit.spawn_failed && s.spec.clean_exit_finishes {
			s.waiting_on.clear();
			s.health = Health::Unverified;
			s.set(Phase::Finished, now, None);
			return out;
		}

		// The budget is reset by a long enough healthy run before this exit.
		let reset_after = match s.spec.probe {
			HealthProbe::None => s.ready_at.map(|t| t + self.policy.unverified_reset_ms),
			_ => s.healthy_since.map(|t| t + self.policy.healthy_reset_ms),
		};
		let reset_after = if after_stop == AfterStop::Overgrown {
			Some(now.saturating_sub(uptime_ms) + self.policy.overgrown_reset_ms)
		} else {
			reset_after
		};
		if reset_after.is_some_and(|t| now >= t) {
			s.failures = 0;
			s.quarantine_retries = 0;
		}

		let class = if was_stopping && after_stop == AfterStop::Hang {
			FailureClass::Hang
		} else if was_stopping && after_stop == AfterStop::Overgrown && missing.is_empty() {
			// Without the compositor it is not started again but waits.
			FailureClass::Overgrown
		} else {
			classify(&s.spec, &exit, &missing)
		};
		let counts = class != FailureClass::DependencyUnavailable;
		if counts {
			s.failures += 1;
		}
		s.total_failures += 1;
		s.last_class = Some(class);
		if s.recovery_reported {
			// First failure of this outage: recovery time is measured from here.
			s.failed_at = Some(now);
			s.recovery_reported = false;
			s.prolonged_checked = false;
		}
		out.push(Action::Failure {
			id: id.to_string(),
			failure: Failure {
				class,
				exit,
				attempt: s.failures,
				uptime_ms,
				waiting_on: missing.clone(),
			},
		});

		let was_trial = s.quarantine_retries > 0 || s.notified == Some(Notice::Quarantined);
		if counts && !protection {
			// The user switched automatic recovery off: record, tell, and wait
			// for the user (no deadline, so no retry by itself).
			s.set(Phase::Quarantined, now, None);
			if s.notified != Some(Notice::Unprotected) {
				s.notified = Some(Notice::Unprotected);
				out.push(Action::Notify {
					id: id.to_string(),
					notice: Notice::Unprotected,
				});
			}
		} else if !counts {
			// Resume by itself when the dependency is back.
			s.waiting_on = missing;
			s.set(Phase::WaitingDependency, now, None);
		} else if s.failures > self.policy.restart_budget {
			if was_trial {
				s.quarantine_retries += 1;
			}
			let interval = self.policy.quarantine_interval(s.quarantine_retries);
			s.set(Phase::Quarantined, now, Some(now + interval));
			if s.notified != Some(Notice::Quarantined) {
				s.notified = Some(Notice::Quarantined);
				out.push(Action::Notify {
					id: id.to_string(),
					notice: Notice::Quarantined,
				});
			}
		} else {
			let delay = self.policy.backoff(s.failures);
			s.set(Phase::Backoff, now, Some(now + delay));
		}
		out
	}

	/// Timers.
	pub fn tick(&mut self, now: Millis) -> Vec<Action> {
		let mut out = Vec::new();
		if self.first_start_until.is_some_and(|until| now >= until) {
			self.finish_first_start(now, &mut out);
		}
		let ids: Vec<String> = self.order.clone();
		for id in ids {
			let reset_due = self.reset_due(&self.services[&id]);
			let prolonged_after = self.policy.prolonged_recovery_ms;
			let s = self.services.get_mut(&id).unwrap();

			// Budget reset after a long enough good run.
			if s.phase == Phase::Ready
				&& s.failures > 0
				&& reset_due.is_some_and(|t| now >= t)
				&& (s.health == Health::Healthy || s.spec.probe == HealthProbe::None)
			{
				s.failures = 0;
				s.quarantine_retries = 0;
				if s.notified == Some(Notice::Quarantined) {
					s.notified = None;
					out.push(Action::Notify {
						id: id.clone(),
						notice: Notice::Recovered,
					});
				}
			}

			// Tell the user once when an outage drags on.
			if !s.recovery_reported
				&& !s.prolonged_checked
				&& s.failed_at.is_some_and(|t| now >= t + prolonged_after)
			{
				s.prolonged_checked = true;
				if s.notified.is_none() && s.phase != Phase::Stopped {
					s.notified = Some(Notice::Prolonged);
					out.push(Action::Notify {
						id: id.clone(),
						notice: Notice::Prolonged,
					});
				}
			}

			let Some(deadline) = s.deadline else {
				continue;
			};
			if now < deadline {
				continue;
			}
			match s.phase {
				Phase::Backoff | Phase::Quarantined => self.launch(&id, now, &mut out),
				Phase::Stopping => {
					if s.kill_sent {
						s.deadline = None;
					} else {
						s.kill_sent = true;
						s.deadline = None;
						out.push(Action::Kill { id: id.clone() });
					}
				}
				Phase::Started => {
					// Not ready in time. The process is left alone: a slow
					// start must not be turned into a restart loop.
					s.deadline = None;
					s.health = Health::Degraded;
				}
				_ => s.deadline = None,
			}
		}
		out
	}
}

/// Name the cause only as far as the evidence goes.
pub fn classify(spec: &Spec, exit: &ExitInfo, deps_not_ready: &[String]) -> FailureClass {
	if exit.oom_killed {
		return FailureClass::MemoryPressure;
	}
	if exit.spawn_failed || matches!(exit.code, Some(126 | 127)) {
		return FailureClass::BinaryFailure;
	}
	if !deps_not_ready.is_empty() {
		return FailureClass::DependencyUnavailable;
	}
	if let Some(code) = exit.code {
		if code == 0 {
			return FailureClass::UnexpectedCleanExit;
		}
		if spec.config_exit_codes.contains(&code) {
			return FailureClass::ConfigurationFailure;
		}
		return FailureClass::Unknown;
	}
	match exit.signal {
		Some(SIGSEGV | SIGABRT | SIGBUS | SIGILL | SIGFPE | SIGSYS | SIGTRAP) => {
			FailureClass::Crash
		}
		Some(SIGKILL | SIGTERM | SIGINT | SIGHUP | SIGQUIT) => FailureClass::ExternalTermination,
		_ => FailureClass::Unknown,
	}
}
