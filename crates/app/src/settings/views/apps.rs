use std::path::PathBuf;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement, SharedString,
    Styled, Subscription, Window, div, px, svg,
};
use gpui_component::IndexPath;
use gpui_component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use services::{AppState, Application};
use ui::theme::Theme;

use super::SettingsView;
use super::common::{card, control_row, hero_header, row_divider};
use crate::settings::Settings;

fn text(key: &str, cx: &App) -> String {
    if cx.has_global::<AppState>() {
        cx.global::<AppState>().language.get(key)
    } else {
        key.to_string()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppsField {
    Terminal,
    Browser,
    Editor,
    FileManager,
}

#[derive(Clone)]
struct AppSelectItem {
    name: SharedString,
    command: String,
    icon_path: Option<PathBuf>,
    fallback_icon: &'static str,
}

impl SelectItem for AppSelectItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.command
    }

    fn display_title(&self) -> Option<AnyElement> {
        let icon_path = self.icon_path.clone()?;
        Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(gpui::img(icon_path).size(px(16.0)).rounded(px(4.0)))
                .child(div().text_ellipsis().child(self.name.clone()))
                .into_any_element(),
        )
    }

    fn render(&self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<Theme>();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(render_app_icon(
                self.icon_path.as_deref(),
                self.fallback_icon,
                theme,
            ))
            .child(div().text_ellipsis().child(self.name.clone()))
    }
}

pub struct AppsView {
    terminal_select: Entity<SelectState<SearchableVec<AppSelectItem>>>,
    browser_select: Entity<SelectState<SearchableVec<AppSelectItem>>>,
    editor_select: Entity<SelectState<SearchableVec<AppSelectItem>>>,
    file_manager_select: Entity<SelectState<SearchableVec<AppSelectItem>>>,
    _subscriptions: Vec<Subscription>,
}

fn build_app_select(
    field: AppsField,
    current_value: &str,
    apps: &[Application],
    fallback_icon: &'static str,
    window: &mut Window,
    cx: &mut Context<Settings>,
) -> (
    Entity<SelectState<SearchableVec<AppSelectItem>>>,
    Subscription,
) {
    let candidates = filter_apps_for_field(field, apps);
    let matched_cmd = find_matching_app(current_value, apps).map(app_to_command);
    let mut selected_ix = None;
    let items: Vec<AppSelectItem> = candidates
        .into_iter()
        .enumerate()
        .map(|(ix, app)| {
            let cmd = app_to_command(app);
            if current_value == cmd
                || current_value == app.name
                || matched_cmd.as_deref() == Some(cmd.as_str())
            {
                selected_ix = Some(IndexPath::new(ix));
            }
            AppSelectItem {
                name: app.name.clone().into(),
                command: cmd,
                icon_path: app.icon_path.clone(),
                fallback_icon,
            }
        })
        .collect();

    let state = cx.new(|cx| SelectState::new(SearchableVec::new(items), selected_ix, window, cx));
    let sub = cx.subscribe(
        &state,
        move |_, _, event: &SelectEvent<SearchableVec<AppSelectItem>>, cx| {
            if let SelectEvent::Confirm(Some(cmd)) = event {
                if cx.has_global::<AppState>() {
                    let c = cmd.clone();
                    let _ = cx.global::<AppState>().config.update(|cfg| match field {
                        AppsField::Terminal => cfg.defaults.terminal = c,
                        AppsField::Browser => cfg.defaults.browser = c,
                        AppsField::Editor => cfg.defaults.editor = c,
                        AppsField::FileManager => cfg.defaults.file_manager = c,
                    });
                }
                cx.notify();
            }
        },
    );
    (state, sub)
}

impl AppsView {
    pub fn new(window: &mut Window, cx: &mut Context<Settings>) -> Self {
        let config = if cx.has_global::<AppState>() {
            cx.global::<AppState>().config.get()
        } else {
            Default::default()
        };
        let empty_apps = Vec::new();
        let installed_apps = if cx.has_global::<AppState>() {
            cx.global::<AppState>().launcher.get_apps()
        } else {
            std::sync::Arc::new(empty_apps)
        };

        let (terminal_select, s1) = build_app_select(
            AppsField::Terminal,
            &config.defaults.terminal,
            &installed_apps,
            "sparkles.svg",
            window,
            cx,
        );
        let (browser_select, s2) = build_app_select(
            AppsField::Browser,
            &config.defaults.browser,
            &installed_apps,
            "sparkles.svg",
            window,
            cx,
        );
        let (editor_select, s3) = build_app_select(
            AppsField::Editor,
            &config.defaults.editor,
            &installed_apps,
            "sparkles.svg",
            window,
            cx,
        );
        let (file_manager_select, s4) = build_app_select(
            AppsField::FileManager,
            &config.defaults.file_manager,
            &installed_apps,
            "sparkles.svg",
            window,
            cx,
        );

        Self {
            terminal_select,
            browser_select,
            editor_select,
            file_manager_select,
            _subscriptions: vec![s1, s2, s3, s4],
        }
    }
}

