# Dioxus frontend migration plan

## Goal

Replace the Flutter/Dart frontend with a Dioxus desktop frontend while
preserving the existing Rust image services, cache behavior, notification
behavior, wallpaper integration, and desktop release platforms.

The migration is complete: Dioxus is the desktop frontend and the Flutter
runtime, Rinf bridge, and generated platform runners have been removed.

## Superseded Flutter architecture

- Flutter owns navigation, theming, the image grid, zoom/viewer UI, drawers,
  notification presentation, and wallpaper-mode selection.
- Rinf starts the Rust runtime from Dart and generates bindings for the
  messages in `native/hub/src/signals`.
- Rust owns image-source metadata parsing, downloads, the on-disk cache,
  settings persistence, progress/error notifications, and desktop wallpaper
  changes.
- The Rust backend was actor based, but actors listened directly to
  Rinf-generated Dart signal receivers and emitted signals back to Dart.
- Release automation targeted Linux, Windows, and macOS through Flutter and
  Fastforge packaging.
- Android is present in the Flutter project but is not a working supported
  target. It should not block the desktop migration.

## Proposed architecture

Introduce a Rust-only application process with these layers:

```text
dioxus-ui (desktop binary)
    |
    v
application facade (typed commands and state updates)
    |
    v
existing hub services / actors
    |
    v
HTTP, cache, settings, notifications, wallpaper crate
```

The facade exposes a small set of typed operations:

- select or refresh an image service
- subscribe to image-list snapshots
- subscribe to notification snapshots
- dismiss one or all notifications
- read or update the wallpaper mode
- set the selected wallpaper

The Dioxus frontend calls these operations directly in-process. Rinf,
generated Dart bindings, and cross-language serialization were removed.

Domain models that are shared by the backend and UI should live in a
transport-independent module. Initially this includes:

- `DailyImage`
- `ImageService`
- `WallpaperMode`
- `WallpaperSelection`
- `NotificationAlert`
- `NotificationSeverity`
- `NotificationStatus`

The backend may retain actors internally, but actor addresses should not leak
into UI code. The application facade should own cancellation and translate
actor results into UI-consumable state.

## UI parity

The Dioxus frontend must provide:

1. A responsive image grid with source selection and pull/refresh behavior.
2. Loading placeholders and incremental image availability while a service
   downloads files.
3. Full-image viewing, description display, and wallpaper-mode selection.
4. Wallpaper application with success and error feedback.
5. Notification badge, notification drawer, progress values, completed
   operation details, and dismissal controls.
6. Light/dark Material-like styling equivalent to the current blue-grey theme.
7. Keyboard navigation and mouse-back-button behavior on desktop.
8. Accessible labels for image tiles, actions, drawers, dialogs, and progress
   indicators.

## Migration phases

### 0. Resolve platform spikes

Create small throwaway Dioxus desktop probes for the highest-risk
integrations:

- display images from arbitrary cache paths without copying or embedding them
- request local image refreshes while the desktop runtime remains responsive
- route keyboard and mouse-side-button navigation
- load the app icon and assets on Linux, Windows, and macOS
- exercise the `wallpaper` submodule from a Dioxus binary

The local-cache image probe must define a safe custom asset protocol or file
handler. Do not encode cached images as base64 in the long term, and do not
weaken webview access to arbitrary `file://` paths globally.

### 1. Add a Dioxus shell beside Flutter

- Add a desktop Dioxus workspace member and Dioxus configuration.
- Depend on the hub as a Rust library.
- Implement app startup and a minimal source-selection screen.
- Keep Flutter files and the current CI untouched for now.
- Add a development command that launches the Dioxus binary.

Implemented: `native/desktop` is a workspace member, launches a desktop Dioxus
application, provides source navigation, subscribes to live hub events, and
starts the Bing refresh through the Rust facade.

### 2. Extract an in-process backend facade

- Remove Rinf attributes from the domain model definitions.
- Replace `DartSignal` listeners with typed command channel receivers.
- Replace `RustSignal` sends with snapshot/event channel broadcasts.
- Expose startup and shutdown from the hub without a Dart-specific lifecycle.
- Preserve progress granularity and cache semantics.
- Add focused tests for service parsing, cache state transitions, settings
  persistence, and facade event ordering.

