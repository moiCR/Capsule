# Capsule Changelog

All notable changes to Capsule are documented in this file.

## v2.5.0

### Improvements
* **Shared Service Infrastructure**: Added a unified `services::infra` layer providing a shared `reqwest::Client`, a bounded LRU cache with header-only image validation, on-demand XDG icon resolution replacing full-directory icon tree scans, and serialized D-Bus connection setup.
* **Memory & Cache Optimization**: Eliminated `rgba16` conversion spikes and duplicate full-file image decodes in clipboard history, pruned orphaned clipboard preview files, bounded the lyrics cache, shared global language fallback bundles with `Arc<str>`, and removed unused dependencies (`ksni`, `futures-signals`, `wayland-protocols`).
* **Idle CPU & On-Demand Leases**: Removed redundant 2-second audio polling in favor of `pactl` event streams, switched WeatherService to lazy startup, and introduced RAII `UsageLease` and `NetworkScanLease` handles backed by D-Bus `PropertiesChanged` signals so CPU/RAM sampling and full Wi-Fi/Bluetooth scans stay idle when unused.
* **Reactive `StateCell<T>` Service Architecture**: Introduced `StateCell<T>` (`watch::Sender<Arc<T>>` with change deduplication) and refactored `SystemService`, `NetworkService`, `PowerService`, `WeatherService`, `MprisService`, `SniHostService`, `RecordService`, and `CompositorService` around compact `Arc<Inner>` state with event-driven UPower D-Bus streams.
* **Event-Driven UI Subscriptions & Scoped Leases**: Replaced fixed-interval polling loops in the Island Dashboard, Bar, Bar Shared Panel Dashboard, Default/Expanded views, Orbit worker, and Lockscreen authentication check with `StateCell` subscriptions, clock-diff checks, and view-scoped `NetworkScanLease`/`UsageLease` lifetimes.
* **`gpui-component` UI Migration**: Wired vendored `gpui-component` (`0.2.0`) and `gpui-component-assets` with a Material 3 theme bridge (`ui::theme::sync_gpui_component_theme`) and asset fallback, migrated `Button`/`IconButton`, `Switch`, `Chip`, `Badge`, `Tooltip`, `Slider` theming, `Select`, `Textarea`, and all `Input` fields across the Installer, Settings, Lockscreen, Bar, and Island windows, and removed the legacy custom `Card`, `Select`, `TextArea`, and `Input` implementations.

## v2.4.0

### Features
* **Desktop Bar Mode**: Introduced a native desktop Bar display mode alongside Island mode, featuring modular dockless widgets, convex geometry, attached panels (Dashboard, Calendar, Media, Tray, Power), and a centered Spotlight launcher.
* **Interactive Widget Customizer**: Added a visual drag-and-drop palette in Settings to arrange and manage bar widgets across Left, Center, and Right zones.
* **KWin Wayland Support**: Added full compatibility with the KWin compositor, standalone session execution, and overlay lockscreen fallback with wallpaper blur.
* **Material 3 Design**: Applied a unified Material 3 Design visual system with layered surface cards, native sliders, and interactive text controls.

### Improvements
* **Display Mode Architecture**: Decoupled UI modes into configurable Island and Bar modules with dedicated settings and IPC controls.
* **Rendering & Input Optimization**: Eliminated compositor glass shader overhead on panel layers, implemented lock-free system tray reads, and refined keyboard focus to avoid intercepting compositor shortcuts.
* **Compositor Window Rules**: Added automatic rules to exclude Capsule from task switchers, pagers, and window close shortcuts in KWin.

### Bug Fixes
* **Window Close Handling**: Fixed issue where window close shortcuts would close the panel in KWin.


# Installer Changelog

All notable changes to Capsule Installer are documented in this file.

## v0.3.0

### Features
* **Sidebar Navigation**: Replaced the top header with a vertical multi-step sidebar showing real-time setup progress.
* **Native Window Titlebar**: Switched from custom client buttons to server-side window decorations managed by the compositor.

### Improvements
* **Material 3 Redesign**: Rebuilt the interface layout with balanced surface cards, feature highlights, and responsive spacing.
