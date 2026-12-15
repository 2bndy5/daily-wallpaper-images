//! The actor model is highly recommended for state management,
//! as it provides modularity and scalability.
//! This module demonstrates how to use actors
//! within the async system in Rust.
//! To build a solid app, do not communicate by sharing memory;
//! instead, share memory by communicating.
#![cfg(not(target_os = "android"))]

use crate::{
    commands::SetWallpaper,
    common::{check_err, debug_print},
    domain::{NotificationAlert, NotificationSeverity, NotificationStatus, WallpaperMode},
    notification_center::{NotificationActor, NotificationUpdate},
};
use anyhow::{anyhow, Result};
use messages::prelude::{async_trait, Actor, Address, Context as MsgContext, Handler};
use tokio::spawn;
use wallpaper::{DesktopClient, DesktopWallpaper};

// The actor that holds the counter state and handles messages.
pub struct WallpaperActor {
    notification_center: Address<NotificationActor>,
}

// Implementing the `Actor` trait for `CountingActor`.
// This defines `CountingActor` as an actor in the async system.
impl Actor for WallpaperActor {}

impl WallpaperActor {
    pub fn new(
        setter_addr: Address<Self>,
        notification_center: Address<NotificationActor>,
    ) -> Self {
        let _ = setter_addr;
        Self {
            notification_center,
        }
    }
}

#[async_trait]
impl Handler<SetWallpaper> for WallpaperActor {
    type Result = Result<()>;
    // Handles messages received by the actor.
    async fn handle(&mut self, msg: SetWallpaper, _context: &MsgContext<Self>) -> Self::Result {
        let selection = msg.selected;
        debug_print!(
            "Setting wallpaper to {} (mode: {:?})",
            selection.path,
            selection.mode
        );
        let mode = selection.mode.map(|mode| match mode {
            WallpaperMode::Center => wallpaper::Mode::Center,
            WallpaperMode::Crop => wallpaper::Mode::Crop,
            WallpaperMode::Fit => wallpaper::Mode::Fit,
            WallpaperMode::Stretch => wallpaper::Mode::Stretch,
            WallpaperMode::Tile => wallpaper::Mode::Tile,
        });
        let result = (|| -> Result<()> {
            let mut client = check_err(
                DesktopWallpaper::new()
                    .map_err(|e| anyhow!("Failed to init desktop wallpaper client: {e:?}")),
            )?;
            client
                .set_wallpaper(&selection.path, mode)
                .map_err(|e| anyhow!("Failed to set wallpaper {}: {e:?}", selection.path))
        })();
        let notification = match &result {
            Ok(()) => NotificationAlert {
                title: "Set the desktop wallpaper".to_string(),
                body: "Success".to_string(),
                percent: 1.0,
                severity: NotificationSeverity::Info,
                status: NotificationStatus::default(),
            },
            Err(error) => NotificationAlert {
                title: "Failed to set the desktop wallpaper".to_string(),
                body: format!("{error:?}"),
                percent: 1.0,
                severity: NotificationSeverity::Error,
                status: NotificationStatus::default(),
            },
        };
        match self
            .notification_center
            .send(NotificationUpdate(notification))
            .await
        {
            Err(error) => {
                debug_print!("Failed to send wallpaper notification: {error:?}");
            }
            Ok(Err(error)) => {
                debug_print!("Failed to update wallpaper notification: {error:?}");
            }
            Ok(Ok(())) => {}
        }
        result
    }
}

// Creates and spawns the actors in the async system.
pub async fn create_actors(
    notification_center: Address<NotificationActor>,
) -> Result<Address<WallpaperActor>> {
    // Create actor contexts.
    let wallpaper_context = MsgContext::new();
    let wall_addr = wallpaper_context.address();

    // Spawn actors.
    let actor = WallpaperActor::new(wall_addr.clone(), notification_center);
    spawn(wallpaper_context.run(actor));
    Ok(wall_addr)
}
