use crate::theme::Theme;
use gpui::{App, ClickEvent, ElementId, IntoElement, RenderOnce, Window};
use gpui_component::Sizable as _;
use gpui_component::Size;
use gpui_component::switch::Switch as ComponentSwitch;

pub type ClickListener = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    disabled: bool,
    show_icon: bool,
    on_click: Option<ClickListener>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            disabled: false,
            show_icon: true,
            on_click: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show_icon(mut self, show_icon: bool) -> Self {
        self.show_icon = show_icon;
        self
    }

    pub fn on_click<F>(mut self, listener: F) -> Self
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        self.on_click = Some(Box::new(listener));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<Theme>();
        let sw = ComponentSwitch::new(self.id)
            .with_size(Size::Large)
            .checked(self.checked)
            .color(theme.primary());
        let mut sw = gpui_component::Disableable::disabled(sw, self.disabled);

        if let Some(on_click) = self.on_click {
            sw = sw.on_change(move |_, window, app| {
                on_click(&ClickEvent::default(), window, app);
            });
        }

        sw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_switch_builder() {
        let sw = Switch::new("my-switch").checked(true).disabled(false);
        assert!(sw.checked);
        assert!(!sw.disabled);

        let sw_disabled = Switch::new("disabled-sw").checked(false).disabled(true);
        assert!(!sw_disabled.checked);
        assert!(sw_disabled.disabled);
    }
}
