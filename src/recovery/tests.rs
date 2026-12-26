// SPDX-License-Identifier: GPL-3.0-only
//! Deterministic fault injection against the recovery engine. Time is a
//! number the test moves; the "processes" are a set the test kills from.

use super::engine::*;
use std::collections::BTreeSet;

fn spec(id: &str) -> Spec {
	Spec {
		id: id.to_string(),
		readiness: Readiness::DbusName(format!("test.{id}")),
		probe: HealthProbe::DbusPing(format!("test.{id}")),
		requires: Vec::new(),
		starts_first: false,
		restart_on_hang: false,
		memory_limit_mib: None,
		config_exit_codes: vec![78],
		autostart: true,
		clean_exit_finishes: false,
	}
}

fn unprobed(id: &str) -> Spec {
	Spec {
		readiness: Readiness::AliveFor(100),
		probe: HealthProbe::None,
		..spec(id)
	}
}

/// Fixed numbers for the tests, whatever the shipped defaults become.
fn test_policy() -> Policy {
	Policy {
		backoff_base_ms: 250,
		stop_timeout_ms: 5_000,
		..Policy::default()
	}
}

fn code(code: i32) -> ExitInfo {
	ExitInfo {
		code: Some(code),
		..ExitInfo::default()
	}
}

fn signal(signal: i32) -> ExitInfo {
	ExitInfo {
		signal: Some(signal),
		..ExitInfo::default()
	}
}

/// The engine plus a pretend runtime that does what the actions say.
struct Sim {
	engine: Engine,
	now: Millis,
	alive: BTreeSet<String>,
	spawns: Vec<(Millis, String)>,
	terminated: Vec<String>,
	killed: Vec<String>,
	notices: Vec<(String, Notice)>,
	failures: Vec<(String, Failure)>,
	recoveries: Vec<(String, Millis, bool)>,
	/// Services that come up ready and healthy by themselves when spawned.
	auto_healthy: bool,
	/// Executables that cannot be spawned.
	unspawnable: BTreeSet<String>,
}

impl Sim {
	fn new(specs: Vec<Spec>) -> Self {
		Self {
			engine: Engine::new(test_policy(), specs),
			now: 0,
			alive: BTreeSet::new(),
			spawns: Vec::new(),
			terminated: Vec::new(),
			killed: Vec::new(),
			notices: Vec::new(),
			failures: Vec::new(),
			recoveries: Vec::new(),
			auto_healthy: true,
			unspawnable: BTreeSet::new(),
		}
	}

	fn apply(&mut self, actions: Vec<Action>) {
		let mut queue: std::collections::VecDeque<Action> = actions.into();
		while let Some(action) = queue.pop_front() {
			match action {
				Action::Spawn { id } => {
					self.spawns.push((self.now, id.clone()));
					if self.unspawnable.contains(&id) {
						let exit = ExitInfo {
							spawn_failed: true,
							..ExitInfo::default()
						};
						queue.extend(self.engine.exited(&id, exit, self.now));
						continue;
					}
					assert!(self.alive.insert(id.clone()), "{id} spawned twice");
					queue.extend(self.engine.spawned(&id, self.now));
				}
				Action::Watch { id } => {
					if self.auto_healthy {
						queue.extend(self.engine.ready(&id, self.now));
						if self.engine.service(&id).unwrap().spec.probe != HealthProbe::None {
							queue.extend(self.engine.probe(&id, true, self.now));
						}
					}
				}
				Action::Terminate { id } => self.terminated.push(id),
				Action::Kill { id } => self.killed.push(id),
				Action::Notify { id, notice } => self.notices.push((id, notice)),
				Action::Failure { id, failure } => self.failures.push((id, failure)),
				Action::RecoveredIn {
					id,
					duration_ms,
					verified,
				} => self.recoveries.push((id, duration_ms, verified)),
			}
		}
	}

	fn start(&mut self) {
		let actions = self.engine.start_session(self.now);
		self.apply(actions);
	}

	/// The process of `id` ends this way, now.
	fn die(&mut self, id: &str, exit: ExitInfo) {
		assert!(self.alive.remove(id), "{id} is not running");
		let actions = self.engine.exited(id, exit, self.now);
		self.apply(actions);
	}

	/// Move time forward, firing every timer on the way.
	fn advance(&mut self, ms: Millis) {
		let end = self.now + ms;
		while let Some(deadline) = self.engine.next_deadline().filter(|d| *d <= end) {
			self.now = self.now.max(deadline);
			let actions = self.engine.tick(self.now);
			self.apply(actions);
		}
		self.now = end;
		let actions = self.engine.tick(self.now);
		self.apply(actions);
	}

	fn phase(&self, id: &str) -> Phase {
		self.engine.service(id).unwrap().phase.clone()
	}

