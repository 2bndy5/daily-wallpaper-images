use crate::{
    commands::WallpaperModeCache, common::debug_print, domain::WallpaperMode, events::BackendEvent,
    services::ImageServiceActor,
};
use anyhow::{Context, Result};
use messages::prelude::{async_trait, Context as MsgContext, Handler};
use serde::{Deserialize, Serialize};
use tokio::fs;

#[derive(Debug, Serialize, Deserialize)]
struct Settings {
    mode: WallpaperMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: WallpaperMode::Fit,
        }
    }
}

#[async_trait]
impl Handler<WallpaperModeCache> for ImageServiceActor {
    type Result = Result<()>;

    async fn handle(
        &mut self,
        msg: WallpaperModeCache,
        _context: &MsgContext<Self>,
    ) -> Self::Result {
        let cached_settings = self.app_cache_dir.join("settings.json");

        let mut settings = if let Some(mode) = msg.mode {
            debug_print!("Setting mode to {mode:?}");
            Settings { mode }
        } else {
            Settings::default()
        };

        // if settings' cache does not exist or the mode is set with Some value
        if !cached_settings.exists() || msg.mode.is_some() {
            fs::write(
                &cached_settings,
                serde_json::to_string(&settings)
                    .with_context(|| "Failed to convert settings data to JSON")?,
            )
            .await?;
        }

        // A missing mode reads the persisted selection for the frontend.
        if msg.mode.is_none() {
            debug_print!("Getting WallpaperMode from cache");
            let cached_data = fs::read_to_string(cached_settings).await?;
            settings = serde_json::from_str(&cached_data)
                .with_context(|| "Failed to deserialize cached settings")?;
        }
        self.events.send(BackendEvent::WallpaperMode(settings.mode));
        Ok(())
    }
}
