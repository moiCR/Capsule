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