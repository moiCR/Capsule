pub mod hyprland;
pub mod kwin;
pub mod mangowm;
pub mod niri;

use crate::StateCell;
use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, watch};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub id: i64,
    pub num: i32,
    pub name: String,
    pub is_special: bool,
    pub special_name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveWindowInfo {
    pub title: String,
    pub class: String,
}

impl Default for WorkspaceInfo {
    fn default() -> Self {
        Self {
            id: 1,
            num: 1,
            name: "1".to_string(),
            is_special: false,
            special_name: None,
        }
    }
}

pub trait Compositor: Send + Sync {
    fn get_refresh_rate(&self) -> f64;
    fn get_workspace(&self) -> Option<WorkspaceInfo>;
    fn get_workspaces(&self) -> Vec<WorkspaceInfo> {
        vec![]
    }
    fn switch_workspace(&self, _id: i64) {}
    fn request_layer_focus(&self) {}
    fn logout(&self) -> futures::future::BoxFuture<'_, anyhow::Result<()>> {
        Box::pin(crate::SystemService::logout())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompositorBackend {
    KWin,
    Hyprland,
    Niri,
    Mango,
}

impl CompositorBackend {
    fn detect(desktop: &str, kwin: bool, hyprland: bool, niri: bool, mango: bool) -> Self {
        for component in desktop.split(':') {
            match component.trim().to_ascii_lowercase().as_str() {
                "kde" | "plasma" | "kinetic" => return Self::KWin,
                "hyprland" => return Self::Hyprland,
                "niri" => return Self::Niri,
                "mango" | "mangowm" => return Self::Mango,
                _ => {}
            }
        }
        if kwin {
            Self::KWin
        } else if niri {
            Self::Niri
        } else if hyprland {
            Self::Hyprland
        } else if mango {
            Self::Mango
        } else {
            Self::KWin
        }
    }
}

struct CompositorInner {
    refresh_rate: StateCell<f64>,
    current_workspace: Arc<ArcSwap<WorkspaceInfo>>,
    workspace_tx: broadcast::Sender<WorkspaceInfo>,
    active_window: StateCell<ActiveWindowInfo>,
    keyboard_layout: StateCell<String>,
    compositor: Arc<dyn Compositor>,
    backend: CompositorBackend,
    kwin: Option<kwin::KWin>,
    mango: Option<mangowm::Mango>,
}

#[derive(Clone)]
pub struct CompositorService(Arc<CompositorInner>);

impl CompositorService {
    pub async fn logout(&self) -> anyhow::Result<()> {
        self.0.compositor.logout().await
    }

    pub fn is_kwin(&self) -> bool {
        self.0.backend == CompositorBackend::KWin
    }

