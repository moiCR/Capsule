use gpui::{
    AnyView, Context, IntoElement, ParentElement, Render, Styled, Subscription, Task, Window, div,
    prelude::*,
};

use crate::island::{animator::Animator, module::CapsuleModuleManager};

pub(crate) mod animator;
pub(crate) mod ipc_handler;
pub(crate) mod module;
pub(crate) mod orbit;
pub(crate) mod widgets;
mod window_state;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CapsuleLocation {
    TOP,
    BOTTOM,
}

struct OutgoingContent {
    view: AnyView,
    size: gpui::Size<gpui::Pixels>,
    opacity: f32,
}

pub struct Capsule {
    location: CapsuleLocation,
    window_state: window_state::WindowState,
    module_manager: CapsuleModuleManager,
    animator: Animator,
    outgoing_content: Option<OutgoingContent>,
    orbit: gpui::Entity<orbit::Orbit>,
    animation_frame_pending: bool,
    _subscriptions: Vec<Subscription>,
    _ipc_task: Task<()>,
    _config_task: Task<()>,
}

pub type Island = Capsule;
pub type IslandLocation = CapsuleLocation;
pub type IslandModuleManager = CapsuleModuleManager;

impl Capsule {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let module_manager = CapsuleModuleManager::new(window, cx);
        Self::with_module_manager(module_manager, window, cx)
    }
}

