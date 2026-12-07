use chrono::{Datelike, Local, NaiveDate};
use gpui::{AnyElement, ColorExt, Context, FontWeight, IntoElement, div, prelude::*, px, svg};
use ui::theme::Theme;

use super::{header_bar, header_icon_btn, shell};
use crate::island::module::dashboard::DashboardModule;
use crate::island::widgets::dashboard::DashboardAction;

pub(crate) fn render(theme: &Theme, cx: &mut Context<DashboardModule>) -> AnyElement {
    let state = cx.global::<services::AppState>();
    let (year, month) = state.calendar.get_view_date();
    let month_name = state
        .language
        .get_list("datetime.months")
        .get(month.saturating_sub(1) as usize)
        .cloned()
        .unwrap_or_else(|| month.to_string());
    let weekdays = state.language.get_list("datetime.days_short");
    let today = Local::now().date_naive();
    let first = NaiveDate::from_ymd_opt(year, month, 1);
    let offset = first
        .map(|date| date.weekday().num_days_from_monday() as i32)
        .unwrap_or(0);

    let title_btn = div()
        .id("dashboard-calendar-today")
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .on_click(cx.listener(|this, _, _, cx| {
            this.dispatch(DashboardAction::Month(0), cx);
        }))
        .child(
            svg()
                .path("calendar-days.svg")
                .size(px(16.0))
                .flex_shrink_0()
                .text_color(theme.primary()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_ellipsis()
                .child(format!("{month_name} {year}")),
        )
        .into_any_element();

    let trailing = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(header_icon_btn(
            "dashboard-calendar-prev",
            "chevron-left.svg",
            DashboardAction::Month(-1),
            false,
            theme,
            cx,
        ))
        .child(header_icon_btn(
            "dashboard-calendar-next",
            "chevron-right.svg",
            DashboardAction::Month(1),
            false,
            theme,
            cx,
        ))
        .into_any_element();

    let header = header_bar(title_btn, Some(trailing), theme, cx);

    let mut labels = div().flex().gap(px(4.0)).h(px(22.0)).flex_shrink_0();
    for label in weekdays.into_iter().take(7) {
        labels = labels.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.foreground_muted())
                .child(label),
        );
    }

    let hover_day = theme.surface_container_high().opacity(0.6);
    let mut grid = div().flex_1().min_h_0().flex().flex_col().gap(px(4.0));
    for week in 0..6 {
        let mut row = div().flex_1().min_h_0().flex().gap(px(4.0));
        for weekday in 0..7 {
            let day = week * 7 + weekday - offset + 1;
            let date = if day > 0 {
                NaiveDate::from_ymd_opt(year, month, day as u32)
            } else {
                None
            };
            let is_today = date == Some(today);
            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(36.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .text_size(px(13.0))
                            .when(is_today, |s| {
                                s.bg(theme.primary()).font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!is_today && date.is_some(), |s| {
                                s.hover_style(move |h| h.bg(hover_day))
                            })
                            .text_color(if is_today {
                                theme.on_primary()
                            } else {
                                theme.foreground()
                            })
                            .child(date.map(|d| d.day().to_string()).unwrap_or_default()),
                    ),
            );
        }
        grid = grid.child(row);
    }

    let body = div()
        .flex_1()
        .min_h_0()
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(labels)
        .child(grid)
        .into_any_element();

    shell(header, None, body, theme)
}