    pub fn new() -> Self {
        let refresh_rate = StateCell::new(60.0);
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let backend = CompositorBackend::detect(
            &desktop,
            std::env::var_os("KWIN_WAYLAND").is_some()
                || std::env::var_os("KDE_FULL_SESSION").is_some(),
            std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some(),
            std::env::var_os(niri_ipc::socket::SOCKET_PATH_ENV).is_some(),
            std::env::var_os(mango_ipc::SOCKET_PATH_ENV).is_some(),
        );
        let kwin = (backend == CompositorBackend::KWin).then(kwin::KWin::new);
        let mango = (backend == CompositorBackend::Mango).then(mangowm::Mango::new);
        let compositor: Arc<dyn Compositor> = if let Some(backend) = &kwin {
            Arc::new(backend.clone())
        } else if let Some(backend) = &mango {
            Arc::new(backend.clone())
        } else if backend == CompositorBackend::Hyprland {
            Arc::new(hyprland::Hyprland::new())
        } else {
            Arc::new(niri::Niri::new())
        };
        let initial_ws = compositor.get_workspace().unwrap_or_default();
        let current_workspace = Arc::new(ArcSwap::from_pointee(initial_ws));
        let (workspace_tx, _) = broadcast::channel(32);
        let active_window = StateCell::new(ActiveWindowInfo::default());
        let keyboard_layout = StateCell::new("ES".to_string());

        let service = Self(Arc::new(CompositorInner {
            refresh_rate,
            current_workspace,
            workspace_tx,
            active_window,
            keyboard_layout,
            compositor,
            backend,
            kwin,
            mango,
        }));

        let service_clone = service.clone();
        if let Some(backend) = service.0.mango.clone() {
            crate::spawn_tokio(mangowm::run_output_listener(backend));
        }
        crate::spawn_tokio(async move {
            service_clone.run_polling_loop().await;
        });

        let service_workspace = service.clone();
        crate::spawn_tokio(async move {
            service_workspace.run_workspace_events_loop().await;
        });

        let service_window = service.clone();
        crate::spawn_tokio(async move {
            loop {
                if let Some(info) = service_window.fetch_active_window().await {
                    service_window.0.active_window.set(info);
                }
                tokio::time::sleep(Duration::from_millis(600)).await;
            }
        });

        let service_kb = service.clone();
        crate::spawn_tokio(async move {
            loop {
                if let Some(layout) = service_kb.fetch_keyboard_layout().await {
                    service_kb.0.keyboard_layout.set(layout);
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });

        service
    }

    pub fn get_active_window(&self) -> ActiveWindowInfo {
        (*self.0.active_window.get()).clone()
    }

    pub fn subscribe_active_window(&self) -> watch::Receiver<Arc<ActiveWindowInfo>> {
        self.0.active_window.subscribe()
    }

    pub fn get_keyboard_layout(&self) -> String {
        (*self.0.keyboard_layout.get()).clone()
    }

    pub fn subscribe_keyboard_layout(&self) -> watch::Receiver<Arc<String>> {
        self.0.keyboard_layout.subscribe()
    }

    pub async fn fetch_active_window(&self) -> Option<ActiveWindowInfo> {
        match self.0.backend {
            CompositorBackend::Hyprland => {
                let mut cmd = tokio::process::Command::new("hyprctl");
                cmd.args(["-j", "activewindow"]);
                cmd.kill_on_drop(true);
                let out = tokio::time::timeout(Duration::from_millis(500), cmd.output())
                    .await
                    .ok()?
                    .ok()?;
                if !out.status.success() {
                    return None;
                }
                let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
                let title = val
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let class = val
                    .get("class")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                Some(ActiveWindowInfo { title, class })
            }
            CompositorBackend::Niri => {
                let mut cmd = tokio::process::Command::new("niri");
                cmd.args(["msg", "-j", "focused-window"]);
                cmd.kill_on_drop(true);
                let out = tokio::time::timeout(Duration::from_millis(500), cmd.output())
                    .await
                    .ok()?
                    .ok()?;
                if !out.status.success() {
                    return None;
                }
                let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
                let title = val
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let class = val
                    .get("app_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                Some(ActiveWindowInfo { title, class })
            }
            _ => None,
        }
    }

    pub async fn fetch_keyboard_layout(&self) -> Option<String> {
        match self.0.backend {
            CompositorBackend::Hyprland => {
                let mut cmd = tokio::process::Command::new("hyprctl");
                cmd.args(["-j", "devices"]);
                cmd.kill_on_drop(true);
                let out = tokio::time::timeout(Duration::from_millis(500), cmd.output())
                    .await
                    .ok()?
                    .ok()?;
                if !out.status.success() {
                    return None;
                }
                let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
                let keyboards = val.get("keyboards")?.as_array()?;
                for kb in keyboards {
                    if let Some(keymap) = kb.get("active_keymap").and_then(|k| k.as_str()) {
                        if !keymap.is_empty() {
                            let lower = keymap.to_lowercase();
                            let short = if lower.contains("spanish") || lower.contains("español") {
                                "ES"
                            } else if lower.contains("english") || lower.contains("us") {
                                "US"
                            } else if lower.contains("latam") || lower.contains("latin") {
                                "LAT"
                            } else {
                                &keymap[..keymap.len().min(3)]
                            };
                            return Some(short.to_uppercase());
                        }
                    }
                    if let Some(layout) = kb.get("layout").and_then(|l| l.as_str()) {
                        if !layout.is_empty() {
                            return Some(layout.to_uppercase());
                        }
                    }
                }
                None
            }
            _ => None,
        }
    }

    pub async fn switch_keyboard_layout(&self) {
        if self.0.backend == CompositorBackend::Hyprland {
            let mut cmd = tokio::process::Command::new("hyprctl");
            cmd.args(["switchxkblayout", "all", "next"]);
            let _ = cmd.output().await;
            if let Some(l) = self.fetch_keyboard_layout().await {
                self.0.keyboard_layout.set(l);
            }
        }
    }

    pub async fn focused_application(&self) -> Option<String> {
        if let Some(mango) = &self.0.mango {
            return mango.focused_application().await;
        }
        if let Some(kwin) = &self.0.kwin {
            return kwin.focused_application().await;
        }
        let mut command = match self.0.backend {
            CompositorBackend::Hyprland => {
                let mut command = tokio::process::Command::new("hyprctl");
                command.args(["-j", "activewindow"]);
                command
            }
            CompositorBackend::Niri => {
                let mut command = tokio::process::Command::new("niri");
                command.args(["msg", "-j", "focused-window"]);
                command
            }
            _ => return None,
        };
        command.kill_on_drop(true);
        let output = tokio::time::timeout(Duration::from_secs(1), command.output())
            .await
            .ok()?
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
        value
            .get("class")
            .or_else(|| value.get("app_id"))?
            .as_str()
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    }

    pub fn get_refresh_rate(&self) -> f64 {
        *self.0.refresh_rate.get()
    }

    pub fn get_frame_duration(&self) -> Duration {
        let mut rate = self.get_refresh_rate();
        if rate > 1000.0 {
            rate /= 1000.0;
        }
        let rate = rate.clamp(30.0, 360.0);
        let micros = (1_000_000.0 / rate).round() as u64;
        Duration::from_micros(micros).max(Duration::from_millis(2))
    }

    pub fn get_frame_duration_ms(&self) -> u64 {
        let mut rate = self.get_refresh_rate();
        if rate > 1000.0 {
            rate /= 1000.0;
        }
        let rate = rate.clamp(30.0, 360.0);
        (1000.0 / rate).round().max(1.0) as u64
    }

    pub fn get_workspace(&self) -> WorkspaceInfo {
        (**self.0.current_workspace.load()).clone()
    }

    pub fn on_change_workspace(&self) -> broadcast::Receiver<WorkspaceInfo> {
        self.0.workspace_tx.subscribe()
    }

    pub fn request_layer_focus(&self) {
        self.0.compositor.request_layer_focus();
    }

    pub fn get_workspaces(&self) -> Vec<WorkspaceInfo> {
        self.0.compositor.get_workspaces()
    }

    pub fn switch_workspace(&self, id: i64) {
        self.0.compositor.switch_workspace(id);
    }

    async fn run_workspace_events_loop(&self) {
        if let Some(backend) = &self.0.mango {
            mangowm::run_events_listener(
                backend.clone(),
                self.0.current_workspace.clone(),
                self.0.workspace_tx.clone(),
            )
            .await;
            return;
        }
        if let Some(backend) = &self.0.kwin {
            kwin::run_events_listener(
                backend.clone(),
                self.0.current_workspace.clone(),
                self.0.workspace_tx.clone(),
            )
            .await;
            return;
        }
        let compositor = self.0.compositor.clone();
        let initial = crate::spawn_blocking(move || compositor.get_workspace())
            .await
            .ok()
            .flatten();

        if let Some(ws) = initial {
            let prev = self.0.current_workspace.load();
            if **prev != ws {
                self.0.current_workspace.store(Arc::new(ws.clone()));
                let _ = self.0.workspace_tx.send(ws);
            }
        }

        if self.0.backend == CompositorBackend::Hyprland {
            hyprland::run_events_listener(
                self.0.current_workspace.clone(),
                self.0.workspace_tx.clone(),
            )
            .await;
        } else if self.0.backend == CompositorBackend::Niri {
            niri::run_events_listener(
                self.0.current_workspace.clone(),
                self.0.workspace_tx.clone(),
            )
            .await;
        }
    }

    async fn run_polling_loop(&self) {
        let use_hyprland = self.0.backend == CompositorBackend::Hyprland;
        let use_niri = self.0.backend == CompositorBackend::Niri;

        loop {
            if let Some(backend) = &self.0.mango {
                backend.refresh().await;
            }
            let mango = self.0.mango.clone();
            let kwin = self.0.kwin.clone();
            let mut rate = crate::spawn_blocking(move || {
                std::panic::catch_unwind(|| {
                    if let Some(backend) = mango {
                        backend.get_refresh_rate()
                    } else if let Some(backend) = kwin {
                        backend.get_refresh_rate()
                    } else if use_hyprland {
                        hyprland::Hyprland::new().get_refresh_rate()
                    } else if use_niri {
                        niri::Niri::new().get_refresh_rate()
                    } else {
                        60.0
                    }
                })
                .unwrap_or(60.0)
            })
            .await
            .unwrap_or(60.0);

            if rate > 1000.0 {
                rate /= 1000.0;
            }
            let rate = rate.clamp(30.0, 360.0);

            let prev = *self.0.refresh_rate.get();
            if (prev - rate).abs() > 0.1 {
                crate::log_info!(
                    "COMPOSITOR",
                    "Detected active monitor refresh rate: {rate:.2} Hz (frame duration: {:.2} ms)",
                    1000.0 / rate
                );
            }
            self.0.refresh_rate.set_unchecked(rate);

            let compositor = self.0.compositor.clone();
            if let Some(active) = crate::spawn_blocking(move || compositor.get_workspace())
                .await
                .ok()
                .flatten()
            {
                let prev_ws = self.0.current_workspace.load();
                if **prev_ws != active {
                    self.0.current_workspace.store(Arc::new(active.clone()));
                    let _ = self.0.workspace_tx.send(active);
                }
            }

            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
}

impl Default for CompositorService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_selection_prefers_current_desktop_over_inherited_sockets() {
        for (desktop, expected) in [
            ("niri", CompositorBackend::Niri),
            ("Niri", CompositorBackend::Niri),
            ("Wayland:niri", CompositorBackend::Niri),
            ("Hyprland", CompositorBackend::Hyprland),
            ("mango", CompositorBackend::Mango),
            ("KDE", CompositorBackend::KWin),
            ("Plasma", CompositorBackend::KWin),
            ("KDE:plasma", CompositorBackend::KWin),
        ] {
            assert_eq!(
                CompositorBackend::detect(desktop, true, true, true, true),
                expected,
                "{desktop}",
            );
        }
    }

    #[test]
    fn backend_selection_falls_back_to_session_sockets() {
        assert_eq!(
            CompositorBackend::detect("", false, false, true, true),
            CompositorBackend::Niri,
        );
        assert_eq!(
            CompositorBackend::detect("", false, true, false, false),
            CompositorBackend::Hyprland,
        );
        assert_eq!(
            CompositorBackend::detect("", false, false, false, true),
            CompositorBackend::Mango,
        );
        assert_eq!(
            CompositorBackend::detect("", false, false, false, false),
            CompositorBackend::KWin,
        );
    }

    #[tokio::test]
    async fn test_compositor_service_workspace_methods() {
        let service = CompositorService::new();
        let mut rx = service.on_change_workspace();

        let initial_ws = service.get_workspace();
        assert!(initial_ws.num >= 1);

        let test_ws = WorkspaceInfo {
            id: 42,
            num: 42,
            name: "42".to_string(),
            is_special: false,
            special_name: None,
        };

        let _ = service.0.workspace_tx.send(test_ws.clone());
        let received = rx.recv().await;
        assert_eq!(received.ok(), Some(test_ws));
    }

    #[tokio::test]
    async fn test_compositor_service_refresh_rate() {
        let service = CompositorService::new();
        let rate = service.get_refresh_rate();
        assert!(rate >= 30.0);

        let dur = service.get_frame_duration();
        assert!(dur.as_micros() >= 2000);

        let ms = service.get_frame_duration_ms();
        assert!(ms >= 1);

        // Test defensive normalization with mHz (144000 mHz = 144 Hz)
        service.0.refresh_rate.set_unchecked(144000.0);
        let dur_144 = service.get_frame_duration();
        assert!(
            dur_144.as_micros() >= 6000 && dur_144.as_micros() <= 8000,
            "144000 mHz should produce ~6944 us, got: {:?}",
            dur_144
        );
        let ms_144 = service.get_frame_duration_ms();
        assert_eq!(ms_144, 7);

        // Test safety floor with extreme values
        service.0.refresh_rate.set_unchecked(1_000_000.0);
        let dur_floor = service.get_frame_duration();
        assert!(dur_floor.as_micros() >= 2000);
    }
}
