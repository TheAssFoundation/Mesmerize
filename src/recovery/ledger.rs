// SPDX-License-Identifier: GPL-3.0-only
//! The recovery ledger: one file with the desired and observed state of every
//! managed service and a bounded history of failures. Written atomically; the
//! history survives session restarts and logins.

use super::engine::{Desired, FailureClass, Health, HealthProbe, Phase, Readiness};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const LEDGER_VERSION: u32 = 1;
/// Failure records kept.
pub const HISTORY_MAX: usize = 100;
/// Lines of a service's stderr kept with a failure.
pub const STDERR_LINES: usize = 20;
/// Characters kept of each such line.
pub const STDERR_LINE_CHARS: usize = 240;

fn on() -> bool {
	true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ledger {
	pub version: u32,
	/// The one supervisor of the services listed here.
	pub supervisor: String,
	pub updated_unix: u64,
	pub session_started_unix: u64,
	/// The user's switch for automatic recovery (kept across sessions).
	#[serde(default = "on")]
	pub protection: bool,
	/// Dependencies outside the managed set, by name, and whether they are up.
	pub external: Vec<External>,
	pub services: Vec<ServiceEntry>,
	pub history: VecDeque<FailureRecord>,
	pub next_seq: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct External {
	pub name: String,
	pub available: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServiceEntry {
	pub id: String,
	pub executable: String,
	/// The file that was (or would be) run, with its size and change time:
	/// what identifies the build when no package owns it.
	pub binary: Option<Binary>,
	/// "name version" of the owning package, when the package manager knows.
	pub package: Option<String>,
	pub desired: Desired,
	pub phase: Phase,
	pub health: Health,
	pub readiness: Readiness,
	pub probe: HealthProbe,
	pub requires: Vec<String>,
	pub waiting_on: Vec<String>,
	pub pid: Option<u32>,
	pub started_unix: Option<u64>,
	pub ready_unix: Option<u64>,
	/// Failures in the current episode, against `restart_budget`.
	pub failures: u32,
	pub restart_budget: u32,
	pub failures_this_session: u32,
	/// End of the current backoff or quarantine interval.
	pub next_attempt_unix: Option<u64>,
	pub quarantine_retries: u32,
	pub last_failure_class: Option<FailureClass>,
	pub last_recovery_ms: Option<u64>,
	pub consecutive_probe_failures: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binary {
	pub path: PathBuf,
	pub size: u64,
	pub modified_unix: u64,
}

impl Binary {
	/// Look the executable up the way the spawn will.
	pub fn find(executable: &str) -> Option<Self> {
		let path = if executable.contains('/') {
			PathBuf::from(executable)
		} else {
			std::env::var_os("PATH").and_then(|paths| {
				std::env::split_paths(&paths)
					.map(|dir| dir.join(executable))
					.find(|p| p.is_file())
			})?
		};
		let meta = std::fs::metadata(&path).ok()?;
		let modified_unix = meta
			.modified()
			.ok()?
			.duration_since(std::time::UNIX_EPOCH)
			.ok()?
			.as_secs();
		Some(Self {
			path: std::fs::canonicalize(&path).unwrap_or(path),
			size: meta.len(),
			modified_unix,
		})
	}
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FailureRecord {
	pub seq: u64,
	pub unix_time: u64,
	pub service: String,
	pub class: FailureClass,
	/// What was observed. Nothing here is inferred.
	pub evidence: Vec<String>,
	pub exit_code: Option<i32>,
	pub signal: Option<i32>,
	/// Failures in the episode, this one included.
	pub attempt: u32,
	pub uptime_ms: u64,
	pub pid: Option<u32>,
	pub dependencies_not_ready: Vec<String>,
	pub binary: Option<Binary>,
	pub package: Option<String>,
	/// The executable on disk was not the one that had been running: it was
	/// replaced (a package update, say) while the service ran.
	pub binary_replaced_while_running: bool,
	pub stderr_tail: Vec<String>,
	/// A core dump found for this process, if any.
	pub core_dump: Option<String>,
	pub recovered: Option<Recovered>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recovered {
	pub unix_time: u64,
	/// From the first failure of the outage to ready (or healthy).
	pub duration_ms: u64,
	/// True: the health probe passed. False: ready only, health unverified.
	pub verified: bool,
}

impl Ledger {
	pub fn path() -> PathBuf {
		let state = std::env::var_os("XDG_STATE_HOME")
			.map(PathBuf::from)
			.filter(|p| p.is_absolute())
			.or_else(|| {
				std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("state"))
			})
			.unwrap_or_else(|| PathBuf::from("/tmp"));
		state.join("mesmerize").join("recovery").join("ledger.json")
	}

	/// The saved history, or an empty ledger. A file that cannot be read is
	/// kept aside, never overwritten in place.
	pub fn load(path: &Path) -> Self {
		let fresh = || Self {
			version: LEDGER_VERSION,
			next_seq: 1,
			protection: true,
			..Self::default()
		};
		let Ok(text) = std::fs::read_to_string(path) else {
			return fresh();
		};
		match serde_json::from_str::<Self>(&text) {
			Ok(mut ledger) if ledger.version == LEDGER_VERSION => {
				ledger.services.clear();
				ledger.external.clear();
				ledger
			}
			_ => {
				let aside = path.with_extension("json.unreadable");
				if let Err(err) = std::fs::rename(path, &aside) {
					warn!("could not set the unreadable recovery ledger aside: {err}");
				} else {
					warn!(
						"recovery ledger was unreadable; kept as {}",
						aside.display()
					);
				}
				fresh()
			}
		}
	}

	pub fn push(&mut self, mut record: FailureRecord) -> u64 {
		record.seq = self.next_seq;
		self.next_seq += 1;
		record.stderr_tail = record
			.stderr_tail
			.into_iter()
			.rev()
			.take(STDERR_LINES)
			.rev()
			.map(|line| line.chars().take(STDERR_LINE_CHARS).collect())
			.collect();
		let seq = record.seq;
		self.history.push_back(record);
		while self.history.len() > HISTORY_MAX {
			self.history.pop_front();
		}
		seq
	}

	pub fn record_mut(&mut self, seq: u64) -> Option<&mut FailureRecord> {
		self.history.iter_mut().rev().find(|r| r.seq == seq)
	}

	/// Write to a temporary file in the same folder, sync, then rename over
	/// the old one: a reader never sees half a ledger.
	pub fn save(&self, path: &Path) -> std::io::Result<()> {
		let dir = path.parent().unwrap_or(Path::new("."));
		std::fs::create_dir_all(dir)?;
		let tmp = path.with_extension("json.tmp");
		let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
		{
			let mut file = std::fs::File::create(&tmp)?;
			file.write_all(text.as_bytes())?;
			file.write_all(b"\n")?;
			file.sync_all()?;
		}
		std::fs::rename(&tmp, path)?;
		if let Ok(dir) = std::fs::File::open(dir) {
			_ = dir.sync_all();
		}
		Ok(())
	}
}