fn app_to_command(app: &Application) -> String {
    let raw = app.exec.split_whitespace().next().unwrap_or(&app.exec);
    let bin_name = std::path::Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw);

    let desktop_stem = app.id.strip_suffix(".desktop").unwrap_or(&app.id);
    let stem_clean = desktop_stem
        .split('.')
        .next_back()
        .unwrap_or(desktop_stem)
        .to_lowercase();

    if stem_clean == "zed" || bin_name == "zed" {
        return "zed".to_string();
    }
    if stem_clean == "zen" || stem_clean == "zen-browser" || bin_name.contains("zen") {
        return "zen-browser".to_string();
    }
    if stem_clean == "kitty" || bin_name == "kitty" {
        return "kitty".to_string();
    }
    if stem_clean == "alacritty" || bin_name == "alacritty" {
        return "alacritty".to_string();
    }
    if stem_clean == "ghostty" || bin_name == "ghostty" {
        return "ghostty".to_string();
    }
    if stem_clean == "foot" || bin_name == "foot" {
        return "foot".to_string();
    }
    if stem_clean == "wezterm" || bin_name == "wezterm" {
        return "wezterm".to_string();
    }
    if stem_clean == "code" || bin_name == "code" {
        return "code".to_string();
    }
    if stem_clean == "firefox" || bin_name == "firefox" {
        return "firefox".to_string();
    }
    if stem_clean == "google-chrome" || bin_name == "google-chrome" {
        return "google-chrome".to_string();
    }
    if stem_clean == "chromium" || bin_name == "chromium" {
        return "chromium".to_string();
    }
    if stem_clean == "brave-browser" || bin_name == "brave-browser" {
        return "brave-browser".to_string();
    }
    if stem_clean == "nautilus" || bin_name == "nautilus" {
        return "nautilus".to_string();
    }
    if stem_clean == "thunar" || bin_name == "thunar" {
        return "thunar".to_string();
    }
    if stem_clean == "dolphin" || bin_name == "dolphin" {
        return "dolphin".to_string();
    }
    if stem_clean == "nemo" || bin_name == "nemo" {
        return "nemo".to_string();
    }

    bin_name.to_string()
}

fn find_matching_app<'a>(cmd: &str, apps: &'a [Application]) -> Option<&'a Application> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(app) = apps.iter().find(|a| app_to_command(a) == trimmed) {
        return Some(app);
    }
    if let Some(app) = apps.iter().find(|a| a.name.eq_ignore_ascii_case(trimmed)) {
        return Some(app);
    }
    if let Some(app) = apps.iter().find(|a| {
        a.exec
            .split_whitespace()
            .next()
            .and_then(|w| std::path::Path::new(w).file_name()?.to_str())
            .is_some_and(|f| f.eq_ignore_ascii_case(trimmed))
    }) {
        return Some(app);
    }
    apps.iter().find(|a| {
        let name = a.name.to_lowercase();
        let id = a.id.to_lowercase();
        let target = trimmed.to_lowercase();
        name == target || id.starts_with(&target)
    })
}

