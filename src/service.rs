// SPDX-License-Identifier: GPL-3.0-only
use tokio::sync::mpsc;
use zbus::interface;

pub enum SessionRequest {
	Exit,
	Restart,
}

pub struct SessionService {
	pub session_tx: mpsc::Sender<SessionRequest>,
}

#[interface(name = "com.system76.CosmicSession")]
impl SessionService {
	async fn exit(&mut self) {
		warn!("exiting session");
		_ = self.session_tx.send(SessionRequest::Exit).await;
	}

	async fn restart(&self) {
		warn!("restarting session");
		_ = self.session_tx.send(SessionRequest::Restart).await;
	}
}

pub const RECOVERY_NAME: &str = "net.mesmerize.Recovery1";
pub const RECOVERY_PATH: &str = "/net/mesmerize/Recovery1";

/// The recovery ledger and the user's lifecycle requests, for Settings and
/// for tools.
pub struct RecoveryService {
	pub recovery: crate::recovery::runtime::Handle,
}

#[interface(name = "net.mesmerize.Recovery1")]
impl RecoveryService {
	/// The whole ledger as JSON (same content as the ledger file).
	async fn ledger(&self) -> String {
		self.recovery.ledger_json().await
	}

	/// Try a service in backoff or quarantine again now.
	async fn retry(&self, service: &str) -> bool {
		self.recovery.knows(service) && {
			self.recovery.retry(service);
			true
		}
	}

	/// Stop a service until it is started again or the session ends. This is
	/// a user request: it overrides recovery.
	async fn stop(&self, service: &str) -> bool {
		self.recovery.knows(service) && {
			self.recovery.user_stop(service);
			true
		}
	}

	/// The user's switch for automatic recovery. Off: failed services are
	/// recorded and reported but not restarted. Kept across sessions.
	async fn set_protection(&self, on: bool) -> bool {
		self.recovery.set_protection(on);
		true
	}

	/// Start a service that was stopped.
	async fn start(&self, service: &str) -> bool {
		self.recovery.knows(service) && {
			self.recovery.user_start(service);
			true
		}
	}
}
