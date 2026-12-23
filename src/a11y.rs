use crate::recovery::runtime::Handle;
use crate::recovery::services::SCREEN_READER;
use futures_util::StreamExt;

/// Follow the accessibility setting: the screen reader's desired state is
/// "running" exactly while the setting is on. The recovery supervisor does
/// the starting, stopping and recovering.
pub async fn start_a11y(recovery: Handle) -> color_eyre::Result<()> {
	let conn = zbus::Connection::session().await?;
	let proxy = a11y_zbus::StatusProxy::new(&conn).await?;

	let mut watch_changes = proxy.receive_screen_reader_enabled_changed().await;
	let mut enabled = false;
	if let Ok(status) = proxy.screen_reader_enabled().await {
		enabled = status;
		if enabled {
			recovery.user_start(SCREEN_READER);
		}
	}
	while let Some(change) = watch_changes.next().await {
		let Ok(new_enabled) = change.get().await else {
			tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
			continue;
		};
		if enabled != new_enabled {
			enabled = new_enabled;
			if enabled {
				recovery.user_start(SCREEN_READER);
			} else {
				info!("Stopping screen reader");
				recovery.user_stop(SCREEN_READER);
			}
		}
	}
	Ok(())
}
