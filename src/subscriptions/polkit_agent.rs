// TODO: only open one dialog at a time?

use cosmic::iced::Subscription;
use cosmic::iced::futures::FutureExt;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use tokio_stream::wrappers::ReceiverStream;
use zbus::zvariant;

use crate::components::polkit_dialog;

const OBJECT_PATH: &str = "/com/system76/CosmicOsd";

pub fn subscription(system_connection: zbus::Connection) -> Subscription<Event> {
    struct Wrapper {
        id: &'static str,
        conn: zbus::Connection,
    }

    impl Hash for Wrapper {
        fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
            self.id.hash(state);
        }
    }

    Subscription::run_with(
        Wrapper {
            id: "dbus-polkit-agent",
            conn: system_connection,
        },
        |Wrapper {
             id: _id,
             conn: system_connection,
         }| {
            let connection = system_connection.clone();
            async move {
            let (sender, receiver) = mpsc::channel(32);
            tokio::spawn(async move {
                if let Err(e) = register_agent(&connection, sender).await {
                    log::warn!("Failed to register PolicyKit agent: {}. This is normal if an agent is already registered.", e);
                }
            });
            ReceiverStream::new(receiver)
        }
        .flatten_stream()
        },
    )
}

#[derive(Clone, Debug)]
pub enum Event {
    CreateDialog(polkit_dialog::Params),
    CancelDialog { cookie: String },
}

#[allow(dead_code)]
#[derive(Clone, Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
pub enum PolkitError {
    Failed,
    Cancelled,
    NotSupported,
    NotAuthorized,
    CancellationIdNotUnique,
}

#[derive(serde::Serialize)]
pub struct Subject<'a> {
    subject_kind: &'a str,
    subject_details: HashMap<&'a str, zvariant::Value<'a>>,
}

impl<'a> zvariant::Type for Subject<'a> {
    const SIGNATURE: &'static zvariant::Signature =
        <(String, HashMap<String, zvariant::Value>)>::SIGNATURE;
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Identity<'a> {
    identity_kind: &'a str,
    identity_details: HashMap<&'a str, zvariant::Value<'a>>,
}

impl<'a> zvariant::Type for Identity<'a> {
    const SIGNATURE: &'static zvariant::Signature =
        <(String, HashMap<String, zvariant::Value>)>::SIGNATURE;
}

#[zbus::proxy(
    default_service = "org.freedesktop.login1",
    interface = "org.freedesktop.login1.Session",
    default_path = "/org/freedesktop/login1/session/auto"
)]
trait LogindSession {
    #[zbus(property)]
    fn id(&self) -> zbus::Result<String>;
}

#[zbus::proxy(
    default_service = "org.freedesktop.PolicyKit1",
    interface = "org.freedesktop.PolicyKit1.Authority",
    default_path = "/org/freedesktop/PolicyKit1/Authority"
)]
trait PolkitAuthority {
    fn register_authentication_agent(
        &self,
        subject: Subject<'_>,
        locale: &str,
        object_path: &str,
    ) -> zbus::Result<()>;
    fn unregister_authentication_agent(
        &self,
        subject: Subject<'_>,
        object_path: &str,
    ) -> zbus::Result<()>;
}

struct PolkitAgent {
    sender: mpsc::Sender<Event>,
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl PolkitAgent {
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        icon_name: String,
        details: HashMap<String, String>,
        cookie: String,
        identities: Vec<Identity<'_>>,
    ) -> Result<(), PolkitError> {
        if let Some((_uid, pw_name)) = select_user_from_identities(&identities) {
            let (response_sender, response_receiver) = oneshot::channel();
            let icon_name = if !icon_name.is_empty() {
                Some(icon_name)
            } else {
                None
            };
            let _ = self
                .sender
                .send(Event::CreateDialog(polkit_dialog::Params {
                    pw_name,
                    action_id,
                    message,
                    icon_name,
                    details,
                    cookie,
                    response_sender: Arc::new(Mutex::new(Some(response_sender))),
                }))
                .await;
            response_receiver.await.unwrap()
        } else {
            Err(PolkitError::Failed)
        }
    }

    async fn cancel_authentication(&self, cookie: String) -> Result<(), PolkitError> {
        let _ = self.sender.send(Event::CancelDialog { cookie }).await;
        Ok(())
    }
}

fn select_user_from_identities(identities: &[Identity]) -> Option<(u32, String)> {
    let mut uids = Vec::new();
    for ident in identities {
        if ident.identity_kind == "unix-user"
            && let Some(zvariant::Value::U32(uid)) = ident.identity_details.get("uid")
        {
            uids.push(*uid);
        }
        // `unix-group` is apparently a thing too, but Gnome Shell doesn't seem to handle it...
    }

    // Like Gnome Shell, try own uid, then root, then first UID in `identities`
    let uid = *uids
        .iter()
        .find(|uid| **uid == uzers::get_current_uid())
        .or(uids.iter().find(|uid| **uid == 0))
        .or_else(|| uids.first())?;

    let user = uzers::get_user_by_uid(uid)?;
    Some((uid, user.name().to_str()?.to_string()))
}