	fn spawn_count(&self, id: &str) -> usize {
		self.spawns.iter().filter(|(_, s)| s == id).count()
	}

	fn last_class(&self) -> FailureClass {
		self.failures.last().unwrap().1.class
	}

	/// Crash `id` every time it comes up until it is quarantined.
	fn crash_until_quarantined(&mut self, id: &str) {
		for _ in 0..50 {
			if self.phase(id) == Phase::Quarantined {
				return;
			}
			if self.alive.contains(id) {
				self.die(id, signal(11));
			} else {
				let wait = self.engine.next_deadline().unwrap() - self.now;
				self.advance(wait);
			}
		}
		panic!("{id} was never quarantined");
	}
}

#[test]
fn single_crash_is_recovered_and_stays_local() {
	let mut sim = Sim::new(vec![spec("a"), spec("b"), spec("c")]);
	sim.start();
	assert_eq!(sim.spawns.len(), 3);
	sim.advance(5_000);
	sim.die("b", signal(11));
	assert_eq!(sim.last_class(), FailureClass::Crash);
	assert_eq!(sim.phase("b"), Phase::Backoff);
	sim.advance(249);
	assert_eq!(
		sim.spawn_count("b"),
		1,
		"restarted before the backoff ended"
	);
	sim.advance(1);
	assert_eq!(sim.spawn_count("b"), 2);
	assert_eq!(sim.phase("b"), Phase::Ready);
	assert_eq!(sim.recoveries, vec![("b".to_string(), 250, true)]);
	// The others never noticed.
	assert_eq!(sim.spawn_count("a"), 1);
	assert_eq!(sim.spawn_count("c"), 1);
	assert!(sim.terminated.is_empty() && sim.killed.is_empty());
	// One quick, recovered crash is not worth a notification.
	assert!(sim.notices.is_empty());
}

#[test]
fn clean_exit_nobody_asked_for_is_a_failure() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.advance(1_000);
	sim.die("a", code(0));
	assert_eq!(sim.last_class(), FailureClass::UnexpectedCleanExit);
	assert_eq!(sim.engine.service("a").unwrap().desired, Desired::Running);
	sim.advance(250);
	assert_eq!(sim.phase("a"), Phase::Ready);
}

#[test]
fn sigterm_from_outside_is_not_taken_for_intent() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.advance(1_000);
	sim.die("a", signal(SIGTERM));
	assert_eq!(sim.last_class(), FailureClass::ExternalTermination);
	sim.advance(250);
	assert_eq!(sim.phase("a"), Phase::Ready);
	sim.die("a", signal(SIGKILL));
	assert_eq!(sim.last_class(), FailureClass::ExternalTermination);
	assert_eq!(sim.phase("a"), Phase::Backoff);
}

#[test]
fn causes_are_named_only_from_evidence() {
	let s = spec("a");
	let none: &[String] = &[];
	assert_eq!(classify(&s, &code(1), none), FailureClass::Unknown);
	assert_eq!(
		classify(&s, &code(78), none),
		FailureClass::ConfigurationFailure
	);
	assert_eq!(classify(&s, &code(127), none), FailureClass::BinaryFailure);
	assert_eq!(classify(&s, &signal(6), none), FailureClass::Crash);
	assert_eq!(classify(&s, &signal(64), none), FailureClass::Unknown);
	// SIGKILL alone is not memory pressure: that needs the OOM record.
	assert_eq!(
		classify(&s, &signal(SIGKILL), none),
		FailureClass::ExternalTermination
	);
	let oom = ExitInfo {
		oom_killed: true,
		..signal(SIGKILL)
	};
	assert_eq!(classify(&s, &oom, none), FailureClass::MemoryPressure);
	let spawn = ExitInfo {
		spawn_failed: true,
		..ExitInfo::default()
	};
	assert_eq!(classify(&s, &spawn, none), FailureClass::BinaryFailure);
	assert_eq!(
		classify(&s, &code(1), &["dep".to_string()]),
		FailureClass::DependencyUnavailable
	);
}

#[test]
fn memory_pressure_is_recovered_like_any_failure() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.advance(1_000);
	sim.die(
		"a",
		ExitInfo {
			oom_killed: true,
			..signal(SIGKILL)
		},
	);
	assert_eq!(sim.last_class(), FailureClass::MemoryPressure);
	sim.advance(250);
	assert_eq!(sim.phase("a"), Phase::Ready);
}

#[test]
fn backoff_doubles_and_is_capped() {
	let policy = test_policy();
	let delays: Vec<Millis> = (1..=10).map(|n| policy.backoff(n)).collect();
	assert_eq!(
		delays,
		vec![
			250, 500, 1_000, 2_000, 4_000, 8_000, 16_000, 30_000, 30_000, 30_000
		]
	);
	assert!((0..200).all(|n| policy.backoff(n) <= policy.backoff_cap_ms));
	assert!((0..200).all(|n| policy.quarantine_interval(n) <= policy.quarantine_retry_cap_ms));
}

