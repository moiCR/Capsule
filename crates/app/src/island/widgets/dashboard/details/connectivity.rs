use super::super::DashboardAction as Action;
use super::{
    RowSpec, empty_state, header_bar, header_icon_btn, header_switch, header_title, list, shell,
    subview_row,
};
use crate::island::module::dashboard::DashboardModule;
use gpui::{AnyElement, ColorExt, Context, FontWeight, IntoElement, div, prelude::*, px, svg};
use gpui_component::input::Input;
use ui::theme::Theme;

fn wifi_signal_icon(signal: u8) -> &'static str {
    if signal >= 70 {
        "wifi.svg"
    } else if signal >= 40 {
        "wifi-high.svg"
    } else if signal >= 15 {
        "wifi-low.svg"
    } else {
        "wifi-zero.svg"
    }
}

pub(super) fn wifi(
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let network = &module.snapshot.network;
    let duration = module.snapshot.duration;

    let trailing = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(header_icon_btn(
            "dashboard-wifi-scan",
            "rotate-ccw.svg",
            Action::ScanWifi,
            network.is_scanning_wifi,
            theme,
            cx,
        ))
        .child(header_switch(
            "dashboard-wifi-power",
            network.wifi_enabled,
            Action::Wifi,
            theme,
            cx,
        ))
        .into_any_element();

    let header = header_bar(
        header_title(
            "wifi.svg",
            module.text("quick_settings.wifi_networks", cx),
            theme,
        ),
        Some(trailing),
        theme,
        cx,
    );

    let err = module
        .navigation
        .error
        .clone()
        .or_else(|| network.wifi_error.clone());

    let body = if !network.wifi_enabled {
        empty_state(
            "wifi-zero.svg",
            module.text("dashboard.disabled", cx),
            theme,
        )
    } else if network.wifi_ap_list.is_empty() {
        empty_state(
            "wifi.svg",
            module.text("quick_settings.no_wifi_found", cx),
            theme,
        )
    } else {
        let mut content = list("dashboard-wifi-list");
        for ap in &network.wifi_ap_list {
            let pending = network.connecting_wifi_ssid.as_deref() == Some(&ap.ssid);
            let subtitle = if pending {
                Some(module.text("quick_settings.connecting", cx))
            } else if ap.is_connected {
                Some(module.text("dashboard.connected", cx))
            } else {
                None
            };
            let secured = !ap.security.is_empty() && ap.security != "--";
            let muted_fg = if ap.is_connected {
                theme.on_primary_container().opacity(0.75)
            } else {
                theme.foreground_muted()
            };

            let row_trailing = div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .when(secured && !ap.is_saved && !ap.is_connected, |s| {
                    s.child(svg().path("lock.svg").size(px(12.0)).text_color(muted_fg))
                })
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(muted_fg)
                        .child(format!("{}%", ap.signal)),
                )
                .when(ap.is_connected, |s| {
                    s.child(
                        svg()
                            .path("check.svg")
                            .size(px(14.0))
                            .text_color(theme.primary()),
                    )
                })
                .into_any_element();

            content = content.child(subview_row(
                RowSpec {
                    id: format!("dashboard-network-{}", ap.ssid).into(),
                    icon: Some(wifi_signal_icon(ap.signal)),
                    title: ap.ssid.clone(),
                    subtitle,
                    trailing: Some(row_trailing),
                    selected: ap.is_connected,
                    enabled: true,
                    action: Some(Action::SelectWifi(ap.ssid.clone())),
                },
                duration,
                theme,
                cx,
            ));

            if module.navigation.selected_ssid.as_deref() == Some(&ap.ssid) {
                let hover_primary = theme.primary_hover();
                content = content.child(
                    div()
                        .mx(px(4.0))
                        .my(px(4.0))
                        .h(px(40.0))
                        .pl(px(12.0))
                        .pr(px(4.0))
                        .rounded(px(10.0))
                        .bg(theme.surface_container_high().opacity(0.75))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div().flex_1().min_w_0().child(
                                Input::new(&module.navigation.password_input)
                                    .appearance(false)
                                    .bordered(false)
                                    .w_full(),
                            ),
                        )
                        .child(
                            div()
                                .id("dashboard-wifi-connect")
                                .h(px(30.0))
                                .px(px(12.0))
                                .rounded(px(8.0))
                                .bg(theme.primary())
                                .text_color(theme.on_primary())
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover_style(move |s| s.bg(hover_primary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.dispatch(Action::ConnectWifi, cx);
                                }))
                                .child(module.text("quick_settings.connect", cx)),
                        ),
                );
            }
        }
        content.into_any_element()
    };

    shell(header, err, body, theme)
}

pub(super) fn bluetooth(
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let network = &module.snapshot.network;
    let duration = module.snapshot.duration;

    let trailing = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(header_icon_btn(
            "dashboard-bluetooth-scan",
            "rotate-ccw.svg",
            Action::ScanBluetooth,
            network.is_scanning_bluetooth,
            theme,
            cx,
        ))
        .child(header_switch(
            "dashboard-bluetooth-power",
            network.bluetooth_enabled,
            Action::Bluetooth,
            theme,
            cx,
        ))
        .into_any_element();

    let header = header_bar(
        header_title(
            "bluetooth.svg",
            module.text("quick_settings.bt_devices", cx),
            theme,
        ),
        Some(trailing),
        theme,
        cx,
    );

    let err = module
        .navigation
        .error
        .clone()
        .or_else(|| network.bluetooth_error.clone());

    let body = if !network.bluetooth_enabled {
        empty_state(
            "bluetooth.svg",
            module.text("dashboard.disabled", cx),
            theme,
        )
    } else if network.bluetooth_device_list.is_empty() {
        empty_state(
            "bluetooth.svg",
            module.text("quick_settings.no_bt_found", cx),
            theme,
        )
    } else {
        let mut content = list("dashboard-bluetooth-list");
        for device in &network.bluetooth_device_list {
            let status = if network.connecting_bluetooth_mac.as_deref() == Some(&device.mac) {
                "quick_settings.connecting"
            } else if device.is_connected {
                "dashboard.connected"
            } else if device.is_paired {
                "quick_settings.paired"
            } else {
                "quick_settings.unpaired"
            };
            let row_trailing = device.is_connected.then(|| {
                svg()
                    .path("check.svg")
                    .size(px(15.0))
                    .flex_shrink_0()
                    .text_color(theme.primary())
                    .into_any_element()
            });

            content = content.child(subview_row(
                RowSpec {
                    id: format!("dashboard-device-{}", device.mac).into(),
                    icon: Some("bluetooth.svg"),
                    title: device.name.clone(),
                    subtitle: Some(module.text(status, cx)),
                    trailing: row_trailing,
                    selected: device.is_connected,
                    enabled: true,
                    action: Some(Action::BluetoothDevice(device.mac.clone())),
                },
                duration,
                theme,
                cx,
            ));
        }
        content.into_any_element()
    };

    shell(header, err, body, theme)
}
