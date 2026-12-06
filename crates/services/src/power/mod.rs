use crate::StateCell;
use crate::dbus_util::get_shared_system_conn;
use futures::StreamExt;
use std::sync::Arc;
use tokio::sync::watch;
use tokio::time::Duration;
use zbus::fdo::PropertiesProxy;
use zbus::zvariant::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryStatus {
    pub percentage: u8,
    pub is_charging: bool,
}

fn read_system_battery() -> Option<BatteryStatus> {
    let entries = std::fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name()?.to_string_lossy();
        if !name.starts_with("BAT") {
            let ptype = std::fs::read_to_string(path.join("type")).ok();
            if !ptype.is_some_and(|t| t.trim() == "Battery") {
                continue;
            }
        }
        let cap_str = std::fs::read_to_string(path.join("capacity")).ok()?;
        let percentage = cap_str.trim().parse::<u8>().ok()?.min(100);
        let status_str = std::fs::read_to_string(path.join("status")).unwrap_or_default();
        let is_charging = status_str.trim() == "Charging";
        return Some(BatteryStatus {
            percentage,
            is_charging,
        });
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerProfile {
    Performance,
    Balanced,
    PowerSaver,
}

impl PowerProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            PowerProfile::Performance => "performance",
            PowerProfile::Balanced => "balanced",
            PowerProfile::PowerSaver => "power-saver",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "performance" => PowerProfile::Performance,
            "power-saver" => PowerProfile::PowerSaver,
            _ => PowerProfile::Balanced,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            PowerProfile::Performance => "Performance",
            PowerProfile::Balanced => "Balanced",
            PowerProfile::PowerSaver => "Power Saver",
        }
    }

    pub fn icon_name(&self) -> &'static str {
        match self {
            PowerProfile::Performance => "zap.svg",
            PowerProfile::Balanced => "scale.svg",
            PowerProfile::PowerSaver => "leaf.svg",
        }
    }
}

struct PowerInner {
    active_profile: StateCell<PowerProfile>,
    battery: StateCell<Option<BatteryStatus>>,
}

#[derive(Clone)]
pub struct PowerService(Arc<PowerInner>);

impl Default for PowerService {
    fn default() -> Self {
        Self::new()
    }
}

impl PowerService {
    pub fn new() -> Self {
        let _guard = crate::tokio_handle().enter();
        let service = Self(Arc::new(PowerInner {
            active_profile: StateCell::new(PowerProfile::Balanced),
            battery: StateCell::new(read_system_battery()),
        }));

        let svc_clone = service.clone();
        crate::spawn_tokio(async move {
            svc_clone.start_polling().await;
        });

        service
    }

    pub fn get_active_profile(&self) -> PowerProfile {
        (*self.0.active_profile.get()).clone()
    }

    pub fn get_battery(&self) -> Option<BatteryStatus> {
        *self.0.battery.get()
    }

    pub fn subscribe_profile(&self) -> watch::Receiver<Arc<PowerProfile>> {
        self.0.active_profile.subscribe()
    }

    pub fn subscribe_battery(&self) -> watch::Receiver<Arc<Option<BatteryStatus>>> {
        self.0.battery.subscribe()
    }

    pub fn set_active_profile(&self, profile: PowerProfile) {
        self.0.active_profile.set(profile.clone());

        crate::spawn_tokio(async move {
            if let Some(conn) = get_shared_system_conn().await
                && let Ok(builder) =
                    PropertiesProxy::builder(&conn).destination("net.hadess.PowerProfiles")
                && let Ok(builder) = builder.path("/net/hadess/PowerProfiles")
                && let Ok(proxy) = builder.build().await
                && let Ok(iface) = "net.hadess.PowerProfiles".try_into()
            {
                let _ = proxy
                    .set(iface, "ActiveProfile", Value::from(profile.as_str()))
                    .await;
            }
        });
    }

    async fn refresh_profile(&self, proxy: &PropertiesProxy<'_>) {
        if let Ok(iface) = "net.hadess.PowerProfiles".try_into()
            && let Ok(val) = proxy.get(iface, "ActiveProfile").await
            && let Ok(str_val) = String::try_from(val)
        {
            self.0.active_profile.set(PowerProfile::from_str(&str_val));
        }
    }

    async fn start_polling(&self) {
        let proxy = if let Some(conn) = get_shared_system_conn().await
            && let Ok(builder) =
                PropertiesProxy::builder(&conn).destination("net.hadess.PowerProfiles")
            && let Ok(builder) = builder.path("/net/hadess/PowerProfiles")
        {
            builder.build().await.ok()
        } else {
            None
        };

        let mut profile_stream = match proxy.as_ref() {
            Some(p) => p.receive_properties_changed().await.ok(),
            None => None,
        };

        loop {
            self.0.battery.set(read_system_battery());
            if let Some(ref p) = proxy {
                self.refresh_profile(p).await;
            }

            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(15)) => {}
                Some(_) = async {
                    match profile_stream.as_mut() {
                        Some(stream) => stream.next().await,
                        None => std::future::pending().await,
                    }
                } => {}
            }
        }
    }
}
