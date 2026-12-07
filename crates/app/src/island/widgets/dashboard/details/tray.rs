use super::super::DashboardAction as Action;
use super::{
    RowSpec, divider, empty_state, header_bar, header_icon_btn, header_title, list, shell,
    subview_row,
};
use crate::island::module::dashboard::DashboardModule;
use gpui::{AnyElement, Context, IntoElement, div, prelude::*, px};
use ui::theme::Theme;

pub(super) fn tray(
    bus: &str,
    object_path: &str,
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    let item = module
        .snapshot
        .tray
        .iter()
        .find(|item| item.bus_name == bus && item.object_path == object_path);

    let title = item
        .map(|it| it.title.clone())
        .unwrap_or_else(|| module.text("dashboard_new.tray", cx));

    let trailing = item.map(|_| {
        header_icon_btn(
            "dashboard-tray-open",
            "chevron-right.svg",
            Action::TrayActivate {
                bus: bus.to_string(),
                path: object_path.to_string(),
            },
            false,
            theme,
            cx,
        )
    });

    let header = header_bar(
        header_title("sparkles.svg", title, theme),
        trailing,
        theme,
        cx,
    );

    let body = match item {
        None => empty_state(
            "sparkles.svg",
            module.text("dashboard_new.tray_gone", cx),
            theme,
        ),
        Some(item) if item.menu_items.is_empty() => empty_state(
            "sparkles.svg",
            module.text("dashboard_new.no_menu", cx),
            theme,
        ),
        Some(item) => {
            let mut content = list("dashboard-tray-menu");
            if let Some(path) = &item.menu_path {
                for entry in &item.menu_items {
                    content = content.child(menu_entry(entry, bus, path, module, theme, cx));
                }
            }
            content.into_any_element()
        }
    };

    shell(header, module.navigation.error.clone(), body, theme)
}

fn menu_entry(
    entry: &services::tray::dbus_menu::DBusMenuItem,
    bus: &str,
    path: &str,
    module: &DashboardModule,
    theme: &Theme,
    cx: &mut Context<DashboardModule>,
) -> AnyElement {
    if !entry.visible {
        return div().into_any_element();
    }
    if entry.is_separator {
        return div().py(px(4.0)).child(divider(theme)).into_any_element();
    }

    let action = entry
        .enabled
        .then(|| Action::TrayMenu(bus.to_string(), path.to_string(), entry.id));

    let row = subview_row(
        RowSpec {
            id: format!("dashboard-tray-menu-{bus}-{path}-{}", entry.id).into(),
            icon: None,
            title: entry.label.replace('_', ""),
            subtitle: None,
            trailing: None,
            selected: false,
            enabled: entry.enabled,
            action,
        },
        module.snapshot.duration,
        theme,
        cx,
    );

    if entry.children.is_empty() {
        return row;
    }

    let mut group = div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(row);
    for child in &entry.children {
        group = group.child(
            div()
                .pl(px(16.0))
                .child(menu_entry(child, bus, path, module, theme, cx)),
        );
    }
    group.into_any_element()
}
