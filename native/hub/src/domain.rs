use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct DailyImage {
    pub url: String,
    pub date: String,
    pub description: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageService {
    Bing,
    Nasa,
    Spotlight,
}

impl ImageService {
    pub fn all() -> [Self; 3] {
        [Self::Bing, Self::Nasa, Self::Spotlight]
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ImageService::Bing => "Bing",
            ImageService::Nasa => "NASA",
            ImageService::Spotlight => "Windows Spotlight",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ImageService::Bing => "Bing Images of the Day",
            ImageService::Nasa => "NASA Images of the Day",
            ImageService::Spotlight => "Windows Spotlight Images",
        }
    }

    pub fn is_daily(&self) -> bool {
        matches!(self, ImageService::Bing | ImageService::Nasa)
    }
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WallpaperMode {
    Center = 0,
    Crop = 1,
    Fit = 2,
    Stretch = 3,
    Tile = 4,
}

impl WallpaperMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Center => "Center",
            Self::Crop => "Crop",
            Self::Fit => "Fit",
            Self::Stretch => "Stretch",
            Self::Tile => "Tile",
        }
    }
}

#[cfg(not(target_os = "android"))]
#[derive(Debug, Clone, Deserialize)]
pub struct WallpaperSelection {
    pub path: String,
    pub mode: Option<WallpaperMode>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct NotificationResults {
    pub notifications: HashMap<String, NotificationAlert>,
    pub pending: Vec<String>,
    pub just_finished: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub struct NotificationAlert {
    pub title: String,
    pub body: String,
    pub percent: f32,
    pub severity: NotificationSeverity,
    pub status: NotificationStatus,
}

impl NotificationAlert {
    pub(crate) fn update(&mut self, other: Self) {
        self.body = other.body;
        self.percent = other.percent;
        self.severity = other.severity;
        self.status = other.status;
    }
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotificationSeverity {
    Debug,
    Info,
    Warning,
    Error,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default, PartialEq, Eq)]
pub struct NotificationStatus {
    pub downloaded: Option<String>,
    pub removed: Option<u8>,
    pub elapsed: Option<String>,
}
