use super::{
    BADGE_OVERHANG, ORB_SIZE, OrbitId, OrbitVisual, POWER_PANEL_HEIGHT, Snapshot,
    USAGE_PANEL_HEIGHT, USAGE_PANEL_WIDTH, animator::Animator,
};
use crate::island::CapsuleLocation;
use gpui::{Bounds, Pixels, Size, point, px};
use services::RecordStatus;
use std::time::{Duration, Instant};

pub(super) struct OrbExpanded {
    pub open: bool,
    animator: crate::island::animator::Animator,
    height: f32,
}

impl OrbExpanded {
    fn new(height: f32) -> Self {
        Self {
            open: false,
            height,
            animator: crate::island::animator::Animator::new(
                gpui::size(px(ORB_SIZE), px(ORB_SIZE)),
                Duration::ZERO,
            ),
        }
    }

    fn set_open(&mut self, open: bool, duration: Duration, now: Instant) {
        self.set_open_with_delay(open, duration, Duration::ZERO, now);
    }

    fn set_open_with_delay(
        &mut self,
        open: bool,
        duration: Duration,
        delay: Duration,
        now: Instant,
    ) {
        self.open = open;
        self.animator.set_duration(duration);
        self.animator.transition_to_with_delay(
            if open {
                gpui::size(px(USAGE_PANEL_WIDTH), px(self.height))
            } else {
                gpui::size(px(ORB_SIZE), px(ORB_SIZE))
            },
            delay,
            now,
        );
        if open {
            self.animator.reveal_content(now);
        }
    }

    fn set_animation(&mut self, animation: services::CapsuleAnimation) {
        self.animator.set_animation(animation);
    }

    fn set_bounciness(&mut self, bounciness: f32) {
        self.animator.set_spring_bounciness(bounciness);
    }

    fn set_squash_stretch(&mut self, squash_stretch: bool) {
        self.animator.set_squash_stretch(squash_stretch);
    }

    fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.animator.set_reduced_motion(reduced_motion);
    }

    #[allow(dead_code)]
    pub(super) fn extra_width(&self) -> Pixels {
        self.animator.size().width - px(ORB_SIZE)
    }

    pub(super) fn content_opacity(&self) -> f32 {
        let size = self.animator.size();
        let ratio =
            ((f32::from(size.height) - ORB_SIZE) / (self.height - ORB_SIZE)).clamp(0.0, 1.0);
        let delayed = ((ratio - 0.22) / 0.78).clamp(0.0, 1.0);
        delayed * self.animator.content_progress()
    }

    fn bounds(
        &self,
        orb: Bounds<Pixels>,
        viewport: Size<Pixels>,
        left: bool,
        bottom: bool,
    ) -> Bounds<Pixels> {
        let available_width = if left {
            orb.right()
        } else {
            viewport.width - orb.origin.x
        };
        let available_height = if bottom {
            orb.bottom()
        } else {
            viewport.height - orb.origin.y
        };
        let animated = self.animator.size();
        let size = gpui::size(
            animated.width.min(available_width),
            animated.height.min(available_height),
        );
        Bounds {
            origin: point(
                if left {
                    orb.right() - size.width
                } else {
                    orb.origin.x
                },
                if bottom {
                    orb.bottom() - size.height
                } else {
                    orb.origin.y
                },
            ),
            size,
        }
    }
}

pub(super) struct State {
    pub snapshot: Snapshot,
    power: Animator,
    usage: Animator,
    shelf: Animator,
    recording: Animator,
    pub expanded: OrbExpanded,
    pub power_expanded: OrbExpanded,
    orbits: services::config::ui_config::OrbitConfig,
    absorbed: bool,
    stagger: bool,
    reduced_motion: bool,
}