#[test]
fn protection_off_records_and_reports_but_does_not_restart_until_switched_on() {
	let mut sim = Sim::new(vec![spec("a"), spec("b")]);
	sim.start();
	let acts = sim.engine.set_protection(false, sim.now);
	sim.apply(acts);
	sim.die("a", signal(11));
	sim.advance(10 * 60_000);
	assert_eq!(
		sim.spawn_count("a"),
		1,
		"not restarted while the switch is off"
	);
	assert_eq!(sim.phase("a"), Phase::Quarantined);
	assert_eq!(sim.failures.len(), 1, "the failure is still recorded");
	assert_eq!(sim.notices, vec![("a".to_string(), Notice::Unprotected)]);
	assert_eq!(sim.engine.service("a").unwrap().desired, Desired::Running);
	assert_eq!(
		sim.phase("b"),
		Phase::Ready,
		"the other service is untouched"
	);
	// Switching it on brings the service back, and tells the user once.
	let acts = sim.engine.set_protection(true, sim.now);
	sim.apply(acts);
	sim.advance(1_000);
	assert_eq!(sim.spawn_count("a"), 2);
	assert_eq!(sim.phase("a"), Phase::Ready);
	assert_eq!(sim.notices.last().unwrap().1, Notice::Recovered);
	// And from here on failures are recovered again.
	sim.die("a", signal(11));
	sim.advance(5_000);
	assert_eq!(sim.spawn_count("a"), 3);
}

#[test]
fn crash_loop_ends_in_quarantine_not_in_a_storm() {
	let mut sim = Sim::new(vec![spec("a"), spec("b")]);
	sim.start();
	sim.crash_until_quarantined("a");
	let budget = sim.engine.policy.restart_budget as usize;
	// budget restarts after the first start, then no more.
	assert_eq!(sim.spawn_count("a"), 1 + budget);
	assert_eq!(sim.failures.len(), budget + 1);
	assert_eq!(
		sim.notices,
		vec![("a".to_string(), Notice::Quarantined)],
		"exactly one notification"
	);
	// Quarantine is not "disabled".
	assert_eq!(sim.engine.service("a").unwrap().desired, Desired::Running);
	// Nothing happens for the whole retry interval, and "b" is untouched.
	let spawns = sim.spawns.len();
	sim.advance(sim.engine.policy.quarantine_retry_ms - 1);
	assert_eq!(sim.spawns.len(), spawns);
	assert_eq!(sim.phase("b"), Phase::Ready);
	assert_eq!(sim.spawn_count("b"), 1);
}

#[test]
fn quarantine_retries_are_bounded_and_quiet() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.crash_until_quarantined("a");
	let first = sim.engine.policy.quarantine_retry_ms;
	let mut expected_gap = first;
	for round in 0..6 {
		let before = sim.spawn_count("a");
		sim.advance(expected_gap - 1);
		assert_eq!(sim.spawn_count("a"), before, "round {round}: retried early");
		sim.advance(1);
		assert_eq!(sim.spawn_count("a"), before + 1, "round {round}: one trial");
		sim.die("a", signal(11));
		// A failed trial goes straight back, with a longer interval.
		assert_eq!(sim.phase("a"), Phase::Quarantined);
		expected_gap = (expected_gap * 2).min(sim.engine.policy.quarantine_retry_cap_ms);
	}
	assert_eq!(expected_gap, sim.engine.policy.quarantine_retry_cap_ms);
	assert_eq!(sim.notices.len(), 1, "retries must not notify again");
}

#[test]
fn explicit_retry_leaves_quarantine_and_recovery_is_reported_after_proof() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.crash_until_quarantined("a");
	sim.advance(10_000);
	let actions = sim.engine.retry("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.phase("a"), Phase::Ready);
	// Running again, but "working again" is only said after the healthy period.
	assert_eq!(sim.notices.len(), 1);
	sim.advance(sim.engine.policy.healthy_reset_ms - 1);
	assert_eq!(sim.notices.len(), 1);
	sim.advance(1);
	assert_eq!(sim.notices.last().unwrap().1, Notice::Recovered);
	assert_eq!(sim.engine.service("a").unwrap().failures, 0);
}

