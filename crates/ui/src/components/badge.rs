use crate::theme::Theme;
use gpui::{
    App, ColorExt, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, px, svg,
};
use gpui_component::{Sizable, Size, tag::Tag};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeVariant {
    #[default]
    Neutral,
    Accent,
    Danger,
    Success,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeSize {
    Sm,
    #[default]
    Md,
}

impl BadgeSize {
    pub fn height(&self) -> f32 {
        match self {
            BadgeSize::Sm => 18.0,
            BadgeSize::Md => 22.0,
        }
    }

    pub fn text_size(&self) -> f32 {
        match self {
            BadgeSize::Sm => 10.0,
            BadgeSize::Md => 11.0,
        }
    }

    pub fn icon_size(&self) -> f32 {
        match self {
            BadgeSize::Sm => 10.0,
            BadgeSize::Md => 12.0,
        }
    }

    pub fn padding_x(&self) -> f32 {
        match self {
            BadgeSize::Sm => 6.0,
            BadgeSize::Md => 8.0,
        }
    }
}

#[derive(IntoElement)]
pub struct Badge {
    id: Option<ElementId>,
    content: Option<SharedString>,
    icon: Option<SharedString>,
    variant: BadgeVariant,
    size: BadgeSize,
    circle: bool,
}

impl Badge {
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            content: Some(content.into()),
            icon: None,
            variant: BadgeVariant::Neutral,
            size: BadgeSize::Md,
            circle: false,
        }
    }

    pub fn icon_only(icon: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            content: None,
            icon: Some(icon.into()),
            variant: BadgeVariant::Neutral,
            size: BadgeSize::Md,
            circle: true,
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    pub fn circle(mut self, circle: bool) -> Self {
        self.circle = circle;
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<Theme>();
        let h = self.size.height();
        let font_size = self.size.text_size();
        let icon_sz = self.size.icon_size();

        let (bg, text_col, border_col) = match self.variant {
            BadgeVariant::Neutral => (
                theme.surface_container_high(),
                theme.foreground_muted(),
                theme.outline_variant(),
            ),
            BadgeVariant::Accent => (theme.primary(), theme.on_primary(), theme.primary()),
            BadgeVariant::Danger => (
                theme.red().opacity(0.18),
                theme.red(),
                theme.red().opacity(0.3),
            ),
            BadgeVariant::Success => (
                theme.green().opacity(0.18),
                theme.green(),
                theme.green().opacity(0.3),
            ),
        };

        let gc_size = match self.size {
            BadgeSize::Sm => Size::Small,
            BadgeSize::Md => Size::Medium,
        };

        let mut tag = Tag::custom(bg, text_col, border_col)
            .with_size(gc_size)
            .rounded_full()
            .h(px(h))
            .min_w(px(h))
            .justify_center()
            .gap(px(4.0))
            .py_0()
            .text_size(px(font_size))
            .font_family(theme.font_family())
            .font_weight(gpui::FontWeight::MEDIUM)
            .flex_shrink_0();

        tag = if self.circle {
            tag.px_0()
        } else {
            tag.px(px(self.size.padding_x()))
        };

        if let Some(icon) = self.icon {
            tag = tag.child(svg().path(icon).size(px(icon_sz)).text_color(text_col));
        }

        if let Some(content) = self.content {
            tag = tag.child(content);
        }

        if let Some(id) = self.id {
            gpui::div().id(id).child(tag).into_any_element()
        } else {
            tag.into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_sizing() {
        assert_eq!(BadgeSize::Sm.height(), 18.0);
        assert_eq!(BadgeSize::Md.height(), 22.0);
    }
}
