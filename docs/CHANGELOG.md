# Capsule Changelog

All notable changes to Capsule are documented in this file.

## v2.5.0

### Features
* **Minimalist Integrated Island Launcher**: Redesigned the Island launcher to open as a compact flush search input that dynamically expands into a minimalist vertical application list while typing, decoupled from the Bar grid launcher.
* **Idle Synced Lyrics Module**: Added a dedicated `Lyrics` idle Island module displaying the active synced lyric line in the pill during music playback (zero timer CPU when paused/stopped, opening the expanded view on click) along with a `show_lyrics` toggle in Island Settings.
* **Multiview Island Dashboard Overlays**: Removed floating Island satellites (and the legacy satellite corner-radius slider) and replaced them with flush, integrated in-dashboard multiviews featuring a unified 48px header with inline controls and minimalist list rows for Wi-Fi, Bluetooth, Audio, Calendar, and Tray menus.
* **Unified Minimalist Island Interface**: Redesigned all remaining Island modules (`Dashboard Home`, `Clipboard` vertical list, `Emoji`, `Default Expanded`, `Notification`, `Polkit`, `Appearance`, `Record`, and `Shelf`) onto a shared borderless integrated UI system with flush hairline headers, compact space management, and native rounded/concave surface inheritance.

### Improvements
* **Shared Service Infrastructure**: Added a unified `services::infra` layer providing a shared `reqwest::Client`, a bounded LRU cache with header-only image validation, on-demand XDG icon resolution replacing full-directory icon tree scans, and serialized D-Bus connection setup.
* **Memory & Cache Optimization**: Eliminated `rgba16` conversion spikes and duplicate full-file image decodes in clipboard history, pruned orphaned clipboard preview files, bounded the lyrics cache, shared global language fallback bundles with `Arc<str>`, and removed unused dependencies (`ksni`, `futures-signals`, `wayland-protocols`).
* **Idle CPU & On-Demand Leases**: Removed redundant 2-second audio polling in favor of `pactl` event streams, switched WeatherService to lazy startup, and introduced RAII `UsageLease` and `NetworkScanLease` handles backed by D-Bus `PropertiesChanged` signals so CPU/RAM sampling and full Wi-Fi/Bluetooth scans stay idle when unused.
* **Reactive `StateCell<T>` Service Architecture**: Introduced `StateCell<T>` (`watch::Sender<Arc<T>>` with change deduplication) and refactored `SystemService`, `NetworkService`, `PowerService`, `WeatherService`, `MprisService`, `SniHostService`, `RecordService`, and `CompositorService` around compact `Arc<Inner>` state with event-driven UPower D-Bus streams.
* **Event-Driven UI Subscriptions & Scoped Leases**: Replaced fixed-interval polling loops in the Island Dashboard, Bar, Bar Shared Panel Dashboard, Default/Expanded views, Orbit worker, and Lockscreen authentication check with `StateCell` subscriptions, clock-diff checks, and view-scoped `NetworkScanLease`/`UsageLease` lifetimes.
* **`gpui-component` UI Migration**: Wired vendored `gpui-component` (`0.2.0`) and `gpui-component-assets` with a Material 3 theme bridge (`ui::theme::sync_gpui_component_theme`) and asset fallback, migrated `Button`/`IconButton`, `Switch`, `Chip`, `Badge`, `Tooltip`, `Slider` theming, `Select`, `Textarea`, and all `Input` fields across the Installer, Settings, Lockscreen, Bar, and Island windows, and removed the legacy custom `Card`, `Select`, `TextArea`, and `Input` implementations.

### Bug Fixes
* **Duplicate Launcher App Execution**: Fixed a bug where pressing `Enter` in the Island or Bar launcher launched the selected application twice due to duplicate `capture_key_down` and `InputEvent::PressEnter` handling, and guarded against held-key repeats or post-launch triggers.
* **Lyrics Synchronization & Seeking**: Bypassed `zbus` property caching so MPRIS `Position` reads live playback positions across integer variants, added `Seeked` and `PropertiesChanged` D-Bus signal wakeups alongside persistent per-player position anchoring (keeping seek offsets even for players whose `Position` property stays stale/zero such as SimpMusic/`jmpris`), added monotonic rate-aware position tracking (`MediaTrack::current_position`) with UI seek reconciliation, duration-validated LRCLIB matching with title/artist cleanup, and LRC `[offset:]` + inline timestamp support.