#[test]
fn package_change_leaves_quarantine() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.crash_until_quarantined("a");
	let before = sim.spawn_count("a");
	let actions = sim.engine.binary_changed("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("a"), before + 1);
	// Outside quarantine a changed executable restarts nothing.
	let actions = sim.engine.binary_changed("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("a"), before + 1);
}

#[test]
fn budget_resets_only_after_verified_healthy_time() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	for _ in 0..3 {
		sim.die("a", signal(11));
		sim.advance(30_000);
	}
	assert_eq!(sim.engine.service("a").unwrap().failures, 3);
	sim.advance(sim.engine.policy.healthy_reset_ms);
	assert_eq!(sim.engine.service("a").unwrap().failures, 0);

	// Ready but never healthy: no reset, however long it runs.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.auto_healthy = false;
	sim.start();
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	sim.die("a", signal(11));
	sim.advance(250);
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	sim.advance(10 * sim.engine.policy.healthy_reset_ms);
	assert_eq!(sim.engine.service("a").unwrap().failures, 1);
	assert!(
		sim.recoveries.is_empty(),
		"recovery claimed without a passing probe"
	);
}

#[test]
fn unprobed_service_recovers_as_unverified() {
	let mut sim = Sim::new(vec![unprobed("a")]);
	sim.start();
	sim.die("a", code(1));
	sim.advance(250);
	assert_eq!(sim.recoveries, vec![("a".to_string(), 250, false)]);
	assert_eq!(sim.engine.service("a").unwrap().health, Health::Unverified);
	// It needs the longer period before its budget is reset.
	sim.advance(sim.engine.policy.healthy_reset_ms);
	assert_eq!(sim.engine.service("a").unwrap().failures, 1);
	sim.advance(sim.engine.policy.unverified_reset_ms);
	assert_eq!(sim.engine.service("a").unwrap().failures, 0);
}

#[test]
fn hang_is_reported_and_only_restarted_where_declared() {
	// Declared "report only": degraded, one notification, no kill.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	for _ in 0..2 {
		let actions = sim.engine.probe("a", false, sim.now);
		sim.apply(actions);
	}
	assert_eq!(sim.engine.service("a").unwrap().health, Health::Healthy);
	for _ in 0..4 {
		let actions = sim.engine.probe("a", false, sim.now);
		sim.apply(actions);
	}
	assert_eq!(sim.engine.service("a").unwrap().health, Health::Degraded);
	assert_eq!(sim.notices, vec![("a".to_string(), Notice::Degraded)]);
	assert!(sim.terminated.is_empty());
	// It answers again: healthy, and the user is told.
	let actions = sim.engine.probe("a", true, sim.now);
	sim.apply(actions);
	assert_eq!(sim.engine.service("a").unwrap().health, Health::Healthy);
	assert_eq!(sim.notices.last().unwrap().1, Notice::Recovered);
	assert_eq!(sim.notices.len(), 2);

	// Declared "restart on hang": SIGTERM, then SIGKILL, then a counted restart.
	let mut hang = spec("a");
	hang.restart_on_hang = true;
	let mut sim = Sim::new(vec![hang]);
	sim.start();
	for _ in 0..3 {
		let actions = sim.engine.probe("a", false, sim.now);
		sim.apply(actions);
	}
	assert_eq!(sim.terminated, vec!["a".to_string()]);
	assert_eq!(sim.phase("a"), Phase::Stopping);
	sim.advance(sim.engine.policy.stop_timeout_ms);
	assert_eq!(sim.killed, vec!["a".to_string()]);
	sim.die("a", signal(SIGKILL));
	assert_eq!(sim.last_class(), FailureClass::Hang);
	sim.advance(250);
	assert_eq!(sim.phase("a"), Phase::Ready);
}

#[test]
fn overgrown_service_is_restarted_within_its_budget() {
	let mut sim = Sim::new(vec![spec("a"), spec("b")]);
	sim.start();
	// It grows for ten minutes, looking healthy, each time it is started.
	for attempt in 1..=6 {
		let actions = sim.engine.probe("a", true, sim.now);
		sim.apply(actions);
		sim.advance(600_000);
		let actions = sim.engine.overgrown("a", sim.now);
		sim.apply(actions);
		assert_eq!(sim.phase("a"), Phase::Stopping, "attempt {attempt}");
		// A second report about the same process changes nothing.
		assert!(sim.engine.overgrown("a", sim.now).is_empty());
		sim.die("a", signal(SIGTERM));
		assert_eq!(sim.last_class(), FailureClass::Overgrown);
		if attempt < 6 {
			sim.advance(30_000);
			assert_eq!(sim.phase("a"), Phase::Ready, "attempt {attempt}");
		}
	}
	assert_eq!(sim.phase("a"), Phase::Quarantined);
	assert_eq!(sim.spawn_count("b"), 1);

	// Once in several hours is an accident, not a loop.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	for _ in 0..12 {
		sim.advance(4_000_000);
		let actions = sim.engine.overgrown("a", sim.now);
		sim.apply(actions);
		sim.die("a", signal(SIGTERM));
		sim.advance(1_000);
		assert_eq!(sim.phase("a"), Phase::Ready);
	}
}