impl Render for Capsule {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = self.animator.size();
        let start = self.animator.start();
        let target = self.animator.target();
        let morph_ratio = self.animator.morph_ratio();
        let animating_size = self.animator.is_size_animating();
        let expanding = self.animator.is_expanding();
        let outgoing_opacity = self.animator.outgoing_opacity();
        let outgoing_blur = self.animator.outgoing_blur();
        let incoming_opacity = if self.outgoing_content.is_some() {
            self.animator.incoming_opacity()
        } else {
            1.0
        };
        let incoming_blur = if self.outgoing_content.is_some() {
            self.animator.incoming_blur()
        } else {
            0.0
        };
        let slide = self.animator.content_slide_offset();
        let theme = cx.global::<ui::theme::Theme>().clone();
        let concave = self.window_state.style == services::CapsuleStyle::Concave;
        let bottom = matches!(self.location, CapsuleLocation::BOTTOM);
        let effective_radius = |s: gpui::Size<gpui::Pixels>| {
            self.window_state
                .radius
                .max(0.0)
                .min(f32::from(s.width) * 0.5)
                .min(f32::from(s.height) * 0.5)
        };
        let viewport = window.viewport_size();
        let draw_size = gpui::size(
            gpui::px(f32::from(size.width).round().max(1.0)),
            gpui::px(f32::from(size.height).round().max(1.0)),
        );
        let start_r = effective_radius(start);
        let target_r = effective_radius(target);
        let current_r = (start_r + (target_r - start_r) * morph_ratio)
            .min(f32::from(draw_size.width) * 0.5)
            .min(f32::from(draw_size.height) * 0.5)
            .max(0.0);
        let (radius, _) = widgets::style::concave_radii(draw_size, self.window_state.radius);
        let y_offset = if concave || self.window_state.margin <= 0.0 {
            gpui::px(0.0)
        } else {
            self.animator.y_offset()
        };
        let effective_margin = gpui::px(
            f32::from((gpui::px(self.window_state.margin) + y_offset).max(gpui::px(0.0))).round(),
        );
        let viewport_w = f32::from(viewport.width);
        let capsule_x = ((viewport_w - f32::from(draw_size.width)) * 0.5).floor();
        let content_size = if animating_size { target } else { draw_size };
        let content_x =
            ((viewport_w - f32::from(content_size.width).round()) * 0.5).floor() - capsule_x;
        let content_element = div()
            .id("capsule-module-content")
            .when(animating_size, |s| {
                s.absolute()
                    .left(gpui::px(content_x))
                    .when(expanding, |s| {
                        s.when(bottom, |s| s.bottom(slide))
                            .when(!bottom, |s| s.top(slide))
                    })
                    .when(!expanding, |s| {
                        s.when(bottom, |s| s.bottom(gpui::px(0.0)))
                            .when(!bottom, |s| s.top(gpui::px(0.0)))
                    })
            })
            .when(!animating_size, |s| {
                s.relative().top(gpui::px(0.0)).left(gpui::px(0.0))
            })
            .w(content_size.width)
            .h(content_size.height)
            .occlude()
            .on_drop(cx.listener(Self::drop_on_shelf))
            .on_drop(cx.listener(Self::drop_shelf_file))
            .opacity(incoming_opacity)
            .when(incoming_blur >= 1.2 && incoming_opacity > 0.005, |s| {
                s.blur(gpui::px(incoming_blur))
            })
            .child(self.module_manager.current());
        let container = div()
            .id("capsule-drop-target")
            .relative()
            .on_drop(cx.listener(Self::drop_on_shelf))
            .on_drop(cx.listener(Self::drop_shelf_file))
            .on_drag_move::<widgets::shelf::DraggedFile>(cx.listener(
                |capsule, event: &gpui::DragMoveEvent<widgets::shelf::DraggedFile>, _, cx| {
                    capsule
                        .set_shelf_drop_hovered(event.bounds.contains(&event.event.position), cx);
                },
            ))
            .on_drag_move::<gpui::ExternalPaths>(cx.listener(
                |capsule, event: &gpui::DragMoveEvent<gpui::ExternalPaths>, _, cx| {
                    capsule
                        .set_shelf_drop_hovered(event.bounds.contains(&event.event.position), cx);
                },
            ))
            .on_mouse_exit(cx.listener(|capsule, _, _, cx| {
                capsule.set_shelf_drop_hovered(false, cx);
            }))
            .w(draw_size.width)
            .h(draw_size.height)
            .flex_shrink_0()
            .overflow_hidden()
            .when(!concave, |s| {
                s.rounded(gpui::px(current_r))
                    .bg(widgets::style::background(&theme))
            })
            .when(concave, |s| {
                s.when(bottom, |s| {
                    s.rounded_tl(gpui::px(radius)).rounded_tr(gpui::px(radius))
                })
                .when(!bottom, |s| {
                    s.rounded_bl(gpui::px(radius)).rounded_br(gpui::px(radius))
                })
            })
            .font_family(theme.font_family())
            .text_color(theme.foreground())
            .when_some(
                self.outgoing_content
                    .as_ref()
                    .filter(|_| outgoing_opacity > 0.005),
                |s, outgoing| {
                    let compact_outgoing = outgoing.size.height <= target.height;
                    let outgoing_x = ((viewport_w - f32::from(outgoing.size.width).round()) * 0.5)
                        .floor()
                        - capsule_x;
                    let compact_offset = gpui::px(
                        ((f32::from(draw_size.height) - f32::from(outgoing.size.height)) * 0.5)
                            .clamp(0.0, 12.0)
                            .round(),
                    );
                    let pull = gpui::px(((1.0 - outgoing_opacity) * 14.0).round());
                    s.child(
                        div()
                            .id("capsule-outgoing-content")
                            .absolute()
                            .left(gpui::px(outgoing_x))
                            .when(compact_outgoing, |s| {
                                s.when(bottom, |s| s.bottom(compact_offset))
                                    .when(!bottom, |s| s.top(compact_offset))
                            })
                            .when(!compact_outgoing, |s| {
                                s.when(bottom, |s| s.bottom(-pull))
                                    .when(!bottom, |s| s.top(-pull))
                            })
                            .w(outgoing.size.width)
                            .h(outgoing.size.height)
                            .opacity(outgoing.opacity * outgoing_opacity)
                            .when(outgoing_blur >= 1.2, |s| s.blur(gpui::px(outgoing_blur)))
                            .capture_any_mouse_down(|_, _, cx| cx.stop_propagation())
                            .capture_any_mouse_up(|_, _, cx| {
                                if !cx.has_active_drag() {
                                    cx.stop_propagation();
                                }
                            })
                            .child(outgoing.view.clone()),
                    )
                },
            )
            .child(content_element);
        let container = div()
            .absolute()
            .left(gpui::px(capsule_x))
            .when(bottom, |s| s.bottom(effective_margin))
            .when(!bottom, |s| s.top(effective_margin))
            .w(draw_size.width)
            .h(draw_size.height)
            .flex_shrink_0()
            .when(concave, |s| {
                s.child(widgets::style::concave_background(
                    draw_size,
                    self.window_state.radius,
                    bottom,
                    widgets::style::background(&theme),
                ))
            })
            .child(container)
            .child(
                self.orbit
                    .read(cx)
                    .presentation(
                        viewport,
                        window_state::visible_bounds(
                            viewport,
                            draw_size,
                            effective_margin,
                            &self.location,
                        ),
                        gpui::px(cx.global::<services::AppState>().config.get().ui.gap),
                        self.location,
                    )
                    .render(&theme, cx),
            );
        div()
            .track_focus(&self.orbit.read(cx).focus_handle)
            .on_key_down(cx.listener(|capsule, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "f4" && event.keystroke.modifiers.alt {
                    capsule.handle_module_event(&module::CapsuleModuleEvent::Close, cx);
                    cx.stop_propagation();
                    return;
                }
                if event.keystroke.key == "escape" && capsule.orbit.read(cx).expanded() {
                    capsule.close_expanded_orb(cx);
                    cx.stop_propagation();
                }
            }))
            .relative()
            .size_full()
            .child(container)
    }
}
