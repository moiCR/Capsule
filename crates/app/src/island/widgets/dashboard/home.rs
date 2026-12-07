use super::{
    BOTTOM_PADDING, CONTENT, CONTROLS, DashboardAction as Action, FOOTER, GAP, LEFT,
    NOTIFICATIONS_EMPTY, NOTIFICATIONS_FULL, PADDING, RIGHT, SLIDER,
};
use crate::island::module::dashboard::{DashboardModule, DashboardSubView as View};
use crate::island::widgets::style;
use gpui::{AnyElement, ColorExt, Context, FontWeight, IntoElement, div, img, prelude::*, px, svg};
use std::path::PathBuf;
use ui::components::Slider;
use ui::theme::Theme;

struct Connectivity {
    id: &'static str,
    title: String,
    subtitle: String,
    icon: &'static str,
    enabled: bool,
    toggle: Action,
    detail: Option<View>,
}

fn connectivity(
    control: Connectivity,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let Connectivity {
        id,
        title,
        subtitle,
        icon,
        enabled,
        toggle,
        detail,
    } = control;
    let hover = theme.surface_container_high().opacity(0.85);
    let open = detail
        .clone()
        .map(Action::OpenSubView)
        .unwrap_or_else(|| toggle.clone());
    div()
        .id(id)
        .w_full()
        .h(px(CONTROLS))
        .flex_shrink_0()
        .rounded(px(14.0))
        .bg(style::subtle_surface(theme))
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .cursor_pointer()
        .hover_style(move |s| s.bg(hover))
        .on_click(cx.listener(move |this, _, _, cx| this.dispatch(open.clone(), cx)))
        .child(
            div()
                .id(format!("{id}-toggle"))
                .size(px(34.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(if enabled {
                    theme.primary()
                } else {
                    theme.surface_container_highest()
                })
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.dispatch(toggle.clone(), cx);
                }))
                .child(svg().path(icon).size(px(17.0)).text_color(if enabled {
                    theme.on_primary()
                } else {
                    theme.on_surface_variant()
                })),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_ellipsis()
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.foreground_muted())
                        .text_ellipsis()
                        .child(subtitle),
                ),
        )
        .when(detail.is_some(), |s| {
            s.child(
                svg()
                    .path("chevron-right.svg")
                    .size(px(14.0))
                    .flex_shrink_0()
                    .text_color(theme.foreground_muted().opacity(0.75)),
            )
        })
        .into_any_element()
}

fn slider(
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let value = module.snapshot.audio.volume.min(100);
    let fraction = value as f32 / 100.0;
    let active = if module.snapshot.audio.is_muted {
        theme.foreground_muted()
    } else {
        theme.primary()
    };
    let track_color = theme.surface_container_highest();
    let hover = style::ghost_hover(theme);
    let track = Slider::new("dashboard-volume-slider")
        .fraction(fraction)
        .height(28.0)
        .flex_1(true)
        .icon(if module.snapshot.audio.is_muted {
            "volume-x.svg"
        } else {
            "volume-2.svg"
        })
        .icon_size(17.0)
        .track_bounds(&module.volume_bounds)
        .track_color(track_color)
        .active_color(active)
        .on_mouse_down(cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
            this.start_volume(event.position.x.into(), cx);
        }))
        .on_mouse_up(cx.listener(|this, _, _, _| {
            this.finish_volume();
        }));

    div()
        .id("dashboard-sound")
        .w_full()
        .h(px(SLIDER))
        .flex_shrink_0()
        .rounded(px(14.0))
        .bg(style::subtle_surface(theme))
        .px(px(12.0))
        .py(px(8.0))
        .flex()
        .flex_col()
        .justify_between()
        .child(
            div()
                .h(px(18.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .id("dashboard-mute")
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::Mute, cx)))
                        .child(module.text("dashboard.sound", cx)),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.foreground_muted())
                        .child(format!("{value}%")),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(28.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(track)
                .child(
                    div()
                        .id("dashboard-audio-output")
                        .size(px(28.0))
                        .flex_shrink_0()
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover_style(move |s| s.bg(hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dispatch(Action::OpenSubView(View::Audio), cx)
                        }))
                        .child(
                            svg()
                                .path("chevron-right.svg")
                                .size(px(15.0))
                                .text_color(theme.on_surface_variant()),
                        ),
                ),
        )
        .into_any_element()
}