impl State {
    pub fn new() -> Self {
        let now = Instant::now();
        let mut power = Animator::new();
        let mut usage = Animator::new();
        power.transition_with_delay(true, Duration::ZERO, Duration::ZERO, now);
        usage.transition_with_delay(true, Duration::ZERO, Duration::ZERO, now);
        Self {
            snapshot: Snapshot::default(),
            power,
            usage,
            shelf: Animator::new(),
            recording: Animator::new(),
            expanded: OrbExpanded::new(USAGE_PANEL_HEIGHT),
            power_expanded: OrbExpanded::new(POWER_PANEL_HEIGHT),
            orbits: services::config::ui_config::OrbitConfig::default(),
            absorbed: false,
            stagger: true,
            reduced_motion: false,
        }
    }

    fn effective_duration(&self, duration: Duration) -> Duration {
        if self.reduced_motion {
            Duration::ZERO
        } else {
            duration
        }
    }

    pub fn update(&mut self, state: Snapshot, duration: Duration, now: Instant) -> bool {
        if self.snapshot == state {
            return false;
        }
        let duration = self.effective_duration(duration);
        let changed = self.snapshot.shelf_count != state.shelf_count
            || self.snapshot.record_status != state.record_status
            || self.expanded.open;
        let shelf_target = !self.absorbed && self.orbits.shelf && state.shelf_count > 0;
        let record_target =
            !self.absorbed && self.orbits.record && state.record_status != RecordStatus::Stopped;
        self.snapshot = state;
        let shelf_duration = if shelf_target {
            duration
        } else {
            duration.mul_f32(0.75)
        };
        let record_duration = if record_target {
            duration
        } else {
            duration.mul_f32(0.75)
        };
        self.shelf
            .transition_with_delay(shelf_target, shelf_duration, Duration::ZERO, now);
        self.recording
            .transition_with_delay(record_target, record_duration, Duration::ZERO, now);
        changed
    }

    pub fn set_animation(&mut self, animation: services::CapsuleAnimation) {
        self.power.set_animation(animation);
        self.usage.set_animation(animation);
        self.shelf.set_animation(animation);
        self.recording.set_animation(animation);
        self.expanded.set_animation(animation);
        self.power_expanded.set_animation(animation);
    }

    pub fn set_bounciness(&mut self, bounciness: f32) {
        self.power.set_bounciness(bounciness);
        self.usage.set_bounciness(bounciness);
        self.shelf.set_bounciness(bounciness);
        self.recording.set_bounciness(bounciness);
        self.expanded.set_bounciness(bounciness);
        self.power_expanded.set_bounciness(bounciness);
    }

    pub fn set_motion_options(
        &mut self,
        stagger: bool,
        squash_stretch: bool,
        reduced_motion: bool,
    ) {
        self.stagger = stagger;
        self.reduced_motion = reduced_motion;
        self.expanded.set_squash_stretch(squash_stretch);
        self.power_expanded.set_squash_stretch(squash_stretch);
        self.expanded.set_reduced_motion(reduced_motion);
        self.power_expanded.set_reduced_motion(reduced_motion);
    }

    fn sync_visibility(&mut self, duration: Duration, emerge_delay: Duration, now: Instant) {
        let power_target = !self.absorbed && self.orbits.power;
        let usage_target = !self.absorbed && self.orbits.usage;
        let shelf_target = !self.absorbed && self.orbits.shelf && self.snapshot.shelf_count > 0;
        let record_target = !self.absorbed
            && self.orbits.record
            && self.snapshot.record_status != RecordStatus::Stopped;
        let retract_duration = duration.mul_f32(0.75);
        let outer_delay = if self.stagger && !duration.is_zero() {
            emerge_delay + Duration::from_millis(30)
        } else {
            emerge_delay
        };
        let step = |animator: &mut Animator, target: bool, delay: Duration| {
            let (d, del) = if target {
                (duration, delay)
            } else {
                (retract_duration, Duration::ZERO)
            };
            animator.transition_with_delay(target, d, del, now);
        };
        step(&mut self.power, power_target, emerge_delay);
        step(&mut self.usage, usage_target, emerge_delay);
        step(&mut self.shelf, shelf_target, outer_delay);
        step(&mut self.recording, record_target, outer_delay);
    }

