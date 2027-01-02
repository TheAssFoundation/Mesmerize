//! What else is different while a game is in front: the screen stays on, also for somebody who plays with a controller and touches neither
//! mouse nor keyboard, and the computer runs at full speed. Both are asked of the programs that are in charge of it, without root, and
//! both end by themselves when Mesmer Mode does: whoever promised it sees that we are gone.

use zbus::blocking::{Connection, Proxy};

const WHO: &str = "net.mesmerize.MesmerMode";
const WHY: &str = "A game is being played";

#[derive(Default)]
pub struct Comfort {
    playing: bool,
    screen: Option<(Connection, u32)>,
    speed: Option<(Connection, u32)>,
}

impl Comfort {
    pub fn set(&mut self, playing: bool) {
        if std::mem::replace(&mut self.playing, playing) == playing {
            return;
        }
        if playing {
            // neither is a reason not to play: on a desktop without one of them there is nothing to ask for
            self.screen = screen_on().map_err(|error| println!("nobody to ask to keep the screen on: {error}")).ok();
            self.speed = full_speed().map_err(|error| println!("nobody to ask for full speed: {error}")).ok().flatten();
        } else {
            if let Some((bus, cookie)) = self.screen.take() {
                let _ = saver(&bus).and_then(|saver| saver.call::<_, _, ()>("UnInhibit", &cookie));
            }
            if let Some((bus, cookie)) = self.speed.take() {
                let _ = profiles(&bus).and_then(|profiles| profiles.call::<_, _, ()>("ReleaseProfile", &cookie));
            }
        }
    }
}

fn saver(bus: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(bus, "org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver")
}

fn profiles(bus: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(bus, "org.freedesktop.UPower.PowerProfiles", "/org/freedesktop/UPower/PowerProfiles", "org.freedesktop.UPower.PowerProfiles")
}

fn screen_on() -> zbus::Result<(Connection, u32)> {
    let bus = crate::systemd::connect()?;
    let cookie = saver(&bus)?.call("Inhibit", &(WHO, WHY))?;
    Ok((bus, cookie))
}

/// `None`: it runs at full speed already.
fn full_speed() -> zbus::Result<Option<(Connection, u32)>> {
    let bus = Connection::system()?;
    let proxy = profiles(&bus)?;
    if proxy.get_property::<String>("ActiveProfile")? == "performance" {
        return Ok(None);
    }
    let cookie = proxy.call("HoldProfile", &("performance", WHY, WHO))?;
    drop(proxy);
    Ok(Some((bus, cookie)))
}
