// SPDX-License-Identifier: GPL-3.0-only
//! Process protection: the switch and a short status of the session's
//! recovery supervisor (`net.mesmerize.Recovery1`, owned by cosmic-session).

use cosmic::widget::{settings, text};
use cosmic::{Apply, Task};
use cosmic_settings_page::{self as page, Section, section};
use slotmap::SlotMap;

const NAME: &str = "net.mesmerize.Recovery1";
const PATH: &str = "/net/mesmerize/Recovery1";

/// What the supervisor reports: the switch, managed parts, working parts,
/// parts waiting after failures, failures since login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub protection: bool,
    pub managed: u32,
    pub working: u32,
    pub waiting: u32,
    pub failures: u32,
}

#[derive(Clone, Debug)]
pub enum Message {
    /// `None`: no supervisor answered in this session.
    Status(Option<Status>),
    Toggle(bool),
}

impl From<Message> for crate::app::Message {
    fn from(message: Message) -> Self {
        crate::pages::Message::Protection(message).into()
    }
}

impl From<Message> for crate::pages::Message {
    fn from(message: Message) -> Self {
        crate::pages::Message::Protection(message)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    entity: page::Entity,
    /// Asked at least once.
    loaded: bool,
    status: Option<Status>,
    on_enter_handle: Option<cosmic::iced::task::Handle>,
}

impl page::AutoBind<crate::pages::Message> for Page {}

impl page::Page<crate::pages::Message> for Page {
    fn set_id(&mut self, entity: page::Entity) {
        self.entity = entity;
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<crate::pages::Message>>,
    ) -> Option<page::Content> {
        Some(vec![sections.insert(switch()), sections.insert(state())])
    }

    fn info(&self) -> page::Info {
        page::Info::new("process-protection", "security-high-symbolic")
            .title(fl!("process-protection"))
            .description(fl!("process-protection", "desc"))
    }

    fn on_enter(&mut self) -> Task<crate::pages::Message> {
        let (task, handle) = Task::future(async move {
            crate::pages::Message::Protection(Message::Status(read().await))
        })
        .abortable();
        self.on_enter_handle = Some(handle);
        task
    }

    fn on_leave(&mut self) -> Task<crate::pages::Message> {
        if let Some(handle) = self.on_enter_handle.take() {
            handle.abort();
        }
        Task::none()
    }
}

impl Page {
    pub fn update(&mut self, message: Message) -> cosmic::app::Task<crate::Message> {
        match message {
            Message::Status(status) => {
                self.loaded = true;
                self.status = status;
            }
            Message::Toggle(on) => {
                // Shown at once; the supervisor's answer follows and wins.
                if let Some(status) = self.status.as_mut() {
                    status.protection = on;
                }
                return cosmic::Task::future(async move { Message::Status(set(on).await) })
                    .map(crate::app::Message::from)
                    .map(Into::into);
            }
        }
        Task::none()
    }
}

async fn proxy() -> zbus::Result<zbus::Proxy<'static>> {
    let connection = zbus::Connection::session().await?;
    zbus::Proxy::new(&connection, NAME, PATH, NAME).await
}

async fn read() -> Option<Status> {
    let (protection, managed, working, waiting, failures): (bool, u32, u32, u32, u32) =
        match proxy().await {
            Ok(proxy) => proxy.call("Status", &()).await,
            Err(why) => Err(why),
        }
        .inspect_err(|why| tracing::warn!("process protection: no status: {why}"))
        .ok()?;
    Some(Status {
        protection,
        managed,
        working,
        waiting,
        failures,
    })
}

async fn set(on: bool) -> Option<Status> {
    match proxy().await {
        Ok(proxy) => {
            if let Err(why) = proxy.call::<_, _, bool>("SetProtection", &(on,)).await {
                tracing::error!("process protection: switch not applied: {why}");
            }
        }
        Err(why) => tracing::error!("process protection: {why}"),
    }
    read().await
}

fn switch() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        title = fl!("process-protection");
        about = fl!("process-protection", "about");
        unavailable = fl!("process-protection", "unavailable");
    });

    Section::default()
        .descriptions(descriptions)
        .view::<Page>(move |_binder, page, section| {
            let desc = &section.descriptions;
            let item = settings::item::builder(&*desc[title]).description(&*desc[about]);
            let item = match page.status {
                Some(status) => item.control(cosmic::Element::from(
                    cosmic::widget::toggler(status.protection).on_toggle(Message::Toggle),
                )),
                None if page.loaded => {
                    item.control(cosmic::Element::from(text::body(&*desc[unavailable])))
                }
                None => item.control(cosmic::Element::from(text::body(""))),
            };
            settings::section()
                .add(item)
                .apply(cosmic::Element::from)
                .map(crate::pages::Message::Protection)
        })
}

fn state() -> Section<crate::pages::Message> {
    crate::slab!(descriptions {
        working = fl!("process-protection-status", "working");
        waiting = fl!("process-protection-status", "waiting");
        failures = fl!("process-protection-status", "failures");
    });

    Section::default()
        .title(fl!("process-protection-status"))
        .descriptions(descriptions)
        .show_while::<Page>(|page| page.status.is_some())
        .view::<Page>(move |_binder, page, section| {
            let desc = &section.descriptions;
            let status = page.status.unwrap_or(Status {
                protection: true,
                managed: 0,
                working: 0,
                waiting: 0,
                failures: 0,
            });
            let row = |label: &str, value: u32| {
                settings::flex_item(label.to_string(), text::body(value.to_string()))
                    .align_items(cosmic::iced::Alignment::Center)
            };
            settings::section()
                .title(&section.title)
                .add(row(&desc[working], status.working))
                .add(row(&desc[waiting], status.waiting))
                .add(row(&desc[failures], status.failures))
                .apply(cosmic::Element::from)
                .map(crate::pages::Message::Protection)
        })
}