fn filter_apps_for_field<'a>(field: AppsField, apps: &'a [Application]) -> Vec<&'a Application> {
    let mut filtered: Vec<&'a Application> = apps
        .iter()
        .filter(|app| {
            let id = app.id.to_lowercase();
            let name = app.name.to_lowercase();
            let exec = app.exec.to_lowercase();
            let generic_name = app.generic_name.as_deref().unwrap_or("").to_lowercase();
            let comment = app.comment.as_deref().unwrap_or("").to_lowercase();

            match field {
                AppsField::Terminal => {
                    generic_name.contains("terminal")
                        || name.contains("terminal")
                        || name.contains("kitty")
                        || name.contains("alacritty")
                        || name.contains("ghostty")
                        || name.contains("foot")
                        || name.contains("wezterm")
                        || name.contains("konsole")
                        || id.contains("terminal")
                        || id.contains("kitty")
                        || id.contains("alacritty")
                        || id.contains("ghostty")
                        || id.contains("foot")
                        || id.contains("wezterm")
                        || exec.contains("kitty")
                        || exec.contains("alacritty")
                        || exec.contains("ghostty")
                }
                AppsField::Browser => {
                    generic_name.contains("browser")
                        || generic_name.contains("navegador")
                        || name.contains("browser")
                        || name.contains("navegador")
                        || name.contains("firefox")
                        || name.contains("zen")
                        || name.contains("chrome")
                        || name.contains("chromium")
                        || name.contains("brave")
                        || name.contains("opera")
                        || id.contains("browser")
                        || id.contains("firefox")
                        || id.contains("zen")
                        || id.contains("chrome")
                        || id.contains("brave")
                        || exec.contains("firefox")
                        || exec.contains("zen")
                        || exec.contains("brave")
                        || exec.contains("chrome")
                }
                AppsField::Editor => {
                    generic_name.contains("editor")
                        || generic_name.contains("ide")
                        || comment.contains("editor")
                        || name.contains("editor")
                        || name.contains("zed")
                        || name.contains("code")
                        || name.contains("vim")
                        || name.contains("nvim")
                        || name.contains("neovim")
                        || name.contains("helix")
                        || name.contains("sublime")
                        || name.contains("micro")
                        || id.contains("editor")
                        || id.contains("zed")
                        || id.contains("code")
                        || id.contains("vim")
                        || id.contains("micro")
                        || exec.contains("zed")
                        || exec.contains("code")
                        || exec.contains("vim")
                        || exec.contains("nvim")
                        || exec.contains("micro")
                }
                AppsField::FileManager => {
                    generic_name.contains("file")
                        || generic_name.contains("archivos")
                        || generic_name.contains("manager")
                        || generic_name.contains("gestor")
                        || name.contains("file")
                        || name.contains("archivo")
                        || name.contains("thunar")
                        || name.contains("nautilus")
                        || name.contains("dolphin")
                        || name.contains("nemo")
                        || name.contains("pcmanfm")
                        || name.contains("yazi")
                        || name.contains("ranger")
                        || id.contains("file")
                        || id.contains("thunar")
                        || id.contains("nautilus")
                        || id.contains("dolphin")
                        || id.contains("nemo")
                        || exec.contains("thunar")
                        || exec.contains("nautilus")
                        || exec.contains("dolphin")
                        || exec.contains("nemo")
                        || exec.contains("pcmanfm")
                }
            }
        })
        .collect();

    filtered.sort_by(|a, b| a.name.cmp(&b.name));
    filtered.dedup_by(|a, b| a.name == b.name);
    filtered
}

fn render_app_icon(
    icon_path: Option<&std::path::Path>,
    fallback_svg: &'static str,
    theme: &Theme,
) -> AnyElement {
    if let Some(path) = icon_path {
        gpui::img(path.to_path_buf())
            .size(px(18.0))
            .rounded(px(4.0))
            .into_any_element()
    } else {
        svg()
            .path(fallback_svg)
            .size(px(16.0))
            .text_color(theme.accent())
            .into_any_element()
    }
}

fn render_app_select(
    state: &Entity<SelectState<SearchableVec<AppSelectItem>>>,
    placeholder: String,
) -> AnyElement {
    Select::new(state)
        .placeholder(placeholder)
        .w(px(220.0))
        .menu_width(px(220.0))
        .into_any_element()
}

impl SettingsView for AppsView {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn render(&mut self, _window: &mut Window, cx: &mut Context<Settings>) -> AnyElement {
        let theme = cx.global::<Theme>().clone();
        let placeholder = text("settings.select_app", cx);

        let term_select = render_app_select(&self.terminal_select, placeholder.clone());
        let browser_select = render_app_select(&self.browser_select, placeholder.clone());
        let editor_select = render_app_select(&self.editor_select, placeholder.clone());
        let file_manager_select = render_app_select(&self.file_manager_select, placeholder);

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full()
            .min_w_0()
            .child(hero_header(
                "grid-dots.svg",
                &text("settings.apps_header_title", cx),
                &text("settings.apps_header_subtitle", cx),
                &theme,
            ))
            .child(
                card(&theme)
                    .child(control_row(
                        &text("settings.terminal_title", cx),
                        Some(&text("settings.terminal_subtitle", cx)),
                        term_select,
                        &theme,
                    ))
                    .child(row_divider(&theme))
                    .child(control_row(
                        &text("settings.browser_title", cx),
                        Some(&text("settings.browser_subtitle", cx)),
                        browser_select,
                        &theme,
                    ))
                    .child(row_divider(&theme))
                    .child(control_row(
                        &text("settings.editor_title", cx),
                        Some(&text("settings.editor_subtitle", cx)),
                        editor_select,
                        &theme,
                    ))
                    .child(row_divider(&theme))
                    .child(control_row(
                        &text("settings.file_manager_title", cx),
                        Some(&text("settings.file_manager_subtitle", cx)),
                        file_manager_select,
                        &theme,
                    )),
            )
            .into_any_element()
    }
}