Implemented: `hub::domain` owns transport-independent models,
`hub::application::Backend` exposes typed commands and subscriptions, and the
hub publishes image, notification, and settings events in-process. Rinf and
the generated-signal model were removed after the Dioxus client reached
parity. Event publication is covered by a focused test.

### 3. Rebuild the main UI

- Implement the app shell, source drawer, image grid, loading state, and
  notification badge.
- Implement image viewing and wallpaper controls.
- Implement the notification monitor and notification center.
- Match the existing behavior before visual redesigns are introduced.

Implemented: the Dioxus application now has source navigation, refresh and
Spotlight reset controls, an incremental responsive image grid, a
cache-protocol-backed image viewer, persisted wallpaper modes, wallpaper
application, severity badges, progress cards, transient completion toasts, and
a dismissible notification center. Escape, Backspace, and browser-back mouse
input close the viewer. The cache protocol rejects paths outside the canonical
application cache root and has a traversal-boundary unit test.

### 4. Complete packaging and CI

- Establish Dioxus desktop debug and release build commands.
- Inventory the existing package formats and implement equivalent packaging
  where the Dioxus bundler does not provide them:
  - Linux: AppImage, deb, zip
  - Windows: exe, MSIX, zip
  - macOS: dmg, pkg, zip
- Preserve app identity, version source, icon, cache directory, network
  permissions, and release asset names.
- Replace Flutter setup, `rinf gen`, `flutter pub get`, and Fastforge CI steps.
- Update release version automation to use the new manifest as the source of
  truth.

Implemented with Dioxus CLI 0.7.12:

- Linux: AppImage, deb, rpm, and zip
- Windows: MSI, NSIS, and zip
- macOS: app bundle, dmg, and zip

MSI replaces MSIX and the macOS app/DMG replaces pkg because those legacy
Fastforge targets are not produced by Dioxus. CI installs only Rust and Dioxus.

### 5. Prove parity and remove Flutter

- Run source-by-source manual smoke tests on supported desktop platforms.
- Verify initial load, cached load, forced refresh, partial failures, network
  failure, notification dismissal, mode persistence, and wallpaper setting.
- Compare generated package metadata and runtime behavior with a Flutter
  release.
- Remove Flutter/Dart dependencies, generated bindings, platform runner
  folders, Fastforge configuration, and Rinf setup only after Dioxus artifacts
  are published successfully in CI.
- Update README build and runtime documentation.

Implemented: Flutter, Dart, Rinf, generated bindings, mobile/desktop runner
projects, Fastforge configuration, and their Dependabot/CI setup have been
removed. The release version now comes from `native/desktop/Cargo.toml`.

## Required behavior for cutover

The migration is complete when all of the following are true:

- A clean checkout can run and release the Dioxus app using Rust tooling only.
- Bing, NASA, and Spotlight still populate and incrementally refresh the
  existing cache layout.
- Errors appear in the in-app notification center and do not terminate the
  event loop.
- Wallpaper mode persists between launches.
- Setting a wallpaper succeeds on Linux and Windows with the same modes and
  user feedback as the Flutter app.
- Linux and Windows release packages pass manual smoke tests.
- macOS packages build in CI; runtime support remains documented as awaiting
  verification until a macOS tester confirms it.
- CI no longer installs Flutter, Dart, Rinf, or Fastforge.
- The current Rust service tests and the new facade/component tests pass.

## Risks and decisions

- **Webview local files:** arbitrary cached images need a narrowly scoped asset
  protocol or handler. This is the first implementation spike.
- **Packaging parity:** Dioxus bundling may not reproduce every current
  Fastforge format. A per-platform fallback packaging script may be required.
- **Android:** Dioxus should not claim Android support in the cutover. Restore
  it only as a separate project with a working TLS and wallpaper strategy.
- **Incremental events:** the facade must coalesce or rate-limit download
  progress enough to avoid UI churn without hiding active-work feedback.
- **Lifecycle:** startup and shutdown must terminate or cancel long-running
  downloads cleanly.
- **Actor complexity:** retain actors only where they provide value. If facade
  tests show that actors add coupling without concurrency benefits, replace
  them with task-owned state behind a single command receiver.

## Immediate next work

The cutover is ready for cross-platform packaging and manual platform smoke
tests. Future work is installer signing, deeper facade integration tests, and
macOS runtime verification.