#[test]
fn overgrown_service_is_not_restarted_without_reason() {
	// The compositor is gone: stopped, and it waits for it.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	let actions = sim.engine.overgrown("a", sim.now);
	sim.apply(actions);
	let mut exit = signal(SIGTERM);
	exit.external_down.push("compositor".to_string());
	sim.die("a", exit);
	sim.advance(100_000);
	assert_eq!(sim.phase("a"), Phase::WaitingDependency);
	assert_eq!(sim.spawn_count("a"), 1);

	// The user's switch is off: told once, left alone.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	let actions = sim.engine.set_protection(false, sim.now);
	sim.apply(actions);
	for _ in 0..3 {
		let actions = sim.engine.overgrown("a", sim.now);
		sim.apply(actions);
	}
	assert!(sim.terminated.is_empty());
	assert_eq!(sim.notices, vec![("a".to_string(), Notice::Overgrown)]);

	// The session ends: nothing is started again.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	let actions = sim.engine.overgrown("a", sim.now);
	sim.apply(actions);
	let actions = sim.engine.end_session(sim.now);
	sim.apply(actions);
	sim.die("a", signal(SIGTERM));
	sim.advance(100_000);
	assert_eq!(sim.spawn_count("a"), 1);
}

#[test]
fn transient_probe_failures_do_not_degrade() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	for _ in 0..20 {
		for ok in [false, false, true] {
			let actions = sim.engine.probe("a", ok, sim.now);
			sim.apply(actions);
			sim.advance(15_000);
		}
	}
	assert_eq!(sim.engine.service("a").unwrap().health, Health::Healthy);
	assert!(sim.notices.is_empty());
}

#[test]
fn slow_start_is_degraded_not_killed() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.auto_healthy = false;
	sim.start();
	sim.advance(sim.engine.policy.ready_timeout_ms);
	assert_eq!(sim.phase("a"), Phase::Started);
	assert_eq!(sim.engine.service("a").unwrap().health, Health::Degraded);
	assert!(sim.terminated.is_empty() && sim.killed.is_empty());
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.phase("a"), Phase::Ready);
}

fn first(id: &str) -> Spec {
	Spec {
		starts_first: true,
		..spec(id)
	}
}

#[test]
fn the_rest_of_the_session_starts_when_the_first_service_is_ready() {
	let mut sim = Sim::new(vec![spec("b"), first("a"), spec("c")]);
	sim.auto_healthy = false;
	sim.start();
	assert_eq!(sim.spawn_count("a"), 1);
	assert_eq!(sim.spawn_count("b") + sim.spawn_count("c"), 0);
	sim.advance(70);
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	assert_eq!(
		sim.spawns,
		[(0, "a".into()), (70, "b".into()), (70, "c".into())]
	);
	// A later restart of "a" is its own business.
	sim.die("a", signal(11));
	sim.advance(60_000);
	assert_eq!(sim.spawn_count("b"), 1);
}

#[test]
fn a_first_service_that_never_gets_ready_does_not_hold_up_the_session() {
	// It hangs before it is ready ...
	let mut sim = Sim::new(vec![first("a"), spec("b")]);
	sim.auto_healthy = false;
	sim.start();
	sim.advance(sim.engine.policy.first_start_ms - 1);
	assert_eq!(sim.spawn_count("b"), 0);
	sim.advance(1);
	assert_eq!(sim.spawn_count("b"), 1);

	// ... or is not installed.
	let mut sim = Sim::new(vec![first("a"), spec("b")]);
	sim.unspawnable.insert("a".to_string());
	sim.start();
	sim.advance(sim.engine.policy.first_start_ms);
	assert_eq!(sim.spawn_count("b"), 1);
}

#[test]
fn a_logout_while_the_first_service_comes_up_starts_nothing_more() {
	let mut sim = Sim::new(vec![first("a"), spec("b")]);
	sim.auto_healthy = false;
	sim.start();
	let actions = sim.engine.end_session(sim.now);
	sim.apply(actions);
	sim.advance(60_000);
	assert_eq!(sim.spawn_count("b"), 0);
	assert_eq!(sim.phase("b"), Phase::Stopped);
	sim.die("a", signal(15));
	// The next session starts in the same order.
	sim.start();
	assert_eq!((sim.spawn_count("a"), sim.spawn_count("b")), (2, 0));
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("b"), 1);
}

