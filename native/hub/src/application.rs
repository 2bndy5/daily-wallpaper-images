#[cfg(not(target_os = "android"))]
use crate::{commands::SetWallpaper, domain::WallpaperSelection, set_wallpaper::WallpaperActor};
use crate::{
    commands::{
        NotificationDismiss, NotificationDismissAll, NotificationRefresh, Refresh,
        WallpaperModeCache,
    },
    domain::{ImageService, WallpaperMode},
    events::{BackendEvent, EventPublisher},
    notification_center::{self, ActorHandles},
};
use anyhow::{anyhow, Result};
use messages::prelude::Address;
use tokio::sync::broadcast;

pub use crate::events::BackendEvent as Event;

#[derive(Clone)]
pub struct Backend {
    images: Address<crate::services::ImageServiceActor>,
    notifications: Address<crate::notification_center::NotificationActor>,
    #[cfg(not(target_os = "android"))]
    wallpaper: Address<WallpaperActor>,
    events: broadcast::Sender<BackendEvent>,
}

impl Backend {
    pub async fn start() -> Result<Self> {
        let (events, _) = broadcast::channel(4096);
        let actors =
            notification_center::create_actors(EventPublisher::direct(events.clone())).await?;
        Ok(Self::from_actors(actors, events))
    }

    fn from_actors(actors: ActorHandles, events: broadcast::Sender<BackendEvent>) -> Self {
        Self {
            images: actors.images,
            notifications: actors.notifications,
            #[cfg(not(target_os = "android"))]
            wallpaper: actors.wallpaper,
            events,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<BackendEvent> {
        self.events.subscribe()
    }

    pub async fn refresh(&self, service: ImageService, reset: bool) -> Result<()> {
        let mut images = self.images.clone();
        images
            .send(Refresh { service, reset })
            .await
            .map_err(|error| anyhow!("Failed to send refresh request: {error}"))?
    }

    pub async fn request_notifications(&self) -> Result<()> {
        let mut notifications = self.notifications.clone();
        notifications
            .send(NotificationRefresh)
            .await
            .map_err(|error| anyhow!("Failed to refresh notifications: {error}"))?
    }

    pub async fn dismiss_notification(&self, timestamp: String) -> Result<()> {
        let mut notifications = self.notifications.clone();
        notifications
            .send(NotificationDismiss { timestamp })
            .await
            .map_err(|error| anyhow!("Failed to dismiss notification: {error}"))?
    }

    pub async fn dismiss_all_notifications(&self) -> Result<()> {
        let mut notifications = self.notifications.clone();
        notifications
            .send(NotificationDismissAll)
            .await
            .map_err(|error| anyhow!("Failed to dismiss notifications: {error}"))?
    }

    pub async fn request_wallpaper_mode(&self) -> Result<()> {
        self.set_wallpaper_mode(None).await
    }

    pub async fn save_wallpaper_mode(&self, mode: WallpaperMode) -> Result<()> {
        self.set_wallpaper_mode(Some(mode)).await
    }

    async fn set_wallpaper_mode(&self, mode: Option<WallpaperMode>) -> Result<()> {
        let mut images = self.images.clone();
        images
            .send(WallpaperModeCache { mode })
            .await
            .map_err(|error| anyhow!("Failed to access wallpaper mode: {error}"))?
    }

    #[cfg(not(target_os = "android"))]
    pub async fn set_wallpaper(&self, path: String, mode: Option<WallpaperMode>) -> Result<()> {
        let mut wallpaper = self.wallpaper.clone();
        wallpaper
            .send(SetWallpaper {
                selected: WallpaperSelection { path, mode },
            })
            .await
            .map_err(|error| anyhow!("Failed to set wallpaper: {error}"))?
    }
}