    pub fn set_absorbed(&mut self, absorbed: bool, duration: Duration, now: Instant) -> bool {
        if self.absorbed == absorbed {
            return false;
        }
        self.absorbed = absorbed;
        let duration = self.effective_duration(duration);
        if absorbed {
            self.close(duration, now);
        }
        let emerge_delay = if !absorbed && !duration.is_zero() {
            (duration / 2).min(Duration::from_millis(110))
        } else {
            Duration::ZERO
        };
        self.sync_visibility(duration, emerge_delay, now);
        true
    }

    pub fn configure(
        &mut self,
        orbits: services::config::ui_config::OrbitConfig,
        duration: Duration,
        now: Instant,
    ) {
        let duration = self.effective_duration(duration);
        self.orbits = orbits;
        if !orbits.usage && self.expanded.open {
            self.expanded.set_open(false, duration, now);
        }
        if !orbits.power && self.power_expanded.open {
            self.power_expanded.set_open(false, duration, now);
        }
        self.sync_visibility(duration, Duration::ZERO, now);
    }

    pub fn toggle_usage(&mut self, duration: Duration, now: Instant) {
        if !self.orbits.usage {
            return;
        }
        let duration = self.effective_duration(duration);
        if self.power_expanded.open {
            self.power_expanded.set_open(false, duration, now);
        }
        self.expanded.set_open(!self.expanded.open, duration, now);
    }

    pub fn toggle_power(&mut self, duration: Duration, now: Instant) {
        if !self.orbits.power {
            return;
        }
        let duration = self.effective_duration(duration);
        if self.expanded.open {
            self.expanded.set_open(false, duration, now);
        }
        self.power_expanded
            .set_open(!self.power_expanded.open, duration, now);
    }

    pub fn preview_transition(&mut self, open: bool, duration: Duration, now: Instant) {
        let duration = self.effective_duration(duration);
        self.expanded
            .set_open_with_delay(open && self.orbits.usage, duration, Duration::ZERO, now);
        self.power_expanded.set_open_with_delay(
            open && self.orbits.power,
            duration,
            Duration::ZERO,
            now,
        );
    }

    pub fn close(&mut self, duration: Duration, now: Instant) {
        let duration = self.effective_duration(duration);
        if self.expanded.open {
            self.expanded.set_open(false, duration, now);
        }
        if self.power_expanded.open {
            self.power_expanded.set_open(false, duration, now);
        }
    }

    pub fn advance(&mut self, now: Instant) -> bool {
        let power = self.power.advance(now);
        let usage = self.usage.advance(now);
        let shelf = self.shelf.advance(now);
        let recording = self.recording.advance(now);
        let usage_expanded = self.expanded.animator.advance(now);
        let power_expanded = self.power_expanded.animator.advance(now);
        power || usage || shelf || recording || usage_expanded || power_expanded
    }

    pub fn animating(&self) -> bool {
        self.power.animating()
            || self.usage.animating()
            || self.shelf.animating()
            || self.recording.animating()
            || self.expanded.animator.animating()
            || self.power_expanded.animator.animating()
    }

    pub fn layout_gaps(&self, gap: Pixels) -> (Pixels, Pixels) {
        let base_gap = gap.max(px(12.0));

        let shelf_active = self.orbits.shelf
            && (self.snapshot.shelf_count > 0 || self.shelf.animating())
            && self.shelf.progress() > 0.005;
        let left_gap = if shelf_active {
            let power_width = if self.orbits.power {
                self.power_expanded.animator.size().width
            } else {
                px(0.0)
            };
            base_gap * 3.0 + power_width + px(ORB_SIZE)
        } else if self.orbits.power {
            base_gap * 2.0 + self.power_expanded.animator.size().width
        } else {
            base_gap
        };

        let record_active = self.orbits.record
            && (self.snapshot.record_status != RecordStatus::Stopped || self.recording.animating())
            && self.recording.progress() > 0.005;
        let right_gap = if record_active {
            let usage_width = if self.orbits.usage {
                self.expanded.animator.size().width
            } else {
                px(0.0)
            };
            base_gap * 3.0 + usage_width + px(ORB_SIZE)
        } else if self.orbits.usage {
            base_gap * 2.0 + self.expanded.animator.size().width
        } else {
            base_gap
        };

        (left_gap, right_gap)
    }

