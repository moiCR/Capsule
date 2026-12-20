pub use crate::animator::*;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    fn size(value: f32) -> Size<Pixels> {
        Size {
            width: px(value),
            height: px(value),
        }
    }

    #[test]
    fn interrupted_transition_preserves_displayed_size() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(200));
        animator.transition_to(size(300.0), now);
        assert!(animator.advance(now + Duration::from_millis(100)));
        let displayed = animator.size();
        animator.transition_to(size(50.0), now + Duration::from_millis(110));
        assert_eq!(animator.size(), displayed);
        assert!(!animator.advance(now + Duration::from_millis(310)));
        assert_eq!(animator.size(), size(50.0));
    }

    #[test]
    fn expansion_and_contraction_match_the_original_spring() {
        let now = Instant::now();
        for (start, target, expanding) in [(100.0, 300.0, true), (300.0, 100.0, false)] {
            let mut animator = Animator::new(size(start), Duration::from_millis(250))
                .with_animation(CapsuleAnimation::Spring);
            animator.transition_to(size(target), now);
            let mut extreme = start;
            let mut min_y_offset = 0.0_f32;
            let mut settled = false;
            for step in 1..=100 {
                let running = animator.advance(now + Duration::from_millis(step * 16));
                let w = f32::from(animator.size().width);
                let y = f32::from(animator.y_offset());
                if expanding {
                    extreme = extreme.max(w);
                } else {
                    extreme = extreme.min(w);
                }
                min_y_offset = min_y_offset.min(y);
                if !running {
                    settled = true;
                    break;
                }
            }
            assert!(settled);
            assert_eq!(animator.size(), size(target));
            assert_eq!(animator.y_offset(), px(0.0));
            if expanding {
                assert!(extreme > 301.0 && extreme < 306.0);
            } else {
                assert!(extreme < 99.5 && extreme > 96.0);
                assert!(min_y_offset < -0.8 && min_y_offset > -3.0);
            }
        }
    }

    #[test]
    fn large_collapse_never_crushes_compact_pill_height() {
        let simulate_collapse = |start: Size<Pixels>, target: Size<Pixels>, bounciness: f32| {
            let now = Instant::now();
            let mut animator = Animator::new(start, Duration::from_millis(250))
                .with_animation(CapsuleAnimation::Spring)
                .with_spring_bounciness(bounciness);
            animator.transition_to(target, now);
            let mut min_w = f32::from(start.width);
            let mut min_h = f32::from(start.height);
            let mut min_y = 0.0_f32;
            for step in 1..=120 {
                let running = animator.advance(now + Duration::from_millis(step * 16));
                min_w = min_w.min(f32::from(animator.size().width));
                min_h = min_h.min(f32::from(animator.size().height));
                min_y = min_y.min(f32::from(animator.y_offset()));
                if !running {
                    break;
                }
            }
            (min_w, min_h, min_y)
        };

        let dash_start = Size {
            width: px(560.0),
            height: px(426.0),
        };
        let idle_target = Size {
            width: px(250.0),
            height: px(40.0),
        };
        let orb_start = Size {
            width: px(220.0),
            height: px(176.0),
        };
        let orb_target = size(26.0);

        let (idle_w, idle_h, idle_y) = simulate_collapse(dash_start, idle_target, 0.55);
        assert!(idle_h >= 38.5);
        assert!(idle_w >= 244.0);
        assert!(idle_y > -2.5);

        let (orb_w, orb_h, _) = simulate_collapse(orb_start, orb_target, 0.55);
        assert!(orb_w >= 25.0);
        assert!(orb_h >= 25.0);

        let (_, idle_h_max, _) = simulate_collapse(dash_start, idle_target, 1.0);
        assert!(idle_h_max >= 37.5);

        let (orb_w_max, _, _) = simulate_collapse(orb_start, orb_target, 1.0);
        assert!(orb_w_max >= 24.5);
    }

    #[test]
    fn spring_interruption_preserves_momentum_without_jumping() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(250))
            .with_animation(CapsuleAnimation::Spring);
        animator.transition_to(size(400.0), now);
        for step in 1..=6 {
            assert!(animator.advance(now + Duration::from_millis(step * 16)));
        }
        let displayed = animator.size();
        let interrupt_at = now + Duration::from_millis(100);
        animator.transition_to(size(100.0), interrupt_at);
        let after_interrupt = animator.size();
        assert!((f32::from(after_interrupt.width) - f32::from(displayed.width)).abs() < 12.0);
        let mut settled = false;
        for step in 1..=100 {
            if !animator.advance(interrupt_at + Duration::from_millis(step * 16)) {
                settled = true;
                break;
            }
        }
        assert!(settled);
        assert_eq!(animator.size(), size(100.0));
    }

    #[test]
    fn zero_bounciness_spring_has_no_overshoot() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(250))
            .with_animation(CapsuleAnimation::Spring)
            .with_spring_bounciness(0.0);
        animator.transition_to(size(300.0), now);
        for step in 1..=80 {
            let running = animator.advance(now + Duration::from_millis(step * 16));
            assert!(animator.size().width <= px(300.0));
            assert!(animator.size().height <= px(300.0));
            if !running {
                break;
            }
        }
        assert_eq!(animator.size(), size(300.0));
    }

    #[test]
    fn staggered_content_opacity_separates_outgoing_and_incoming() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(250))
            .with_animation(CapsuleAnimation::Spring);
        animator.transition_to(size(300.0), now);
        animator.reveal_content(now);
        assert_eq!(animator.outgoing_opacity(), 1.0);
        assert_eq!(animator.incoming_opacity(), 0.0);
        assert!(animator.advance(now + Duration::from_millis(40)));
        assert!(animator.outgoing_opacity() < 0.7 && animator.outgoing_opacity() > 0.0);
        assert!(animator.outgoing_blur() > 0.0);
        assert_eq!(animator.incoming_opacity(), 0.0);
        assert!(animator.advance(now + Duration::from_millis(90)));
        assert_eq!(animator.outgoing_opacity(), 0.0);
        assert!(animator.incoming_opacity() > 0.0);
        assert!(animator.incoming_blur() > 0.0);
        assert!(animator.advance(now + Duration::from_millis(500)));
        assert_eq!(animator.outgoing_opacity(), 0.0);
        assert_eq!(animator.incoming_opacity(), 1.0);
        assert_eq!(animator.incoming_blur(), 0.0);
    }

    #[test]
    fn collapse_delays_incoming_until_pill_contracts_and_blurs_cleanly() {
        let now = Instant::now();
        let mut animator = Animator::new(size(300.0), Duration::from_millis(250))
            .with_animation(CapsuleAnimation::Spring);
        animator.transition_to(size(100.0), now);
        animator.reveal_content(now);
        assert!(animator.advance(now + Duration::from_millis(40)));
        assert!(animator.outgoing_blur() > 0.0);
        assert_eq!(animator.incoming_opacity(), 0.0);
        assert!(animator.advance(now + Duration::from_millis(160)));
        assert_eq!(animator.outgoing_opacity(), 0.0);
        assert_eq!(animator.incoming_opacity(), 0.0);
        assert!(animator.advance(now + Duration::from_millis(220)));
        assert!(animator.incoming_opacity() > 0.0);
        assert!(animator.incoming_blur() > 0.0);
        for step in 1..=100 {
            if !animator.advance(now + Duration::from_millis(220 + step * 16)) {
                break;
            }
        }
        assert_eq!(animator.incoming_opacity(), 1.0);
        assert_eq!(animator.incoming_blur(), 0.0);
        assert_eq!(animator.outgoing_blur(), 0.0);
    }

    #[test]
    fn fade_and_reduced_motion_disable_content_blur() {
        let now = Instant::now();
        let mut fade = Animator::new(size(100.0), Duration::from_millis(250))
            .with_animation(CapsuleAnimation::Spring)
            .with_content_transition(ContentTransition::Fade);
        fade.transition_to(size(300.0), now);
        fade.reveal_content(now);
        fade.advance(now + Duration::from_millis(40));
        assert_eq!(fade.outgoing_blur(), 0.0);
        fade.advance(now + Duration::from_millis(120));
        assert_eq!(fade.incoming_blur(), 0.0);

        let mut reduced = Animator::new(size(100.0), Duration::from_millis(250))
            .with_animation(CapsuleAnimation::Spring)
            .with_reduced_motion(true);
        reduced.transition_to(size(300.0), now);
        reduced.reveal_content(now);
        reduced.advance(now + Duration::from_millis(15));
        assert_eq!(reduced.outgoing_blur(), 0.0);
        reduced.advance(now + Duration::from_millis(30));
        assert_eq!(reduced.incoming_blur(), 0.0);
    }

    #[test]
    fn fluid_and_cubic_animations_ease_smoothly_without_overshoot() {
        let now = Instant::now();
        let mut fluid = Animator::new(size(100.0), Duration::from_millis(200));
        assert_eq!(fluid.animation(), CapsuleAnimation::Fluid);
        fluid.transition_to(size(300.0), now);
        for millis in [25, 75, 125, 175] {
            assert!(fluid.advance(now + Duration::from_millis(millis)));
            let t = millis as f32 / 200.0;
            let expected = 100.0 + 200.0 * (1.0 - (1.0 - t).powi(5));
            assert_eq!(fluid.size().width, px(expected));
            assert_eq!(fluid.size().height, px(expected));
            assert!(fluid.size().width <= px(300.0));
        }

        let mut cubic = Animator::new(size(100.0), Duration::from_millis(200))
            .with_animation(CapsuleAnimation::Cubic);
        cubic.transition_to(size(300.0), now);
        for millis in [25, 75, 125, 175] {
            assert!(cubic.advance(now + Duration::from_millis(millis)));
            let t = millis as f32 / 200.0;
            let expected = 100.0 + 200.0 * (1.0 - (1.0 - t).powi(3));
            assert_eq!(cubic.size().width, px(expected));
            assert_eq!(cubic.size().height, px(expected));
            assert!(cubic.size().width <= px(300.0));
        }
    }

    #[test]
    fn content_reveals_even_when_dimensions_do_not_change() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(200));
        animator.transition_to(size(100.0), now);
        animator.reveal_content(now);
        assert_eq!(animator.content_scale(), 0.98);
        assert!(animator.advance(now + Duration::from_millis(80)));
        assert!((animator.content_scale() - 0.9975).abs() < f32::EPSILON);
        assert_eq!(animator.size(), size(100.0));
        assert!(!animator.advance(now + Duration::from_millis(160)));
        assert_eq!(animator.content_scale(), 1.0);
        assert!(!animator.advance(now + Duration::from_secs(1)));
    }

    #[test]
    fn replacing_content_during_a_resize_preserves_the_current_dimensions() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(200));
        animator.transition_to(size(300.0), now);
        animator.reveal_content(now);
        animator.advance(now + Duration::from_millis(100));
        let displayed = animator.size();
        animator.reveal_content(now + Duration::from_millis(100));
        assert_eq!(animator.size(), displayed);
        assert!(animator.advance(now + Duration::from_millis(200)));
        assert_eq!(animator.size(), size(300.0));
        assert!(!animator.advance(now + Duration::from_millis(300)));
        assert_eq!(animator.content_scale(), 1.0);
    }

    #[test]
    fn rapid_content_changes_restart_the_reveal_and_settle() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(250));
        animator.reveal_content(now);
        for millis in [40, 80, 120, 160, 200] {
            let switched_at = now + Duration::from_millis(millis);
            assert!(animator.advance(switched_at));
            assert!(animator.content_progress() > 0.0);
            animator.reveal_content(switched_at);
            assert_eq!(animator.content_progress(), 0.0);
        }
        assert!(animator.advance(now + Duration::from_millis(280)));
        assert!(!animator.advance(now + Duration::from_millis(360)));
        assert_eq!(animator.content_progress(), 1.0);
        assert!(!animator.advance(now + Duration::from_secs(1)));
    }

    #[test]
    fn fade_only_transition_maintains_identity_scale() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(200))
            .with_content_transition(ContentTransition::Fade);
        animator.reveal_content(now);
        assert_eq!(animator.content_scale(), 1.0);
        assert!(animator.advance(now + Duration::from_millis(80)));
        assert_eq!(animator.content_scale(), 1.0);
        assert!(!animator.advance(now + Duration::from_millis(160)));
        assert_eq!(animator.content_scale(), 1.0);
    }

    #[test]
    fn spring_bounciness_adjusts_damping() {
        let peak = |bounciness: f32| {
            let now = Instant::now();
            let mut animator = Animator::new(size(100.0), Duration::from_millis(250))
                .with_animation(CapsuleAnimation::Spring)
                .with_spring_bounciness(bounciness);
            animator.transition_to(size(300.0), now);
            let mut max_w = 100.0_f32;
            for step in 1..=90 {
                let running = animator.advance(now + Duration::from_millis(step * 16));
                max_w = max_w.max(f32::from(animator.size().width));
                if !running {
                    break;
                }
            }
            max_w
        };
        assert!(peak(1.0) > peak(0.0));
    }

    #[test]
    fn zero_duration_finishes_immediately() {
        let mut animator = Animator::new(size(100.0), Duration::ZERO);
        animator.transition_to(size(300.0), Instant::now());
        assert_eq!(animator.size(), size(300.0));
        animator.reveal_content(Instant::now());
        assert_eq!(animator.content_scale(), 1.0);
        assert!(!animator.advance(Instant::now()));
    }

    #[test]
    fn expo_and_back_curves_behave_as_expected() {
        let now = Instant::now();
        let mut expo = Animator::new(size(100.0), Duration::from_millis(200))
            .with_animation(CapsuleAnimation::Expo);
        expo.transition_to(size(300.0), now);
        assert!(expo.advance(now + Duration::from_millis(50)));
        assert!(expo.size().width > px(250.0) && expo.size().width <= px(300.0));
        assert!(!expo.advance(now + Duration::from_millis(200)));
        assert_eq!(expo.size(), size(300.0));

        let mut back = Animator::new(size(100.0), Duration::from_millis(200))
            .with_animation(CapsuleAnimation::Back);
        back.transition_to(size(300.0), now);
        assert!(back.advance(now + Duration::from_millis(130)));
        assert!(back.size().width > px(300.0));
        assert!(!back.advance(now + Duration::from_millis(200)));
        assert_eq!(back.size(), size(300.0));
    }

    #[test]
    fn squash_stretch_deforms_mid_flight_and_settles_at_exact_target() {
        let now = Instant::now();
        let start = Size {
            width: px(100.0),
            height: px(40.0),
        };
        let target = Size {
            width: px(300.0),
            height: px(40.0),
        };
        let mut animator =
            Animator::new(start, Duration::from_millis(200)).with_squash_stretch(true);
        animator.transition_to(target, now);
        assert!(animator.advance(now + Duration::from_millis(50)));
        assert!(animator.size().height < px(40.0));
        assert!(!animator.advance(now + Duration::from_millis(200)));
        assert_eq!(animator.size(), target);
    }

    #[test]
    fn reduced_motion_skips_spatial_morph_and_shortens_fade() {
        let now = Instant::now();
        let mut animator =
            Animator::new(size(100.0), Duration::from_millis(300)).with_reduced_motion(true);
        animator.transition_to(size(300.0), now);
        assert_eq!(animator.size(), size(300.0));
        assert!(!animator.animating());

        animator.reveal_content(now);
        assert_eq!(animator.content_scale(), 1.0);
        assert!(animator.advance(now + Duration::from_millis(25)));
        assert!(!animator.advance(now + Duration::from_millis(50)));
        assert_eq!(animator.content_progress(), 1.0);
    }

    #[test]
    fn delayed_transition_waits_and_finishes_within_total_duration() {
        let now = Instant::now();
        let mut animator = Animator::new(size(100.0), Duration::from_millis(200));
        animator.transition_to_with_delay(size(300.0), Duration::from_millis(40), now);
        assert!(animator.advance(now + Duration::from_millis(20)));
        assert_eq!(animator.size(), size(100.0));
        assert!(animator.advance(now + Duration::from_millis(100)));
        assert!(animator.size().width > px(100.0));
        assert!(!animator.advance(now + Duration::from_millis(200)));
        assert_eq!(animator.size(), size(300.0));
    }
}