#[test]
fn dependency_loss_waits_and_resumes_without_spending_budget() {
	let mut dependant = spec("b");
	dependant.requires = vec!["a".to_string()];
	let mut sim = Sim::new(vec![spec("a"), dependant, spec("c")]);
	sim.auto_healthy = false;
	sim.start();
	// "b" is not started before "a" is ready.
	assert_eq!(sim.phase("b"), Phase::WaitingDependency);
	assert_eq!(sim.spawn_count("b"), 0);
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("b"), 1);
	let actions = sim.engine.ready("b", sim.now);
	sim.apply(actions);

	// "a" goes down; "b" keeps running (failures stay local) ...
	sim.die("a", signal(11));
	assert_eq!(sim.phase("b"), Phase::Ready);
	// ... and when "b" then fails, that is put down to the dependency.
	sim.die("b", code(1));
	assert_eq!(sim.last_class(), FailureClass::DependencyUnavailable);
	assert_eq!(sim.engine.service("b").unwrap().failures, 0);
	assert_eq!(sim.phase("b"), Phase::WaitingDependency);
	sim.advance(60_000);
	assert_eq!(sim.spawn_count("b"), 1, "started without its dependency");
	// "a" is back (it was respawned by its backoff): "b" resumes by itself.
	assert_eq!(sim.spawn_count("a"), 2);
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("b"), 2);
	assert_eq!(sim.spawn_count("c"), 1);
}

#[test]
fn compositor_loss_parks_services_until_it_is_back() {
	let mut sim = Sim::new(vec![spec("a"), spec("b")]);
	sim.start();
	let lost = |exit: ExitInfo| ExitInfo {
		external_down: vec!["compositor".to_string()],
		..exit
	};
	sim.die("a", lost(code(1)));
	sim.die("b", lost(signal(SIGTERM)));
	assert!(
		sim.failures
			.iter()
			.all(|(_, f)| f.class == FailureClass::DependencyUnavailable)
	);
	sim.advance(600_000);
	assert_eq!(sim.spawns.len(), 2, "restarted into a dead compositor");
	assert!(sim.notices.iter().all(|(_, n)| *n == Notice::Prolonged));
	let actions = sim.engine.external_ready("compositor", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawns.len(), 4);
	assert_eq!(sim.engine.service("a").unwrap().failures, 0);
}

#[test]
fn concurrent_failures_recover_independently() {
	let mut sim = Sim::new(vec![spec("a"), spec("b"), spec("c"), spec("d")]);
	sim.start();
	sim.advance(1_000);
	sim.die("a", signal(11));
	sim.die("b", code(1));
	sim.die("c", code(0));
	sim.advance(250);
	for id in ["a", "b", "c", "d"] {
		assert_eq!(sim.phase(id), Phase::Ready, "{id}");
	}
	assert_eq!(sim.spawn_count("d"), 1);
	assert_eq!(sim.recoveries.len(), 3);
	// One of them looping does not hold the others back.
	sim.crash_until_quarantined("a");
	sim.die("b", code(1));
	sim.advance(500);
	assert_eq!(sim.phase("b"), Phase::Ready);
	assert_eq!(sim.phase("a"), Phase::Quarantined);
}

#[test]
fn unspawnable_binary_is_a_binary_failure_and_gets_quarantined() {
	let mut sim = Sim::new(vec![spec("a"), spec("b")]);
	sim.unspawnable.insert("a".to_string());
	sim.start();
	assert_eq!(sim.last_class(), FailureClass::BinaryFailure);
	sim.advance(120_000);
	assert_eq!(sim.phase("a"), Phase::Quarantined);
	assert_eq!(sim.phase("b"), Phase::Ready);
	// The package is fixed: the next trial works.
	sim.unspawnable.clear();
	let actions = sim.engine.binary_changed("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.phase("a"), Phase::Ready);
}

#[test]
fn session_end_overrides_every_pending_recovery() {
	let mut sim = Sim::new(vec![spec("a"), spec("b"), spec("c")]);
	sim.start();
	sim.crash_until_quarantined("b"); // in quarantine
	sim.die("a", signal(11)); // in backoff
	let spawns = sim.spawns.len();
	let failures = sim.failures.len();
	let actions = sim.engine.end_session(sim.now);
	sim.apply(actions);
	assert_eq!(sim.terminated, vec!["c".to_string()]);
	// Whatever status the stopped process reports, it is not a failure.
	sim.die("c", signal(SIGTERM));
	sim.advance(7_200_000);
	assert_eq!(
		sim.spawns.len(),
		spawns,
		"restarted after the session ended"
	);
	assert_eq!(sim.failures.len(), failures);
	for id in ["a", "b", "c"] {
		assert_eq!(sim.phase(id), Phase::Stopped, "{id}");
		assert_eq!(sim.engine.service(id).unwrap().desired, Desired::Running);
	}
	// The next session starts them all again.
	sim.start();
	assert_eq!(sim.spawns.len(), spawns + 3);
}

#[test]
fn process_that_ignores_sigterm_is_killed_at_session_end() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	let actions = sim.engine.end_session(sim.now);
	sim.apply(actions);
	sim.advance(sim.engine.policy.stop_timeout_ms - 1);
	assert!(sim.killed.is_empty());
	sim.advance(1);
	assert_eq!(sim.killed, vec!["a".to_string()]);
	sim.die("a", signal(SIGKILL));
	assert!(sim.failures.is_empty());
}