async fn register_agent(
    system_connection: &zbus::Connection,
    sender: mpsc::Sender<Event>,
) -> zbus::Result<()> {
    let agent = PolkitAgent { sender };
    system_connection
        .object_server()
        .at(OBJECT_PATH, agent)
        .await?;

    let session = LogindSessionProxy::new(system_connection).await?;
    let session_id = session.id().await?;
    keep_registered(system_connection, &session_id).await
}

/// Register with polkit, and again every time polkit comes back.
///
/// Mesmerize: polkitd forgets its agents when it is restarted (a package update, `systemctl restart polkit`). The
/// agent stayed registered with a service that no longer existed, and nothing could ask for a password until the
/// next login. The bus tells us when the name `org.freedesktop.PolicyKit1` gets a new owner.
async fn keep_registered(
    system_connection: &zbus::Connection,
    session_id: &str,
) -> zbus::Result<()> {
    use cosmic::iced::futures::StreamExt;

    // Listen before the first registration, so a restart in between is not missed.
    let bus = zbus::fdo::DBusProxy::new(system_connection).await?;
    let mut owners = bus
        .receive_name_owner_changed_with_args(&[(0, POLKIT_NAME)])
        .await?;
    let first = register_with_authority(system_connection, session_id).await;
    if let Err(error) = &first {
        // Not fatal: polkit may simply not be running yet; it is tried again when it appears.
        log::warn!(
            "Failed to register PolicyKit agent: {error}. This is normal if an agent is already registered."
        );
    }
    while let Some(change) = owners.next().await {
        let Ok(args) = change.args() else { continue };
        if args.new_owner().is_none() {
            continue; // polkit went away; wait for it to come back
        }
        match register_with_authority(system_connection, session_id).await {
            Ok(()) => log::info!("PolicyKit was restarted: agent registered again"),
            Err(error) => log::warn!("PolicyKit was restarted, registering again failed: {error}"),
        }
    }
    Ok(())
}

const POLKIT_NAME: &str = "org.freedesktop.PolicyKit1";

async fn register_with_authority(
    system_connection: &zbus::Connection,
    session_id: &str,
) -> zbus::Result<()> {
    let mut subject_details = HashMap::new();
    subject_details.insert("session-id", session_id.into());
    let subject = Subject {
        subject_kind: "unix-session",
        subject_details,
    };

    // XXX locale
    let authority = PolkitAuthorityProxy::new(system_connection).await?;
    authority
        .register_authentication_agent(subject, "en_US", OBJECT_PATH)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Stands in for polkitd: counts the agents that register.
    struct Authority(Arc<AtomicUsize>);

    #[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
    impl Authority {
        async fn register_authentication_agent(
            &self,
            _subject: (String, HashMap<String, zvariant::OwnedValue>),
            _locale: String,
            _object_path: String,
        ) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    async fn authority(address: &str, count: Arc<AtomicUsize>) -> zbus::Connection {
        zbus::connection::Builder::address(address)
            .name(POLKIT_NAME)
            .serve_at("/org/freedesktop/PolicyKit1/Authority", Authority(count))
            .build()
            .await
            .unwrap()
    }

    async fn until(count: &AtomicUsize, wanted: usize) -> bool {
        for _ in 0..200 {
            if count.load(Ordering::SeqCst) >= wanted {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        false
    }

    /// A private bus, a stand-in polkit that is "restarted" twice: the agent registers each time.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_agent_registers_again_when_polkit_is_restarted() {
        let dir = std::env::temp_dir().join(format!("osd-polkit-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("bus");
        let address = format!("unix:path={}", socket.display());
        let mut daemon = std::process::Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--address", &address])
            .spawn()
            .expect("dbus-daemon is needed for this test");
        for _ in 0..200 {
            if socket.exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }

        let count = Arc::new(AtomicUsize::new(0));
        let first = authority(&address, count.clone()).await;
        let agent = zbus::connection::Builder::address(address.as_str())
            .build()
            .await
            .unwrap();
        let task = tokio::spawn(async move { keep_registered(&agent, "test-session").await });
        assert!(until(&count, 1).await, "registered at the start");

        // polkit is restarted: its bus name goes away and comes back with a new owner.
        drop(first);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let second = authority(&address, count.clone()).await;
        assert!(
            until(&count, 2).await,
            "registered again after the first restart"
        );
        drop(second);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let _third = authority(&address, count.clone()).await;
        assert!(until(&count, 3).await, "and after the second");

        task.abort();
        let _ = daemon.kill();
        let _ = daemon.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