pub fn render(
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let network = &module.snapshot.network;
    let has_tray = !module.snapshot.tray.is_empty();
    let has_notifications = !module.snapshot.notifications.is_empty();
    let notif_height = if has_notifications {
        NOTIFICATIONS_FULL
    } else {
        NOTIFICATIONS_EMPTY
    };

    let wifi_status = if network.ethernet_connected {
        module.text("dashboard.connected", cx)
    } else if !network.wifi_enabled {
        module.text("dashboard.disabled", cx)
    } else if network.wifi_ssid.is_empty() {
        module.text("dashboard.disconnected", cx)
    } else {
        network.wifi_ssid.clone()
    };
    let bluetooth_status = if !network.bluetooth_enabled {
        module.text("dashboard.disabled", cx)
    } else if network.bluetooth_device_name.is_empty() {
        module.text("dashboard.disconnected", cx)
    } else {
        network.bluetooth_device_name.clone()
    };

    let controls = div()
        .w(px(LEFT))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(connectivity(
            Connectivity {
                id: "dashboard-wifi",
                title: if network.ethernet_connected {
                    module.text("quick_settings.ethernet", cx)
                } else {
                    "Wi-Fi".into()
                },
                subtitle: wifi_status,
                icon: if network.ethernet_connected {
                    "ethernet.svg"
                } else {
                    "wifi.svg"
                },
                enabled: network.ethernet_connected || network.wifi_enabled,
                toggle: Action::Wifi,
                detail: Some(View::Wifi),
            },
            theme,
            cx,
        ))
        .child(connectivity(
            Connectivity {
                id: "dashboard-bluetooth",
                title: "Bluetooth".into(),
                subtitle: bluetooth_status,
                icon: "bluetooth.svg",
                enabled: network.bluetooth_enabled,
                toggle: Action::Bluetooth,
                detail: Some(View::Bluetooth),
            },
            theme,
            cx,
        ))
        .child(connectivity(
            Connectivity {
                id: "dashboard-dnd",
                title: module.text("dashboard.dnd", cx),
                subtitle: module.text(
                    if module.snapshot.dnd {
                        "dashboard.enabled"
                    } else {
                        "dashboard.disabled"
                    },
                    cx,
                ),
                icon: "moon.svg",
                enabled: module.snapshot.dnd,
                toggle: Action::Dnd,
                detail: None,
            },
            theme,
            cx,
        ));

    let body = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .px(px(PADDING))
        .pt(px(PADDING))
        .pb(px(BOTTOM_PADDING))
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(
            div()
                .w_full()
                .h(px(CONTENT))
                .flex_shrink_0()
                .flex()
                .gap(px(GAP))
                .child(controls)
                .child(
                    div()
                        .w(px(RIGHT))
                        .h_full()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .child(super::media::render(module, theme, cx)),
                ),
        )
        .child(slider(module, theme, cx))
        .child(style::hairline(theme))
        .child(
            div()
                .w_full()
                .min_w_0()
                .max_w_full()
                .h(px(notif_height))
                .flex_shrink_0()
                .overflow_hidden()
                .child(super::notifications::render(module, theme, cx)),
        );

    let mut root = div()
        .id("dashboard-home")
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .child(super::header::render(module, theme, cx))
        .child(style::hairline(theme))
        .child(body);

    if has_tray {
        let mut tray = div()
            .id("dashboard-tray")
            .w_full()
            .h(px(FOOTER))
            .px(px(12.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .overflow_x_scroll();
        for item in &module.snapshot.tray {
            let bus = item.bus_name.clone();
            let path = item.object_path.clone();
            let icon = if let Some(path) = &item.icon_file_path {
                img(PathBuf::from(path)).size(px(18.0)).into_any_element()
            } else {
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .child(item.title.chars().next().unwrap_or('?').to_string())
                    .into_any_element()
            };
            let hover = style::ghost_hover(theme);
            tray = tray.child(
                div()
                    .id(format!(
                        "dashboard-tray-{}-{}",
                        item.bus_name, item.object_path
                    ))
                    .size(px(28.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .hover_style(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(
                            Action::OpenSubView(View::Tray {
                                bus: bus.clone(),
                                path: path.clone(),
                            }),
                            cx,
                        )
                    }))
                    .child(icon),
            );
        }
        root = root.child(style::hairline(theme)).child(tray);
    }

    root.when_some(module.navigation.error.as_ref(), |s, message| {
        s.child(
            div()
                .absolute()
                .bottom(px(
                    BOTTOM_PADDING + if has_tray { FOOTER + 1.0 } else { 0.0 }
                ))
                .left(px(PADDING))
                .right(px(PADDING))
                .child(style::error_pill(message.clone(), theme)),
        )
    })
    .into_any_element()
}
