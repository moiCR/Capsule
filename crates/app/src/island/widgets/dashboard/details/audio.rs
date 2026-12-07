use super::super::DashboardAction as Action;
use super::{
    RowSpec, empty_state, header_bar, header_icon_btn, header_title, list, shell, subview_row,
};
use crate::island::module::dashboard::DashboardModule;
use gpui::{AnyElement, Context, IntoElement, div, prelude::*, px, svg};
use ui::theme::Theme;

pub(super) fn audio(
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let status = &module.snapshot.audio;
    let duration = module.snapshot.duration;
    let mute_icon = if status.is_muted {
        "volume-x.svg"
    } else {
        "volume-2.svg"
    };

    let trailing = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme.foreground_muted())
                .child(format!("{}%", status.volume)),
        )
        .child(header_icon_btn(
            "dashboard-audio-mute",
            mute_icon,
            Action::Mute,
            status.is_muted,
            theme,
            cx,
        ))
        .into_any_element();

    let header = header_bar(
        header_title(
            "volume-2.svg",
            module.text("dashboard_new.audio_output", cx),
            theme,
        ),
        Some(trailing),
        theme,
        cx,
    );

    let body = if status.audio_sinks.is_empty() {
        empty_state(
            "volume-x.svg",
            module.text("dashboard_new.no_outputs", cx),
            theme,
        )
    } else {
        let mut content = list("dashboard-audio-list");
        for sink in &status.audio_sinks {
            let desc_lower = sink.description.to_lowercase();
            let name_lower = sink.name.to_lowercase();
            let icon = if desc_lower.contains("headphone")
                || desc_lower.contains("auricular")
                || desc_lower.contains("headset")
                || name_lower.contains("headphone")
            {
                "headphones.svg"
            } else if desc_lower.contains("hdmi")
                || desc_lower.contains("displayport")
                || desc_lower.contains("monitor")
                || desc_lower.contains("tv")
            {
                "monitor.svg"
            } else {
                "volume-2.svg"
            };
            let is_selected = sink.is_default;
            let row_trailing = is_selected.then(|| {
                svg()
                    .path("check.svg")
                    .size(px(15.0))
                    .flex_shrink_0()
                    .text_color(theme.primary())
                    .into_any_element()
            });

            content = content.child(subview_row(
                RowSpec {
                    id: format!("dashboard-sink-{}", sink.name).into(),
                    icon: Some(icon),
                    title: sink.description.clone(),
                    subtitle: Some(sink.name.clone()),
                    trailing: row_trailing,
                    selected: is_selected,
                    enabled: true,
                    action: Some(Action::Sink(sink.name.clone())),
                },
                duration,
                theme,
                cx,
            ));
        }
        content.into_any_element()
    };

    shell(header, module.navigation.error.clone(), body, theme)
}
