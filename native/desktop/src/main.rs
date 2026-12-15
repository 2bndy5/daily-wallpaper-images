mod cache_protocol;

use dioxus::html::geometry::WheelDelta;
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use dioxus_desktop::{Config, WindowBuilder};
use hub::{
    application::{Backend, Event},
    domain::{
        DailyImage, ImageService, NotificationAlert, NotificationResults, NotificationSeverity,
        WallpaperMode,
    },
};
use std::collections::{HashMap, HashSet};
use tokio::sync::broadcast::error::RecvError;

fn main() {
    let config = Config::new()
        .with_custom_protocol(cache_protocol::SCHEME, cache_protocol::handler)
        .with_window(
            WindowBuilder::new()
                .with_title("Daily Wallpaper Images")
                .with_inner_size(dioxus_desktop::LogicalSize::new(1180.0, 760.0)),
        );
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(app);
}

fn app() -> Element {
    let mut backend = use_signal(|| None::<Backend>);
    let mut selected_source = use_signal(|| ImageService::Bing);
    let mut images = use_signal(HashMap::<ImageService, Vec<DailyImage>>::new);
    let mut loaded_images = use_signal(HashSet::<String>::new);
    let mut refreshing_services = use_signal(HashSet::<ImageService>::new);
    let mut notifications = use_signal(NotificationResults::default);
    let mut status = use_signal(|| "Starting backend...".to_string());
    let mut last_error = use_signal(|| None::<String>);
    let mut finished_toasts = use_signal(Vec::<String>::new);
    let mut viewer = use_signal(|| None::<DailyImage>);
    let mut wallpaper_mode = use_signal(|| WallpaperMode::Fit);
    let mut show_notifications = use_signal(|| false);
    let mut show_description = use_signal(|| false);
    let mut sidebar_open = use_signal(|| false);
    let mut viewer_scale = use_signal(|| 1.0f64);
    let mut viewer_pan_x = use_signal(|| 0.0f64);
    let mut viewer_pan_y = use_signal(|| 0.0f64);
    let mut viewer_pointers = use_signal(HashMap::<i32, (f64, f64)>::new);

    use_future(move || async move {
        match Backend::start().await {
            Ok(client) => {
                let mut events = client.subscribe();
                backend.set(Some(client.clone()));
                status.set("Loading Bing images...".to_string());
                if let Err(error) = client.request_wallpaper_mode().await {
                    last_error.set(Some(error.to_string()));
                }
                if let Err(error) = client.request_notifications().await {
                    last_error.set(Some(error.to_string()));
                }
                if let Err(error) = client.refresh(ImageService::Bing, false).await {
                    last_error.set(Some(error.to_string()));
                }

                loop {
                    match events.recv().await {
                        Ok(Event::Images {
                            service,
                            images: new_images,
                        }) => {
                            let count = new_images
                                .iter()
                                .filter(|image| !image.url.is_empty())
                                .count();
                            images.write().insert(service, new_images);
                            refreshing_services.write().remove(&service);
                            if selected_source() == service {
                                status.set(format!(
                                    "{} ready ({count} images)",
                                    service.display_name()
                                ));
                            }
                        }
                        Ok(Event::Notifications(results)) => {
                            for service in ImageService::all() {
                                let title = format!("{} images", service.as_str());
                                if results
                                    .notifications
                                    .values()
                                    .any(|alert| alert.title == title && alert.percent >= 1.0)
                                {
                                    refreshing_services.write().remove(&service);
                                }
                            }
                            for id in &results.just_finished {
                                if !finished_toasts.read().contains(id) {
                                    finished_toasts.write().push(id.clone());
                                    let toast_id = id.clone();
                                    spawn(async move {
                                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                                        finished_toasts
                                            .write()
                                            .retain(|active_id| active_id != &toast_id);
                                    });
                                }
                            }
                            notifications.set(results);
                        }
                        Ok(Event::WallpaperMode(mode)) => {
                            wallpaper_mode.set(mode);
                        }
                        Err(RecvError::Lagged(skipped)) => {
                            last_error.set(Some(format!(
                                "Skipped {skipped} rapid backend updates; the latest state remains available."
                            )));
                        }
                        Err(error) => {
                            last_error
                                .set(Some(format!("The backend event stream stopped: {error}")));
                            break;
                        }
                    }
                }
            }
            Err(error) => {
                status.set("Backend failed to start".to_string());
                last_error.set(Some(error.to_string()));
            }
        }
    });

    let active_source = selected_source();
    let current_images = images
        .read()
        .get(&active_source)
        .cloned()
        .unwrap_or_default();
    let notification_results = notifications.read().clone();
    let active_error = last_error.read().clone();
    let active_image = viewer.read().clone();
    let mut toast_ids = notification_results.pending.clone();
    for id in finished_toasts.read().iter() {
        if !toast_ids.contains(id) {
            toast_ids.push(id.clone());
        }
    }
    toast_ids.sort();
    let mut notification_entries = notification_results
        .notifications
        .iter()
        .map(|(id, alert)| (id.clone(), alert.clone()))
        .collect::<Vec<_>>();
    notification_entries.sort_by(|left, right| right.0.cmp(&left.0));
    let notifications_empty = notification_entries.is_empty();

    rsx! {
        document::Link {
            rel: "stylesheet",
            href: asset!("/assets/tailwind.css"),
        }
        main {
            class: if sidebar_open() {
                "app-shell sidebar-open antialiased selection:bg-cyan-200/30"
            } else {
                "app-shell antialiased selection:bg-cyan-200/30"
            },
            tabindex: "0",
            onkeydown: move |event| {
                if event.key().to_string() == "Escape" {
                    if show_description() {
                        show_description.set(false);
                    } else if viewer.read().is_some() {
                        viewer.set(None);
                    } else if show_notifications() {
                        show_notifications.set(false);
                    } else if sidebar_open() {
                        sidebar_open.set(false);
                    }
                } else if event.key().to_string() == "Backspace" && viewer.read().is_some() {
                    viewer.set(None);
                }
            },
            onauxclick: move |event| {
                if event.trigger_button() == Some(MouseButton::Fourth) && viewer.read().is_some() {
                    event.prevent_default();
                    viewer.set(None);
                }
            },
            if sidebar_open() {
                button {
                    class: "sidebar-scrim",
                    aria_label: "Close image source menu",
                    onclick: move |_| sidebar_open.set(false),
                }
            }
            aside {
                class: "source-drawer",
                button {
                    class: "sidebar-close",
                    aria_label: "Close image source menu",
                    onclick: move |_| sidebar_open.set(false),
                    "×"
                }
                div {
                    class: "brand",
                    img {
                        class: "brand-icon",
                        src: asset!("/assets/app_icon_no_bg.png"),
                        alt: "",
                    }
                    div {
                        strong { "Daily Image Sources" }
                    }
                }
                nav {
                    aria_label: "Image sources",
                    for service in ImageService::all() {
                        {
                            let is_selected = service == active_source;
                            rsx! {
                                button {
                                    class: if is_selected { "source-button active" } else { "source-button" },
                                    aria_pressed: is_selected,
                                    onclick: move |_| {
                                        selected_source.set(service);
                                        sidebar_open.set(false);
                                        refreshing_services.write().insert(service);
                                        status.set(format!("Loading {}...", service.display_name()));
                                        if let Some(client) = backend.read().clone() {
                                            spawn(async move {
                                                if let Err(error) = client.refresh(service, false).await {
                                                    last_error.set(Some(error.to_string()));
                                                }
                                            });
                                        }
                                    },
                                    span { class: "source-name", "{service.display_name()}" }
                                }
                            }
                        }
                    }
                }
            }
            section {
                class: "workspace min-h-0",
                header {
                    class: "app-header",
                    button {
                        class: "menu-button",
                        aria_label: "Open image source menu",
                        aria_expanded: sidebar_open(),
                        onclick: move |_| sidebar_open.toggle(),
                        span { class: "menu-line" }
                        span { class: "menu-line" }
                        span { class: "menu-line" }
                    }
                    h1 { "{active_source.display_name()}" }
                    div {
                        class: "header-actions",
                        if active_source == ImageService::Spotlight {
                            button {
                                class: "lucky-button",
                                title: "I'm feeling lucky",
                                aria_label: "Fetch a new Spotlight image",
                                onclick: move |_| {
                                    if let Some(client) = backend.read().clone() {
                                        refreshing_services.write().insert(ImageService::Spotlight);
                                        images.write().insert(ImageService::Spotlight, Vec::new());
                                        loaded_images.write().retain(|path| {
                                            !path.contains("Windows Spotlight")
                                        });
                                        spawn(async move {
                                            if let Err(error) =
                                                client.refresh(ImageService::Spotlight, true).await
                                            {
                                                last_error.set(Some(error.to_string()));
                                            }
                                        });
                                    }
                                },
                                "8"
                            }
                        }
                        button {
                            class: "notification-button",
                            aria_label: format!(
                                "Open notifications, {} total",
                                notification_results.notifications.len()
                            ),
                            onclick: move |_| show_notifications.set(true),
                            svg {
                                class: "notification-icon",
                                width: "20",
                                height: "20",
                                view_box: "0 0 24 24",
                                fill: "currentColor",
                                path {
                                    d: "M18 8a6 6 0 0 0-5-5.91V1h-2v1.09A6 6 0 0 0 6 8c0 7-3 7-3 9v1h18v-1c0-2-3-2-3-9Zm-8 12h4a2 2 0 0 1-4 0Z",
                                }
                            }
                            if !notification_results.notifications.is_empty() {
                                span {
                                    class: "badge info",
                                    "{notification_results.notifications.len()}"
                                }
                            }
                        }
                    }
                }
                if let Some(error) = active_error {
                    div {
                        class: "error-panel",
                        role: "alert",
                        button {
                            class: "error-dismiss",
                            aria_label: "Dismiss backend error",
                            onclick: move |_| last_error.set(None),
                            "×"
                        }
                        strong { "Backend error" }
                        span { "{error}" }
                    }
                }
                if current_images.is_empty() || refreshing_services.read().contains(&active_source) {
                    LoadingGrid { name: active_source.display_name().to_string() }
                } else {
                    div {
                        class: "image-grid",
                        role: "list",
                        aria_label: format!("{} images", active_source.display_name()),
                        for image in current_images {
                            if image.url.is_empty() {
                                article {
                                    class: "image-card skeleton",
                                    role: "listitem",
                                    aria_label: format!("Loading {}", image.date),
                                }
                            } else {
                                {
                                    let open_image = image.clone();
                                    let image_id = image.url.clone();
                                    let load_id = image.url.clone();
                                    let display_date = if image.date.is_empty() {
                                        "Windows Spotlight".to_string()
                                    } else {
                                        image.date.clone()
                                    };
                                    let is_loaded = loaded_images.read().contains(&image_id);
                                    rsx! {
                                        button {
                                            class: if is_loaded {
                                                "image-card image-ready"
                                            } else {
                                                "image-card image-loading"
                                            },
                                            role: "listitem",
                                            aria_label: format!("View image from {display_date}"),
                                            onclick: move |_| {
                                                viewer.set(Some(open_image.clone()));
                                                viewer_scale.set(1.0);
                                                viewer_pan_x.set(0.0);
                                                viewer_pan_y.set(0.0);
                                                viewer_pointers.write().clear();
                                                show_description.set(false);
                                            },
                                            img {
                                                src: cache_protocol::image_url(&image.url),
                                                alt: image.description.clone(),
                                                loading: "lazy",
                                                decoding: "async",
                                                draggable: "false",
                                                onload: move |_| {
                                                    loaded_images.write().insert(load_id.clone());
                                                },
                                                onerror: move |_| {
                                                    loaded_images.write().remove(&image_id);
                                                },
                                            }
                                            span { class: "image-date", "{display_date}" }
                                            span { class: "image-caption", "{image.description}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if refreshing_services.read().contains(&active_source) {
                    div { class: "loading-status", role: "status", "{status()}" }
                }
            }

            if let Some(image) = active_image {
                {
                    let wallpaper_path = image.url.clone();
                    let viewer_src = cache_protocol::image_url(&image.url);
                    let viewer_description = image.description.clone();
                    let description_popover = image.description.clone();
                    rsx! {
                div {
                    class: "viewer-backdrop",
                    role: "dialog",
                    aria_modal: "true",
                    aria_label: format!("Image from {}", image.date),
                    header {
                        class: "viewer-header",
                        button {
                            class: "viewer-button back-button",
                            aria_label: "Back to image grid",
                            onclick: move |_| viewer.set(None),
                            "←"
                        }
                        div {
                            class: "viewer-title",
                            strong {
                                if image.date.is_empty() { "Windows Spotlight" } else { "{image.date}" }
                            }
                            span { "Preview and wallpaper options" }
                        }
                        div {
                            class: "viewer-actions",
                            button {
                                class: "viewer-button",
                                aria_label: "Show image description",
                                onclick: move |_| show_description.toggle(),
                                "i"
                            }
                            button {
                                class: "set-wallpaper-button",
                                onclick: move |_| {
                                    if let Some(client) = backend.read().clone() {
                                        let path = wallpaper_path.clone();
                                        let mode = wallpaper_mode();
                                        spawn(async move {
                                            if let Err(error) =
                                                client.set_wallpaper(path, Some(mode)).await
                                            {
                                                last_error.set(Some(error.to_string()));
                                            }
                                            viewer.set(None);
                                        });
                                    }
                                },
                                "Set as wallpaper"
                            }
                        }
                    }
                    div {
                        class: "viewer-body",
                        ondoubleclick: move |_| {
                            if viewer_scale() > 1.0 {
                                viewer_scale.set(1.0);
                                viewer_pan_x.set(0.0);
                                viewer_pan_y.set(0.0);
                            } else {
                                viewer_scale.set(1.5);
                            }
                        },
                        onwheel: move |event| {
                            event.prevent_default();
                            let delta = match event.delta() {
                                WheelDelta::Pixels(vector) => vector.y,
                                WheelDelta::Lines(vector) => vector.y * 24.0,
                                WheelDelta::Pages(vector) => vector.y * 240.0,
                            };
                            let next = (viewer_scale() * (-delta * 0.0015).exp()).clamp(1.0, 4.0);
                            viewer_scale.set(next);
                            if next == 1.0 {
                                viewer_pan_x.set(0.0);
                                viewer_pan_y.set(0.0);
                            }
                        },
                        onpointerdown: move |event| {
                            let point = event.client_coordinates();
                            viewer_pointers.write().insert(event.pointer_id(), (point.x, point.y));
                            event.prevent_default();
                        },
                        onpointermove: move |event| {
                            event.prevent_default();
                            let id = event.pointer_id();
                            let point = event.client_coordinates();
                            let previous = viewer_pointers.read().get(&id).copied();
                            if let Some((old_x, old_y)) = previous {
                                let mut pointers = viewer_pointers.write();
                                let before = pointers.values().copied().collect::<Vec<_>>();
                                pointers.insert(id, (point.x, point.y));
                                if before.len() == 2 {
                                    let old_distance = distance(before[0], before[1]);
                                    let after = pointers.values().copied().collect::<Vec<_>>();
                                    let new_distance = distance(after[0], after[1]);
                                    if old_distance > 0.0 {
                                        let next = (viewer_scale() * new_distance / old_distance)
                                            .clamp(1.0, 4.0);
                                        viewer_scale.set(next);
                                        if next == 1.0 {
                                            viewer_pan_x.set(0.0);
                                            viewer_pan_y.set(0.0);
                                        }
                                    }
                                } else if viewer_scale() > 1.0 {
                                    viewer_pan_x.set(clamp_pan(
                                        viewer_pan_x() + point.x - old_x,
                                        viewer_scale(),
                                    ));
                                    viewer_pan_y.set(clamp_pan(
                                        viewer_pan_y() + point.y - old_y,
                                        viewer_scale(),
                                    ));
                                }
                            }
                        },
                        onpointerup: move |event| {
                            viewer_pointers.write().remove(&event.pointer_id());
                        },
                        onpointercancel: move |event| {
                            viewer_pointers.write().remove(&event.pointer_id());
                        },
                        img {
                            class: "viewer-image",
                            src: viewer_src,
                            alt: viewer_description,
                            style: format!(
                                "transform: translate3d({}px, {}px, 0) scale({})",
                                viewer_pan_x(),
                                viewer_pan_y(),
                                viewer_scale()
                            ),
                        }
                    }
                    footer {
                        class: "viewer-options",
                        span { class: "option-label", "Wallpaper mode" }
                        div {
                            class: "mode-picker",
                            role: "group",
                            aria_label: "Wallpaper mode",
                            for mode in [
                                WallpaperMode::Fit,
                                WallpaperMode::Crop,
                                WallpaperMode::Center,
                                WallpaperMode::Stretch,
                                WallpaperMode::Tile,
                            ] {
                                {
                                    let is_selected = mode == wallpaper_mode();
                                    rsx! {
                                        button {
                                            class: if is_selected { "mode-button active" } else { "mode-button" },
                                            aria_pressed: is_selected,
                                            onclick: move |_| {
                                                wallpaper_mode.set(mode);
                                                if let Some(client) = backend.read().clone() {
                                                    spawn(async move {
                                                        if let Err(error) =
                                                            client.save_wallpaper_mode(mode).await
                                                        {
                                                            last_error.set(Some(error.to_string()));
                                                        }
                                                    });
                                                }
                                            },
                                            "{mode.display_name()}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if show_description() {
                        div {
                            class: "description-popover",
                            role: "dialog",
                            aria_label: "Image description",
                            button {
                                class: "popover-close",
                                aria_label: "Close image description",
                                onclick: move |_| show_description.set(false),
                                "×"
                            }
                            strong { "About this image" }
                            p { "{description_popover}" }
                        }
                    }
                }
                    }
                }
            }

            if show_notifications() {
                div {
                    class: "drawer-scrim",
                    onclick: move |_| show_notifications.set(false),
                }
                aside {
                    class: "notification-drawer",
                    role: "dialog",
                    aria_modal: "true",
                    aria_label: "Notification center",
                    header {
                        div {
                            span { class: "eyebrow", "ACTIVITY" }
                            h2 { "Notifications" }
                        }
                        div {
                            button {
                                class: "text-button",
                                disabled: notifications_empty,
                                onclick: move |_| {
                                    if let Some(client) = backend.read().clone() {
                                        spawn(async move {
                                            if let Err(error) =
                                                client.dismiss_all_notifications().await
                                            {
                                                last_error.set(Some(error.to_string()));
                                            }
                                        });
                                    }
                                },
                                "Clear all"
                            }
                            button {
                                class: "viewer-button",
                                aria_label: "Close notifications",
                                onclick: move |_| show_notifications.set(false),
                                "×"
                            }
                        }
                    }
                    div {
                        class: "notification-list",
                        if notifications_empty {
                            div {
                                class: "empty-state",
                                strong { "All caught up" }
                                span { "No new notifications to show." }
                            }
                        } else {
                            for (id, alert) in notification_entries.clone() {
                                NotificationCard {
                                    alert,
                                    timestamp: Some(id),
                                    on_dismiss: move |timestamp: String| {
                                        if let Some(client) = backend.read().clone() {
                                            spawn(async move {
                                                if let Err(error) =
                                                    client.dismiss_notification(timestamp).await
                                                {
                                                    last_error.set(Some(error.to_string()));
                                                }
                                            });
                                        }
                                    },
                                }
                            }
                        }
                    }
                }
            }

            if !show_notifications() && !toast_ids.is_empty() {
                div {
                    class: "toast-stack",
                    aria_live: "polite",
                    for id in toast_ids {
                        if let Some(alert) = notification_results.notifications.get(&id).cloned() {
                            NotificationCard {
                                alert,
                                timestamp: None,
                                on_dismiss: move |_| {},
                                compact: true,
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LoadingGrid(name: String) -> Element {
    rsx! {
        div {
            class: "loading-panel",
            role: "status",
            div { class: "loading-spinner" }
            strong { "Refreshing {name}" }
            span { "Checking the cache and downloading new images." }
        }
        div {
            class: "image-grid loading-grid",
            aria_hidden: "true",
            for _ in 0..8 {
                div { class: "image-card skeleton" }
            }
        }
    }
}

#[component]
fn NotificationCard(
    alert: NotificationAlert,
    timestamp: Option<String>,
    on_dismiss: EventHandler<String>,
    #[props(default = false)] compact: bool,
) -> Element {
    let percent = alert.percent.clamp(0.0, 1.0);
    let is_pending = percent < 1.0;
    let card_class = format!(
        "notification-card {} {}",
        severity_class(alert.severity),
        if compact { "compact" } else { "" }
    );
    rsx! {
        article {
            class: card_class,
            span { class: "severity-mark", "{severity_symbol(alert.severity)}" }
            div {
                class: "notification-content",
                strong { "{alert.title}" }
                p { "{alert.body.trim()}" }
                if is_pending {
                    div {
                        class: "progress-track",
                        role: "progressbar",
                        aria_valuenow: format!("{}", (percent * 100.0) as u8),
                        div {
                            class: "progress-value",
                            style: format!("width: {}%", percent * 100.0),
                        }
                    }
                    span { class: "progress-label", "{(percent * 100.0) as u8}%" }
                } else {
                    div {
                        class: "notification-meta",
                        if let Some(downloaded) = alert.status.downloaded.clone() {
                            span { "↓ {downloaded}" }
                        }
                        if let Some(removed) = alert.status.removed {
                            span { "Deleted {removed} files" }
                        }
                        if let Some(elapsed) = alert.status.elapsed.clone() {
                            span { "{elapsed}" }
                        }
                    }
                }
            }
            if let Some(timestamp) = timestamp {
                button {
                    class: "notification-dismiss",
                    aria_label: "Dismiss notification",
                    onclick: move |_| {
                        on_dismiss.call(timestamp.clone());
                    },
                    "×"
                }
            }
        }
    }
}

fn severity_class(severity: NotificationSeverity) -> &'static str {
    match severity {
        NotificationSeverity::Debug => "debug",
        NotificationSeverity::Info => "info",
        NotificationSeverity::Warning => "warning",
        NotificationSeverity::Error => "error",
    }
}

fn severity_symbol(severity: NotificationSeverity) -> &'static str {
    match severity {
        NotificationSeverity::Debug => "◇",
        NotificationSeverity::Info => "✓",
        NotificationSeverity::Warning => "!",
        NotificationSeverity::Error => "×",
    }
}

fn distance(left: (f64, f64), right: (f64, f64)) -> f64 {
    ((left.0 - right.0).powi(2) + (left.1 - right.1).powi(2)).sqrt()
}

fn clamp_pan(value: f64, scale: f64) -> f64 {
    let limit = 800.0 * (scale - 1.0);
    value.clamp(-limit, limit)
}
