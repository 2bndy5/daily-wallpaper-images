use crate::domain::{
    DailyImage, ImageService, NotificationResults, WallpaperMode, WallpaperSelection,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Refresh {
    pub(crate) service: ImageService,
    pub(crate) reset: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ImageList {
    pub(crate) service: ImageService,
    pub(crate) images: Vec<DailyImage>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WallpaperModeCache {
    pub(crate) mode: Option<WallpaperMode>,
}

#[derive(Debug)]
pub(crate) struct SetWallpaper {
    pub(crate) selected: WallpaperSelection,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct NotificationRefresh;

#[derive(Debug, Clone)]
pub(crate) struct NotificationDismiss {
    pub(crate) timestamp: String,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct NotificationDismissAll;

pub(crate) type NotificationSnapshot = NotificationResults;
