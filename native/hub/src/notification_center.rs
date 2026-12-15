use std::collections::HashMap;

use crate::commands::{
    NotificationDismiss, NotificationDismissAll, NotificationRefresh, NotificationSnapshot,
};
use crate::common::debug_print;
use crate::domain::NotificationAlert;
use crate::events::{BackendEvent, EventPublisher};
use crate::services;
#[cfg(not(target_os = "android"))]
use crate::set_wallpaper;
use anyhow::Result;
use jiff::Timestamp;
use messages::prelude::{async_trait, Actor, Address, Context as MsgContext, Handler};
use tokio::spawn;

pub struct NotificationUpdate(pub NotificationAlert);

pub struct Notifications(pub HashMap<String, NotificationAlert>);

impl Notifications {
    fn get_pending(&self) -> Vec<String> {
        self.0
            .iter()
            .filter_map(|(key, alert)| {
                if alert.percent < 1.0 {
                    Some(key.to_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<String>>()
    }
}
pub struct NotificationActor {
    notifications: Notifications,
    events: EventPublisher,
}

impl Actor for NotificationActor {}
impl NotificationActor {
    pub(crate) fn new(notification_addr: Address<Self>, events: EventPublisher) -> Self {
        let _ = &notification_addr;
        Self {
            notifications: Notifications(HashMap::new()),
            events,
        }
    }
}

#[async_trait]
impl Handler<NotificationUpdate> for NotificationActor {
    type Result = Result<()>;

    async fn handle(
        &mut self,
        msg: NotificationUpdate,
        _context: &MsgContext<Self>,
    ) -> Self::Result {
        let mut found = false;
        let mut old_key = None;
        let mut just_finished = Vec::with_capacity(1);
        for (key, val) in self.notifications.0.iter_mut() {
            if val.title == msg.0.title {
                if val.percent >= 1.0 {
                    old_key = Some(key.to_owned());
                    break;
                }
                if msg.0.percent >= 1.0 {
                    just_finished.push(key.to_owned());
                }
                val.update(msg.0.clone());
                found = true;
                break;
            }
        }
        if let Some(old_key) = old_key {
            let old = self.notifications.0.remove(&old_key).unwrap();
            debug_print!("Removed outdated notification \"{}\"", old.title);
        }
        if !found {
            debug_print!("Adding new notification \"{}\"", msg.0.title);
            let timestamp = Timestamp::now()
                .strftime("%Y-%m-%dT%H:%M:%S%.3f%:z")
                .to_string();
            if msg.0.percent >= 1.0 {
                just_finished.push(timestamp.clone());
            }
            self.notifications.0.insert(timestamp, msg.0);
        }
        let results = NotificationSnapshot {
            notifications: self.notifications.0.clone(),
            pending: self.notifications.get_pending(),
            just_finished,
        };
        self.events
            .send(BackendEvent::Notifications(results.clone()));
        Ok(())
    }
}

#[async_trait]
impl Handler<NotificationRefresh> for NotificationActor {
    type Result = Result<()>;

    async fn handle(
        &mut self,
        _msg: NotificationRefresh,
        _context: &MsgContext<Self>,
    ) -> Self::Result {
        let results = NotificationSnapshot {
            notifications: self.notifications.0.clone(),
            pending: self.notifications.get_pending(),
            ..Default::default()
        };
        self.events
            .send(BackendEvent::Notifications(results.clone()));
        debug_print!("Done refreshing notifications");
        Ok(())
    }
}

#[async_trait]
impl Handler<NotificationDismiss> for NotificationActor {
    type Result = Result<()>;

    async fn handle(
        &mut self,
        msg: NotificationDismiss,
        _context: &MsgContext<Self>,
    ) -> Self::Result {
        debug_print!("Dismissing notification \"{}\"", msg.timestamp);
        self.notifications.0.remove(&msg.timestamp);
        let results = NotificationSnapshot {
            notifications: self.notifications.0.clone(),
            pending: self.notifications.get_pending(),
            ..Default::default()
        };
        self.events
            .send(BackendEvent::Notifications(results.clone()));
        Ok(())
    }
}

#[async_trait]
impl Handler<NotificationDismissAll> for NotificationActor {
    type Result = Result<()>;

    async fn handle(
        &mut self,
        _msg: NotificationDismissAll,
        _context: &MsgContext<Self>,
    ) -> Self::Result {
        debug_print!("Dismissing all notifications");
        self.notifications.0.clear();
        let results = NotificationSnapshot {
            notifications: self.notifications.0.clone(),
            pending: self.notifications.get_pending(),
            ..Default::default()
        };
        self.events
            .send(BackendEvent::Notifications(results.clone()));
        Ok(())
    }
}

pub(crate) struct ActorHandles {
    pub(crate) notifications: Address<NotificationActor>,
    pub(crate) images: Address<services::ImageServiceActor>,
    #[cfg(not(target_os = "android"))]
    pub(crate) wallpaper: Address<set_wallpaper::WallpaperActor>,
}

pub(crate) async fn create_actors(events: EventPublisher) -> Result<ActorHandles> {
    let actor_context = MsgContext::new();
    let actor_addr = actor_context.address();
    let actor = NotificationActor::new(actor_addr.clone(), events.clone());
    spawn(actor_context.run(actor));
    let images = services::create_actors(actor_addr.clone(), events).await?;
    #[cfg(not(target_os = "android"))]
    let wallpaper = set_wallpaper::create_actors(actor_addr.clone()).await?;
    Ok(ActorHandles {
        notifications: actor_addr,
        images,
        #[cfg(not(target_os = "android"))]
        wallpaper,
    })
}