#[test]
fn user_stop_wins_every_race_with_recovery() {
	// Stop during backoff: the pending restart is dropped.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.die("a", signal(11));
	let actions = sim.engine.user_stop("a", sim.now);
	sim.apply(actions);
	sim.advance(3_600_000);
	assert_eq!(sim.spawn_count("a"), 1);
	assert_eq!(sim.phase("a"), Phase::Stopped);

	// Stop during quarantine: no automatic retry later.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.crash_until_quarantined("a");
	let spawns = sim.spawn_count("a");
	let actions = sim.engine.user_stop("a", sim.now);
	sim.apply(actions);
	sim.advance(7_200_000);
	assert_eq!(sim.spawn_count("a"), spawns);
	let actions = sim.engine.retry("a", sim.now);
	sim.apply(actions);
	let actions = sim.engine.binary_changed("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("a"), spawns, "Retry must not undo a stop");

	// Stop while the spawn is in flight: the new process is stopped at once.
	let mut sim = Sim::new(vec![spec("a")]);
	let mut actions = sim.engine.start_session(0);
	assert_eq!(actions.len(), 1);
	assert!(sim.engine.user_stop("a", 0).is_empty());
	assert!(matches!(actions.pop(), Some(Action::Spawn { .. })));
	let actions = sim.engine.spawned("a", 0);
	assert_eq!(
		actions,
		vec![Action::Terminate {
			id: "a".to_string()
		}]
	);
	assert!(sim.engine.exited("a", signal(SIGTERM), 5).is_empty());
	assert_eq!(sim.phase("a"), Phase::Stopped);

	// Stop a running service that then dies badly on the way down.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	let actions = sim.engine.user_stop("a", sim.now);
	sim.apply(actions);
	sim.die("a", signal(11));
	assert!(sim.failures.is_empty());
	sim.advance(3_600_000);
	assert_eq!(sim.spawn_count("a"), 1);

	// The crash and the stop arrive "at the same time", crash first.
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.die("a", signal(11));
	let actions = sim.engine.user_stop("a", sim.now);
	sim.apply(actions);
	let actions = sim.engine.tick(sim.now + 250);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("a"), 1);

	// Started again by the user: runs, with a clean budget.
	let actions = sim.engine.user_start("a", sim.now);
	sim.apply(actions);
	assert_eq!(sim.phase("a"), Phase::Ready);
	assert_eq!(sim.engine.service("a").unwrap().failures, 0);
}

#[test]
fn start_during_stop_comes_back_up() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	let actions = sim.engine.user_stop("a", sim.now);
	sim.apply(actions);
	let actions = sim.engine.user_start("a", sim.now);
	sim.apply(actions);
	sim.die("a", signal(SIGTERM));
	assert_eq!(sim.phase("a"), Phase::Ready);
	assert!(sim.failures.is_empty());
}

#[test]
fn peer_restart_is_not_a_failure() {
	let mut sim = Sim::new(vec![spec("a"), spec("b")]);
	sim.start();
	let actions = sim.engine.peer_restart("b", sim.now);
	sim.apply(actions);
	assert_eq!(sim.terminated, vec!["b".to_string()]);
	sim.die("b", signal(SIGTERM));
	assert_eq!(sim.phase("b"), Phase::Ready);
	assert!(sim.failures.is_empty());
	assert_eq!(sim.engine.service("b").unwrap().failures, 0);
}

#[test]
fn on_request_service_follows_its_setting() {
	let mut reader = unprobed("reader");
	reader.autostart = false;
	let mut sim = Sim::new(vec![reader]);
	sim.start();
	assert!(sim.spawns.is_empty());
	let actions = sim.engine.user_start("reader", sim.now);
	sim.apply(actions);
	assert_eq!(sim.spawn_count("reader"), 1);
	// While wanted it is recovered like the rest.
	sim.die("reader", code(1));
	sim.advance(250);
	assert_eq!(sim.spawn_count("reader"), 2);
	let actions = sim.engine.user_stop("reader", sim.now);
	sim.apply(actions);
	sim.die("reader", signal(SIGTERM));
	sim.advance(3_600_000);
	assert_eq!(sim.spawn_count("reader"), 2);
}

#[test]
fn prolonged_outage_is_reported_once() {
	let mut sim = Sim::new(vec![spec("a")]);
	sim.start();
	sim.auto_healthy = false;
	sim.die("a", signal(11));
	sim.advance(sim.engine.policy.prolonged_recovery_ms + 250);
	assert_eq!(sim.notices, vec![("a".to_string(), Notice::Prolonged)]);
	sim.advance(600_000);
	assert_eq!(sim.notices.len(), 1);
	// It finally answers: recovery is reported with its real duration.
	let actions = sim.engine.ready("a", sim.now);
	sim.apply(actions);
	let actions = sim.engine.probe("a", true, sim.now);
	sim.apply(actions);
	assert_eq!(sim.notices.last().unwrap().1, Notice::Recovered);
	assert_eq!(sim.recoveries.len(), 1);
	assert!(sim.recoveries[0].1 >= 600_000);
}

