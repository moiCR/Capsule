use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::ConfigService;
use crate::ipc::{IpcCommand, push_ipc_command};
use tokio::sync::broadcast;

#[derive(Clone, Debug)]
pub enum IdleEvent {
    IdleTimeoutTriggered,
}

#[derive(Clone)]
pub struct IdleService {
    tx: broadcast::Sender<IdleEvent>,
    config: ConfigService,
    inhibited: Arc<AtomicBool>,
}

impl Default for IdleService {
    fn default() -> Self {
        Self::new(ConfigService::new())
    }
}

impl IdleService {
    pub fn new(config: ConfigService) -> Self {
        let _guard = crate::tokio_handle().enter();
        let (tx, _) = broadcast::channel(16);
        let inhibited = Arc::new(AtomicBool::new(false));
        let service = Self {
            tx,
            config,
            inhibited,
        };

        let svc_dbus = service.clone();
        crate::spawn_tokio(async move {
            svc_dbus.start_dbus_lock_listener().await;
        });

        let svc_input = service.clone();
        crate::spawn_tokio(async move {
            svc_input.start_physical_input_tracker().await;
        });

        service
    }

    pub fn subscribe(&self) -> broadcast::Receiver<IdleEvent> {
        self.tx.subscribe()
    }

    pub fn is_inhibited(&self) -> bool {
        self.inhibited.load(Ordering::SeqCst)
    }

    pub fn set_inhibited(&self, val: bool) {
        self.inhibited.store(val, Ordering::SeqCst);
    }

    pub fn toggle_inhibited(&self) -> bool {
        let prev = self.inhibited.fetch_xor(true, Ordering::SeqCst);
        !prev
    }

    async fn start_physical_input_tracker(&self) {
        let (tx_activity, mut rx_activity) = tokio::sync::mpsc::unbounded_channel::<()>();

        crate::spawn_tokio(start_hyprland_socket2_listener(tx_activity));

        let mut last_activity = std::time::Instant::now();
        let mut last_cursor_pos = String::new();

        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;

            let timeout_secs = self.config.get().lockscreen.idle_timeout;
            let mut has_activity = false;

            while rx_activity.try_recv().is_ok() {
                has_activity = true;
            }

            if let Ok(output) = std::process::Command::new("hyprctl")
                .arg("cursorpos")
                .output()
                && output.status.success()
            {
                let pos_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !pos_str.is_empty() {
                    if last_cursor_pos.is_empty() {
                        last_cursor_pos = pos_str;
                    } else if last_cursor_pos != pos_str {
                        last_cursor_pos = pos_str;
                        has_activity = true;
                    }
                }
            }

            let is_video_playing = {
                let players =
                    crate::mpris::MprisService::fetch_all_players_with_config(&self.config).await;
                players.iter().any(|p| {
                    if !p.is_playing {
                        return false;
                    }
                    let bus = p.bus_name.to_lowercase();
                    let name = p.player_name.to_lowercase();
                    !bus.contains("spotify") && !name.contains("spotify")
                })
            };

            if has_activity || is_video_playing || self.is_inhibited() {
                last_activity = std::time::Instant::now();
            } else if timeout_secs > 0 && last_activity.elapsed().as_secs() >= timeout_secs {
                eprintln!(
                    "[IdleService] Idle timeout reached ({}s). Triggering lockscreen.",
                    timeout_secs
                );
                push_ipc_command(IpcCommand::Lock);
                let _ = self.tx.send(IdleEvent::IdleTimeoutTriggered);
                last_activity = std::time::Instant::now();
            }
        }
    }

    async fn start_dbus_lock_listener(&self) {
        if let Some(conn) = crate::dbus_util::get_shared_system_conn().await {
            let tx1 = self.tx.clone();
            let conn1 = conn.clone();
            crate::spawn_tokio(async move {
                if let Ok(proxy) = zbus::Proxy::new(
                    &conn1,
                    "org.freedesktop.login1",
                    "/org/freedesktop/login1",
                    "org.freedesktop.login1.Manager",
                )
                .await
                {
                    if let Ok(mut stream) = proxy.receive_signal("PrepareForSleep").await {
                        use futures::StreamExt;
                        while let Some(msg) = stream.next().await {
                            if let Ok(going_to_sleep) = msg.body().deserialize::<bool>()
                                && going_to_sleep
                            {
                                push_ipc_command(IpcCommand::Lock);
                                let _ = tx1.send(IdleEvent::IdleTimeoutTriggered);
                            }
                        }
                    }
                }
            });

            let tx2 = self.tx.clone();
            crate::spawn_tokio(async move {
                if let Ok(proxy) = zbus::Proxy::new(
                    &conn,
                    "org.freedesktop.login1",
                    "/org/freedesktop/login1/session/auto",
                    "org.freedesktop.login1.Session",
                )
                .await
                {
                    if let Ok(mut stream) = proxy.receive_signal("Lock").await {
                        use futures::StreamExt;
                        while stream.next().await.is_some() {
                            push_ipc_command(IpcCommand::Lock);
                            let _ = tx2.send(IdleEvent::IdleTimeoutTriggered);
                        }
                    }
                }
            });
        }
    }
}

async fn start_hyprland_socket2_listener(tx_activity: tokio::sync::mpsc::UnboundedSender<()>) {
    let signature = match std::env::var("HYPRLAND_INSTANCE_SIGNATURE") {
        Ok(s) if !s.is_empty() => s,
        _ => return,
    };

    let socket_path = if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
        format!("{runtime_dir}/hypr/{signature}/.socket2.sock")
    } else {
        format!("/tmp/hypr/{signature}/.socket2.sock")
    };

    if let Ok(stream) = tokio::net::UnixStream::connect(&socket_path).await {
        use tokio::io::AsyncBufReadExt;
        let mut reader = tokio::io::BufReader::new(stream).lines();
        while let Ok(Some(_line)) = reader.next_line().await {
            let _ = tx_activity.send(());
        }
    }
}