    pub fn layout(
        &self,
        viewport: Size<Pixels>,
        capsule: Bounds<Pixels>,
        gap: Pixels,
        location: CapsuleLocation,
    ) -> impl Iterator<Item = OrbitVisual> {
        let gap = gap.max(px(12.0));
        let bottom = location == CapsuleLocation::BOTTOM;
        let y = if bottom {
            capsule.bottom() - px(ORB_SIZE + 7.0)
        } else {
            capsule.origin.y + px(7.0)
        };
        let travel = px(ORB_SIZE) + gap;
        let power_p = self.power.progress();
        let usage_p = self.usage.progress();
        let power_anchor = capsule.origin.x;
        let power_x = power_anchor - travel * power_p.max(0.0);
        let power_left = power_x + px(ORB_SIZE) - self.power_expanded.animator.size().width;
        let usage_anchor = capsule.right();
        let usage_x = (usage_anchor - px(ORB_SIZE)) + travel * usage_p.max(0.0);
        let usage_right = usage_x + self.expanded.animator.size().width;
        let shelf_anchor = if self.orbits.power && power_p > 0.005 {
            power_left
        } else {
            capsule.origin.x
        };
        let record_anchor = if self.orbits.usage && usage_p > 0.005 {
            usage_right
        } else {
            capsule.right()
        };
        let center_y = y + px(ORB_SIZE * 0.5);
        [
            OrbitId::Shelf,
            OrbitId::Recording,
            OrbitId::Usage,
            OrbitId::Power,
        ]
        .into_iter()
        .filter_map(move |id| {
            let (enabled, active, progress, bridge_anchor_x, base_x, side_left, is_expanded) =
                match id {
                    OrbitId::Shelf => {
                        let p = self.shelf.progress();
                        (
                            self.orbits.shelf,
                            self.shelf.active(),
                            p,
                            shelf_anchor,
                            shelf_anchor - travel * p.max(0.0),
                            true,
                            false,
                        )
                    }
                    OrbitId::Recording => {
                        let p = self.recording.progress();
                        (
                            self.orbits.record,
                            self.recording.active(),
                            p,
                            record_anchor,
                            (record_anchor - px(ORB_SIZE)) + travel * p.max(0.0),
                            false,
                            false,
                        )
                    }
                    OrbitId::Usage => (
                        self.orbits.usage,
                        self.usage.active(),
                        usage_p,
                        usage_anchor,
                        usage_x,
                        false,
                        self.expanded.animator.size().height > px(ORB_SIZE + 1.0),
                    ),
                    OrbitId::Power => (
                        self.orbits.power,
                        self.power.active(),
                        power_p,
                        power_anchor,
                        power_x,
                        true,
                        self.power_expanded.animator.size().height > px(ORB_SIZE + 1.0),
                    ),
                };
            if !enabled || progress <= 0.005 || (!active && progress <= 0.01) {
                return None;
            }
            let interactive = active && progress >= 0.85;
            let p_clamped = progress.clamp(0.0, 1.0);
            let (orb_w, orb_h, orb_x) = if !is_expanded && p_clamped > 0.25 && p_clamped < 0.94 {
                let stretch_pulse = ((p_clamped - 0.25) / 0.69 * std::f32::consts::PI)
                    .sin()
                    .max(0.0);
                let extra_w = stretch_pulse * 3.0;
                let h = ORB_SIZE - stretch_pulse;
                let x = if side_left {
                    base_x
                } else {
                    base_x - px(extra_w)
                };
                (ORB_SIZE + extra_w, h, x)
            } else {
                (ORB_SIZE, ORB_SIZE, base_x)
            };
            let orb = Bounds {
                origin: point(orb_x, center_y - px(orb_h * 0.5)),
                size: gpui::size(px(orb_w), px(orb_h)),
            };
            if orb.origin.x < px(0.0)
                || orb.right() + px(BADGE_OVERHANG) > viewport.width
                || orb.origin.y < px(0.0)
                || orb.bottom() > viewport.height
            {
                return None;
            }
            let bounds = match id {
                OrbitId::Usage => self.expanded.bounds(orb, viewport, false, bottom),
                OrbitId::Power => self.power_expanded.bounds(orb, viewport, true, bottom),
                _ => orb,
            };
            Some(OrbitVisual {
                id,
                bounds,
                opacity: p_clamped,
                progress: p_clamped,
                bridge_anchor_x,
                side_left,
                interactive,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::{CapsuleLocation, window_state::visible_bounds};

    fn active() -> State {
        let mut state = State::new();
        state.configure(
            services::config::ui_config::OrbitConfig {
                power: false,
                ..Default::default()
            },
            Duration::ZERO,
            Instant::now(),
        );
        state.update(
            Snapshot {
                shelf_count: 3,
                record_status: RecordStatus::Recording,
                ..Snapshot::default()
            },
            Duration::ZERO,
            Instant::now(),
        );
        state
    }

    #[test]
    fn orbits_follow_module_bounds_without_resetting_state() {
        let state = active();
        let viewport = gpui::size(px(1500.0), px(900.0));
        for location in [CapsuleLocation::TOP, CapsuleLocation::BOTTOM] {
            for (width, height) in [
                (250.0, 40.0),
                (560.0, 574.0),
                (650.0, 258.0),
                (560.0, 104.0),
                (400.0, 212.0),
            ] {
                let capsule = visible_bounds(
                    viewport,
                    gpui::size(px(width), px(height)),
                    px(8.0),
                    &location,
                );
                let visuals: Vec<_> = state.layout(viewport, capsule, px(8.0), location).collect();
                assert_eq!(visuals.len(), 3);
                assert_eq!(visuals[0].id, OrbitId::Shelf);
                assert_eq!(visuals[1].id, OrbitId::Recording);
                assert!(visuals[0].bounds.right() <= capsule.origin.x - px(12.0));
                assert!(visuals[1].bounds.origin.x >= capsule.right() + px(12.0));
                for visual in visuals {
                    assert!(visual.interactive);
                    assert_eq!(
                        visual.bounds.origin.y + px(ORB_SIZE / 2.0),
                        match location {
                            CapsuleLocation::TOP => capsule.origin.y + px(20.0),
                            CapsuleLocation::BOTTOM => capsule.bottom() - px(20.0),
                        }
                    );
                }
            }
        }
        assert_eq!(state.snapshot.shelf_count, 3);
        assert_eq!(state.snapshot.record_status, RecordStatus::Recording);
        assert!(!state.animating());
    }

    #[test]
    fn removal_retracts_only_the_affected_orbit_and_finishes() {
        let now = Instant::now();
        let mut state = active();
        let viewport = gpui::size(px(1000.0), px(800.0));
        let capsule = visible_bounds(
            viewport,
            gpui::size(px(250.0), px(40.0)),
            px(0.0),
            &CapsuleLocation::TOP,
        );
        let snapshot = Snapshot {
            shelf_count: 0,
            record_status: RecordStatus::Paused,
            ..Snapshot::default()
        };
        assert!(state.update(snapshot, Duration::from_millis(200), now));
        assert!(state.animating());
        let visuals: Vec<_> = state
            .layout(viewport, capsule, px(0.0), CapsuleLocation::TOP)
            .collect();
        assert!(!visuals[0].interactive);
        assert!(visuals[1].interactive);
        assert!(!state.advance(now + Duration::from_millis(300)));
        assert!(!state.animating());
        let visuals: Vec<_> = state
            .layout(viewport, capsule, px(0.0), CapsuleLocation::TOP)
            .collect();
        assert_eq!(visuals.len(), 2);
        assert_eq!(visuals[0].id, OrbitId::Recording);
        assert!(!state.update(snapshot, Duration::ZERO, now + Duration::from_secs(1)));
        state.update(
            Snapshot::default(),
            Duration::ZERO,
            now + Duration::from_secs(1),
        );
        assert_eq!(
            state
                .layout(viewport, capsule, px(0.0), CapsuleLocation::TOP)
                .count(),
            1
        );
    }

    #[test]
    fn expanded_orbs_keep_the_corner_fixed_on_both_sides_and_edges() {
        let now = Instant::now();
        let viewport = gpui::size(px(1000.0), px(800.0));
        let orb = Bounds {
            origin: point(px(400.0), px(300.0)),
            size: gpui::size(px(ORB_SIZE), px(ORB_SIZE)),
        };
        let mut state = State::new();
        state.toggle_usage(Duration::from_millis(200), now);
        for millis in [0, 50, 100, 200] {
            state.advance(now + Duration::from_millis(millis));
            for left in [false, true] {
                for bottom in [false, true] {
                    let bounds = state.expanded.bounds(orb, viewport, left, bottom);
                    assert_eq!(
                        if left {
                            bounds.right()
                        } else {
                            bounds.origin.x
                        },
                        if left { orb.right() } else { orb.origin.x }
                    );
                    assert_eq!(
                        if bottom {
                            bounds.bottom()
                        } else {
                            bounds.origin.y
                        },
                        if bottom { orb.bottom() } else { orb.origin.y }
                    );
                }
            }
        }
        assert!(!state.animating());
        state.toggle_usage(Duration::from_millis(200), now + Duration::from_millis(250));
        assert!(state.advance(now + Duration::from_millis(300)));
        let displayed = state.expanded.animator.size();
        state.toggle_usage(Duration::from_millis(200), now + Duration::from_millis(300));
        assert_eq!(state.expanded.animator.size(), displayed);
        assert!(!state.advance(now + Duration::from_millis(600)));
    }

    #[test]
    fn expansion_stays_inside_the_viewport_and_keeps_recording_clear() {
        let now = Instant::now();
        let mut state = active();
        state.toggle_usage(Duration::ZERO, now);
        let viewport = gpui::size(px(600.0), px(300.0));
        let capsule = visible_bounds(
            viewport,
            gpui::size(px(250.0), px(40.0)),
            px(8.0),
            &CapsuleLocation::TOP,
        );
        let visuals: Vec<_> = state
            .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
            .collect();
        let usage = visuals
            .iter()
            .find(|visual| visual.id == OrbitId::Usage)
            .expect("usage panel");
        assert!(usage.bounds.right() <= viewport.width);
        assert!(usage.bounds.bottom() <= viewport.height);
        if let Some(recording) = visuals
            .iter()
            .find(|visual| visual.id == OrbitId::Recording)
        {
            assert!(recording.bounds.origin.x >= usage.bounds.right() + px(12.0));
        }
    }

    #[test]
    fn switches_remove_orbs_and_collapse_disabled_panels() {
        let now = Instant::now();
        let mut state = State::new();
        let viewport = gpui::size(px(1500.0), px(800.0));
        let capsule = visible_bounds(
            viewport,
            gpui::size(px(250.0), px(40.0)),
            px(8.0),
            &CapsuleLocation::TOP,
        );
        assert_eq!(
            state
                .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
                .count(),
            2
        );
        state.update(
            Snapshot {
                shelf_count: 1,
                record_status: RecordStatus::Recording,
                ..Snapshot::default()
            },
            Duration::ZERO,
            now,
        );
        assert_eq!(
            state
                .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
                .count(),
            4
        );
        state.toggle_usage(Duration::ZERO, now);
        assert!(state.expanded.open);
        state.toggle_power(Duration::ZERO, now);
        assert!(state.power_expanded.open);
        assert!(!state.expanded.open);
        state.configure(
            services::config::ui_config::OrbitConfig {
                power: false,
                usage: false,
                record: false,
                shelf: false,
            },
            Duration::ZERO,
            now,
        );
        assert!(!state.power_expanded.open);
        assert_eq!(
            state
                .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
                .count(),
            0
        );
        state.configure(Default::default(), Duration::ZERO, now);
        assert_eq!(
            state
                .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
                .count(),
            4
        );
        assert_eq!(state.snapshot.record_status, RecordStatus::Recording);
        assert_eq!(state.snapshot.shelf_count, 1);
    }

    #[test]
    fn settled_orbs_close_after_idle_and_usage_updates_do_not_restart_the_fade() {
        let now = Instant::now();
        let duration = Duration::from_millis(200);
        for id in [OrbitId::Usage, OrbitId::Power] {
            let mut state = State::new();
            match id {
                OrbitId::Usage => state.toggle_usage(duration, now),
                OrbitId::Power => state.toggle_power(duration, now),
                _ => unreachable!(),
            }
            assert!(!state.advance(now + duration));
            state.update(
                Snapshot {
                    usage: services::system::UsageStatus {
                        cpu: Some(42),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                duration,
                now + Duration::from_secs(10),
            );
            let expanded = match id {
                OrbitId::Usage => &state.expanded,
                _ => &state.power_expanded,
            };
            assert!(expanded.open);
            assert_eq!(expanded.content_opacity(), 1.0);
            assert!(!state.animating());
            let clicked_at = now + Duration::from_secs(30);
            match id {
                OrbitId::Usage => state.toggle_usage(duration, clicked_at),
                _ => state.toggle_power(duration, clicked_at),
            }
            assert!(!state.expanded.open && !state.power_expanded.open);
            assert!(state.advance(clicked_at + duration / 2));
            assert!(!state.advance(clicked_at + duration));
            assert_eq!(state.expanded.extra_width(), px(0.0));
            assert_eq!(state.power_expanded.extra_width(), px(0.0));
        }
    }

    #[test]
    fn preview_animates_both_corners_and_stops_after_returning() {
        let now = Instant::now();
        let mut state = State::new();
        let duration = Duration::from_millis(200);
        state.preview_transition(true, duration, now);
        assert!(state.advance(now + Duration::from_millis(100)));
        assert!(!state.advance(now + duration));
        assert!(state.expanded.extra_width() > px(0.0));
        assert!(state.power_expanded.extra_width() > px(0.0));
        state.preview_transition(false, duration, now + duration);
        assert!(!state.advance(now + duration * 2));
        assert_eq!(state.expanded.extra_width(), px(0.0));
        assert_eq!(state.power_expanded.extra_width(), px(0.0));
        assert!(!state.animating());
    }

    #[test]
    fn absorbing_retracts_all_orbs_into_capsule_edge_and_restores_them() {
        let now = Instant::now();
        let duration = Duration::from_millis(200);
        let mut state = State::new();
        state.update(
            Snapshot {
                shelf_count: 2,
                record_status: RecordStatus::Recording,
                ..Snapshot::default()
            },
            Duration::ZERO,
            now,
        );
        let viewport = gpui::size(px(1500.0), px(900.0));
        let capsule = visible_bounds(
            viewport,
            gpui::size(px(250.0), px(40.0)),
            px(8.0),
            &CapsuleLocation::TOP,
        );
        assert_eq!(
            state
                .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
                .count(),
            4
        );
        state.toggle_usage(Duration::ZERO, now);
        assert!(state.expanded.open);
        assert!(state.set_absorbed(true, duration, now));
        assert!(!state.expanded.open);
        assert!(state.animating());
        assert!(!state.advance(now + duration));
        assert_eq!(
            state
                .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
                .count(),
            0
        );
        let restore_at = now + Duration::from_secs(1);
        assert!(state.set_absorbed(false, duration, restore_at));
        assert!(state.animating());
        for step in 1..=30 {
            if !state.advance(restore_at + Duration::from_millis(step * 16)) {
                break;
            }
        }
        assert!(!state.animating());
        assert_eq!(
            state
                .layout(viewport, capsule, px(12.0), CapsuleLocation::TOP)
                .count(),
            4
        );
    }

    #[test]
    fn narrow_viewports_do_not_create_invisible_input_regions() {
        let state = active();
        let viewport = gpui::size(px(560.0), px(700.0));
        let capsule = visible_bounds(
            viewport,
            gpui::size(px(560.0), px(574.0)),
            px(0.0),
            &CapsuleLocation::TOP,
        );
        assert_eq!(
            state
                .layout(viewport, capsule, px(8.0), CapsuleLocation::TOP)
                .count(),
            0
        );
    }
}
