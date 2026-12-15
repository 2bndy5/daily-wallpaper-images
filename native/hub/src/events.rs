use crate::domain::{DailyImage, ImageService, NotificationResults, WallpaperMode};
use tokio::sync::broadcast;

#[derive(Clone, Debug)]
pub enum BackendEvent {
    Images {
        service: ImageService,
        images: Vec<DailyImage>,
    },
    Notifications(NotificationResults),
    WallpaperMode(WallpaperMode),
}

#[derive(Clone, Debug)]
pub(crate) struct EventPublisher {
    sender: Option<broadcast::Sender<BackendEvent>>,
}

impl EventPublisher {
    pub(crate) fn direct(sender: broadcast::Sender<BackendEvent>) -> Self {
        Self {
            sender: Some(sender),
        }
    }

    pub(crate) fn send(&self, event: BackendEvent) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn publishes_events_to_direct_subscribers() {
        let (sender, _) = broadcast::channel(4);
        let publisher = EventPublisher::direct(sender);
        let mut subscriber = publisher.sender.as_ref().unwrap().subscribe();

        publisher.send(BackendEvent::WallpaperMode(WallpaperMode::Fit));

        assert!(matches!(
            subscriber.recv().await.unwrap(),
            BackendEvent::WallpaperMode(WallpaperMode::Fit)
        ));
    }
}