#[test]
fn declared_clean_exit_is_done_not_failed() {
	let mut locker = unprobed("locker");
	locker.clean_exit_finishes = true;
	let mut sim = Sim::new(vec![locker, spec("a")]);
	sim.start();
	sim.advance(5_000);
	sim.die("locker", code(0));
	assert_eq!(sim.phase("locker"), Phase::Finished);
	assert!(sim.failures.is_empty());
	sim.advance(86_400_000);
	assert_eq!(
		sim.spawn_count("locker"),
		1,
		"started again after it finished"
	);
	assert_eq!(
		sim.engine.service("locker").unwrap().desired,
		Desired::Running
	);
	// The next session starts it again.
	let actions = sim.engine.end_session(sim.now);
	sim.apply(actions);
	sim.die("a", signal(SIGTERM));
	sim.start();
	assert_eq!(sim.spawn_count("locker"), 2);
	// Anything but status 0 is still a failure, also for this service.
	sim.die("locker", code(1));
	assert_eq!(sim.last_class(), FailureClass::Unknown);
	sim.advance(250);
	assert_eq!(sim.spawn_count("locker"), 3);
	sim.die("locker", signal(11));
	assert_eq!(sim.last_class(), FailureClass::Crash);
}

/// Random fault storms: whatever happens, the invariants hold.
#[test]
fn invariants_hold_under_random_faults() {
	let mut seed: u64 = 0x5EED_1234_ABCD_0001;
	let mut next = move |n: u64| {
		seed ^= seed << 13;
		seed ^= seed >> 7;
		seed ^= seed << 17;
		seed % n
	};
	for _round in 0..200 {
		let mut dependant = spec("d");
		dependant.requires = vec!["a".to_string()];
		let mut hang = spec("h");
		hang.restart_on_hang = true;
		let ids = ["a", "b", "u", "d", "h"];
		let mut sim = Sim::new(vec![spec("a"), spec("b"), unprobed("u"), dependant, hang]);
		sim.start();
		let mut ended = false;
		for _step in 0..300 {
			let id = ids[next(ids.len() as u64) as usize];
			let window_start = sim.now;
			let spawns_before = sim.spawns.len();
			match next(12) {
				0..=3 => {
					if sim.alive.contains(id) {
						let exit = match next(5) {
							0 => code(0),
							1 => code(1),
							2 => signal(11),
							3 => signal(SIGKILL),
							_ => signal(SIGTERM),
						};
						sim.die(id, exit);
					}
				}
				4..=6 => sim.advance(next(40_000)),
				7 => {
					let actions = sim.engine.probe(id, next(2) == 0, sim.now);
					sim.apply(actions);
				}
				8 => {
					let actions = sim.engine.user_stop(id, sim.now);
					sim.apply(actions);
				}
				9 => {
					let actions = sim.engine.user_start(id, sim.now);
					sim.apply(actions);
				}
				10 => {
					let actions = sim.engine.retry(id, sim.now);
					sim.apply(actions);
				}
				_ => {
					if next(20) == 0 {
						let actions = sim.engine.end_session(sim.now);
						sim.apply(actions);
						ended = true;
					}
				}
			}
			// No restart storm: bounded spawns per service in any step.
			let new_spawns = sim.spawns.len() - spawns_before;
			let elapsed = sim.now - window_start;
			assert!(
				new_spawns as u64 <= ids.len() as u64 * (2 + elapsed / 250),
				"{new_spawns} spawns in {elapsed} ms"
			);
			for id in ids {
				let s = sim.engine.service(id).unwrap();
				// A stopped service never has a restart pending.
				if s.desired == Desired::Stopped {
					assert!(
						!matches!(
							s.phase,
							Phase::Backoff | Phase::Quarantined | Phase::WaitingDependency
						),
						"{id}: recovery pending against the user's stop"
					);
				}
				// After the session ended nothing is started.
				if ended {
					assert!(!matches!(s.phase, Phase::Spawning | Phase::Backoff));
				}
				// The engine's idea of "has a process" matches reality.
				assert_eq!(
					s.has_process(),
					sim.alive.contains(id),
					"{id}: {:?}",
					s.phase
				);
				// Only declared failures spend budget, and it is bounded.
				assert!(s.failures <= sim.engine.policy.restart_budget + 64);
			}
			if ended {
				let spawned = sim.spawns.len();
				sim.advance(100_000);
				assert_eq!(sim.spawns.len(), spawned, "spawn after session end");
			}
		}
	}
}
