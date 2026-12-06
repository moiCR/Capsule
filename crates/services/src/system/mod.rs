use crate::StateCell;
use anyhow::Result;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

pub mod audio;
pub mod brightness;
mod capture;
pub mod power;
mod usage;

pub use audio::{AudioSink, AudioSource};
pub use capture::CaptureStatus;
pub use usage::UsageStatus;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemStatus {
    pub volume: u32,
    pub is_muted: bool,
    pub input_volume: u32,
    pub is_input_muted: bool,
    pub brightness: u32,
    pub audio_sinks: Vec<AudioSink>,
    pub audio_sources: Vec<AudioSource>,
}

pub struct UsageLease {
    leases: Arc<AtomicUsize>,
    notify: Arc<tokio::sync::Notify>,
}

impl Drop for UsageLease {
    fn drop(&mut self) {
        self.leases.fetch_sub(1, Ordering::AcqRel);
        self.notify.notify_one();
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

struct SystemInner {
    status: StateCell<SystemStatus>,
    capture_status: StateCell<CaptureStatus>,
    target_volume: AtomicU32,
    volume_pending: AtomicBool,
    volume_notify: tokio::sync::Notify,
    target_input_volume: AtomicU32,
    input_volume_pending: AtomicBool,
    input_volume_notify: tokio::sync::Notify,
    audio_changed: Arc<tokio::sync::Notify>,
    usage_sample: tokio::sync::Mutex<Option<(u64, u64)>>,
    current_usage: StateCell<UsageStatus>,
    usage_leases: Arc<AtomicUsize>,
    usage_notify: Arc<tokio::sync::Notify>,
    last_usage_sample_ms: AtomicU64,
}

#[derive(Clone)]
pub struct SystemService(Arc<SystemInner>);

impl Default for SystemService {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemService {
    pub fn new() -> Self {
        let _guard = crate::tokio_handle().enter();
        let service = Self(Arc::new(SystemInner {
            status: StateCell::new(SystemStatus::default()),
            capture_status: StateCell::new(CaptureStatus::default()),
            target_volume: AtomicU32::new(0),
            volume_pending: AtomicBool::new(false),
            volume_notify: tokio::sync::Notify::new(),
            target_input_volume: AtomicU32::new(0),
            input_volume_pending: AtomicBool::new(false),
            input_volume_notify: tokio::sync::Notify::new(),
            audio_changed: Arc::new(tokio::sync::Notify::new()),
            usage_sample: tokio::sync::Mutex::new(None),
            current_usage: StateCell::new(UsageStatus::default()),
            usage_leases: Arc::new(AtomicUsize::new(0)),
            usage_notify: Arc::new(tokio::sync::Notify::new()),
            last_usage_sample_ms: AtomicU64::new(0),
        }));

        crate::spawn_tokio(capture::monitor(service.0.capture_status.clone()));

        let usage_service = service.clone();
        crate::spawn_tokio(async move {
            loop {
                while usage_service.0.usage_leases.load(Ordering::Acquire) == 0 {
                    usage_service.0.usage_notify.notified().await;
                }
                let u = usage_service.sample_usage().await;
                usage_service.0.current_usage.set(u);
                usage_service
                    .0
                    .last_usage_sample_ms
                    .store(now_epoch_ms(), Ordering::Release);
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                    _ = usage_service.0.usage_notify.notified() => {}
                }
            }
        });

        let service_events = service.clone();
        crate::spawn_tokio(async move {
            audio::listen_pactl_events(move || {
                let s = service_events.clone();
                tokio::spawn(async move {
                    let _ = s.refresh().await;
                })
            })
            .await;
        });

        let service_volume = service.clone();
        crate::spawn_tokio(async move {
            service_volume.run_volume_worker().await;
        });

        let service_input = service.clone();
        crate::spawn_tokio(async move {
            service_input.run_input_volume_worker().await;
        });

        service
    }

    pub async fn reset_usage_sample(&self) {
        *self.0.usage_sample.lock().await = None;
    }

    pub async fn sample_usage(&self) -> UsageStatus {
        let mut previous = self.0.usage_sample.lock().await;
        usage::sample(&mut previous).await
    }

    pub fn get_status(&self) -> SystemStatus {
        (*self.0.status.get()).clone()
    }

    pub fn subscribe_status(&self) -> watch::Receiver<Arc<SystemStatus>> {
        self.0.status.subscribe()
    }

    pub fn acquire_usage_lease(&self) -> UsageLease {
        self.0.usage_leases.fetch_add(1, Ordering::AcqRel);
        self.0.usage_notify.notify_one();
        UsageLease {
            leases: self.0.usage_leases.clone(),
            notify: self.0.usage_notify.clone(),
        }
    }

    pub fn get_usage_status(&self) -> UsageStatus {
        if self.0.usage_leases.load(Ordering::Acquire) == 0 {
            let now = now_epoch_ms();
            let last = self.0.last_usage_sample_ms.load(Ordering::Acquire);
            if now.saturating_sub(last) >= 2000
                && self
                    .0
                    .last_usage_sample_ms
                    .compare_exchange(last, now, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            {
                let service = self.clone();
                crate::spawn_tokio(async move {
                    let u = service.sample_usage().await;
                    service.0.current_usage.set(u);
                });
            }
        }
        *self.0.current_usage.get()
    }

    pub fn subscribe_usage(&self) -> watch::Receiver<Arc<UsageStatus>> {
        self.0.current_usage.subscribe()
    }

    pub fn get_capture_status(&self) -> CaptureStatus {
        *self.0.capture_status.get()
    }

    pub fn subscribe_capture(&self) -> watch::Receiver<Arc<CaptureStatus>> {
        self.0.capture_status.subscribe()
    }

    pub fn audio_changed(&self) -> Arc<tokio::sync::Notify> {
        self.0.audio_changed.clone()
    }

    pub async fn monitor_audio_levels(sender: watch::Sender<[f32; 12]>) {
        audio::monitor_audio_levels(sender).await
    }

    pub fn audio_levels(frame: &[u8; 1536]) -> [f32; 12] {
        audio::audio_levels(frame)
    }

    async fn run_volume_worker(&self) {
        loop {
            self.0.volume_notify.notified().await;
            tokio::time::sleep(Duration::from_millis(30)).await;

            if self.0.volume_pending.swap(false, Ordering::SeqCst) {
                let target = self.0.target_volume.load(Ordering::SeqCst);
                audio::apply_volume(target).await;
            }
        }
    }

    async fn run_input_volume_worker(&self) {
        loop {
            self.0.input_volume_notify.notified().await;
            tokio::time::sleep(Duration::from_millis(30)).await;

            if self.0.input_volume_pending.swap(false, Ordering::SeqCst) {
                let target = self.0.target_input_volume.load(Ordering::SeqCst);
                audio::apply_input_volume(target).await;
            }
        }
    }

    pub fn set_volume_fast(&self, percent: u32) {
        let percent = percent.min(100);
        self.0.status.update(|current| {
            current.volume = percent;
            if percent > 0 {
                current.is_muted = false;
            }
        });

        self.0.target_volume.store(percent, Ordering::SeqCst);
        self.0.volume_pending.store(true, Ordering::SeqCst);
        self.0.volume_notify.notify_one();
        self.0.audio_changed.notify_waiters();
    }

    pub fn set_input_volume_fast(&self, percent: u32) {
        let percent = percent.min(100);
        self.0.status.update(|current| {
            current.input_volume = percent;
            if percent > 0 {
                current.is_input_muted = false;
            }
        });

        self.0.target_input_volume.store(percent, Ordering::SeqCst);
        self.0.input_volume_pending.store(true, Ordering::SeqCst);
        self.0.input_volume_notify.notify_one();
        self.0.audio_changed.notify_waiters();
    }

    pub async fn refresh_audio(&self) -> Result<()> {
        let output = audio::fetch_audio_status().await;
        let input = audio::fetch_input_audio_status().await;
        let changed = self.0.status.update(|current| {
            let (volume, is_muted) = output.unwrap_or((current.volume, current.is_muted));
            let (input_volume, is_input_muted) =
                input.unwrap_or((current.input_volume, current.is_input_muted));
            current.volume = volume;
            current.is_muted = is_muted;
            current.input_volume = input_volume;
            current.is_input_muted = is_input_muted;
        });
        if changed {
            self.0.audio_changed.notify_waiters();
        }
        Ok(())
    }

    pub async fn refresh(&self) -> Result<()> {
        let output = audio::fetch_audio_status().await;
        let input = audio::fetch_input_audio_status().await;
        let brightness = brightness::fetch_brightness().await.unwrap_or(100);
        let audio_sinks = audio::fetch_audio_sinks().await;
        let audio_sources = audio::fetch_audio_sources().await;

        let current = self.0.status.get();
        let vol_muted = output.unwrap_or((current.volume, current.is_muted));
        let input_vol_muted = input.unwrap_or((current.input_volume, current.is_input_muted));
        let new_status = SystemStatus {
            volume: vol_muted.0,
            is_muted: vol_muted.1,
            input_volume: input_vol_muted.0,
            is_input_muted: input_vol_muted.1,
            brightness,
            audio_sinks,
            audio_sources,
        };

        if self.0.status.set(new_status) {
            self.0.audio_changed.notify_waiters();
        }

        Ok(())
    }

    pub async fn set_volume(&self, percent: u32) -> Result<()> {
        self.set_volume_fast(percent);
        Ok(())
    }

    pub async fn set_input_volume(&self, percent: u32) -> Result<()> {
        self.set_input_volume_fast(percent);
        Ok(())
    }

    pub async fn set_default_sink(&self, sink_name: &str) -> Result<()> {
        audio::set_default_sink(sink_name).await?;
        self.refresh().await
    }

    pub async fn set_default_source(&self, source_name: &str) -> Result<()> {
        audio::set_default_source(source_name).await?;
        self.refresh().await
    }

    pub async fn toggle_mute(&self) -> Result<()> {
        self.0.status.update(|current| {
            current.is_muted = !current.is_muted;
        });
        audio::apply_toggle_mute().await;
        self.refresh().await
    }

    pub async fn toggle_input_mute(&self) -> Result<()> {
        self.0.status.update(|current| {
            current.is_input_muted = !current.is_input_muted;
        });
        audio::apply_toggle_input_mute().await;
        self.refresh().await
    }

    pub async fn set_brightness(&self, percent: u32) -> Result<()> {
        brightness::set_brightness(percent).await?;
        self.refresh().await
    }

    pub async fn lock() -> Result<()> {
        power::lock().await
    }

    pub async fn suspend() -> Result<()> {
        power::suspend().await
    }

    pub async fn reboot() -> Result<()> {
        power::reboot().await
    }

    pub async fn logout() -> Result<()> {
        power::logout().await
    }

    pub async fn poweroff() -> Result<()> {
        power::poweroff().await
    }

    #[cfg(test)]
    pub(crate) async fn fetch_audio_status() -> Result<(u32, bool)> {
        audio::fetch_audio_status().await
    }

    #[cfg(test)]
    pub(crate) async fn fetch_input_audio_status() -> Result<(u32, bool)> {
        audio::fetch_input_audio_status().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn audio_visualizer_tracks_pcm_energy() {
        assert_eq!(SystemService::audio_levels(&[0; 1536]), [0.0; 12]);
        let mut frame = [0_u8; 1536];
        for sample in frame[..128].chunks_exact_mut(2) {
            sample.copy_from_slice(&8192_i16.to_le_bytes());
        }
        let levels = SystemService::audio_levels(&frame);
        assert_eq!(levels[0], 1.0);
        assert_eq!(&levels[1..], &[0.0; 11]);
        for sample in frame.chunks_exact_mut(2) {
            sample.copy_from_slice(&i16::MIN.to_le_bytes());
        }
        assert_eq!(SystemService::audio_levels(&frame), [1.0; 12]);
    }

    #[test]
    fn audio_refresh_recovers_and_preserves_last_volume() -> Result<()> {
        const FIXTURE_ENV: &str = "CAPSULE_AUDIO_TEST_DIR";
        if let Some(directory) = std::env::var_os(FIXTURE_ENV) {
            let directory = std::path::PathBuf::from(directory);
            return tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(async {
                    let service = SystemService(Arc::new(SystemInner {
                        status: StateCell::new(SystemStatus::default()),
                        capture_status: StateCell::new(CaptureStatus::default()),
                        target_volume: AtomicU32::new(0),
                        volume_pending: AtomicBool::new(false),
                        volume_notify: tokio::sync::Notify::new(),
                        target_input_volume: AtomicU32::new(0),
                        input_volume_pending: AtomicBool::new(false),
                        input_volume_notify: tokio::sync::Notify::new(),
                        audio_changed: Arc::new(tokio::sync::Notify::new()),
                        usage_sample: tokio::sync::Mutex::new(None),
                        current_usage: StateCell::new(UsageStatus::default()),
                        usage_leases: Arc::new(AtomicUsize::new(0)),
                        usage_notify: Arc::new(tokio::sync::Notify::new()),
                        last_usage_sample_ms: AtomicU64::new(0),
                    }));
                    assert!(SystemService::fetch_audio_status().await.is_err());
                    assert!(SystemService::fetch_input_audio_status().await.is_err());
                    service.refresh().await?;
                    assert_eq!(service.get_status().volume, 0);

                    let sink = directory.join("@DEFAULT_AUDIO_SINK@");
                    let source = directory.join("@DEFAULT_AUDIO_SOURCE@");
                    std::fs::write(&sink, "Volume: 0.83 [MUTED]\n")?;
                    service.refresh_audio().await?;
                    assert_eq!(service.get_status().volume, 83);
                    assert!(service.get_status().is_muted);

                    std::fs::write(&source, "Volume: 0.27 [MUTED]\n")?;
                    service.refresh().await?;
                    assert_eq!(service.get_status().input_volume, 27);
                    assert!(service.get_status().is_input_muted);

                    std::fs::write(directory.join("fail"), "")?;
                    std::fs::write(&sink, "Volume: 0.50\n")?;
                    std::fs::write(&source, "Volume: 0.50\n")?;
                    service.refresh_audio().await?;
                    service.refresh().await?;
                    assert_eq!(service.get_status().volume, 83);
                    assert!(service.get_status().is_muted);
                    assert_eq!(service.get_status().input_volume, 27);
                    assert!(service.get_status().is_input_muted);

                    std::fs::remove_file(directory.join("fail"))?;
                    std::fs::write(&sink, "Volume: 0.64\n")?;
                    service.refresh_audio().await?;
                    assert_eq!(service.get_status().volume, 64);
                    assert!(!service.get_status().is_muted);
                    Ok(())
                });
        }

        let directory = std::env::temp_dir().join(format!(
            "capsule-audio-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&directory)?;
        for (name, script) in [
            (
                "wpctl",
                "#!/bin/sh\n/bin/cat \"$CAPSULE_AUDIO_TEST_DIR/$2\" || exit 1\n[ ! -f \"$CAPSULE_AUDIO_TEST_DIR/fail\" ]\n",
            ),
            ("pactl", "#!/bin/sh\nexit 1\n"),
            ("brightnessctl", "#!/bin/sh\nexit 1\n"),
        ] {
            let path = directory.join(name);
            std::fs::write(&path, script)?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
        }
        let result = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "system::tests::audio_refresh_recovers_and_preserves_last_volume",
                "--nocapture",
            ])
            .env(FIXTURE_ENV, &directory)
            .env("PATH", &directory)
            .output();
        std::fs::remove_dir_all(&directory)?;
        let output = result?;
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(())
    }
}
