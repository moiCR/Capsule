pub use std::time::{Duration, Instant};

pub use gpui::{Pixels, Size, px};
pub use services::{CapsuleAnimation, ContentTransition};

struct SpringAxis {
    position: f32,
    velocity: f32,
    target: f32,
}

impl SpringAxis {
    fn settled(value: f32) -> Self {
        Self {
            position: value,
            velocity: 0.0,
            target: value,
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, value: f32) {
        self.position = value;
        self.target = value;
        self.velocity = 0.0;
    }

    fn impulse(&mut self, delta_velocity: f32) {
        self.velocity += delta_velocity;
    }

    fn is_settled(&self, pos_eps: f32, vel_eps: f32) -> bool {
        (self.position - self.target).abs() <= pos_eps && self.velocity.abs() <= vel_eps
    }

    fn step(
        &mut self,
        dt_secs: f32,
        response: f32,
        damping_ratio: f32,
        pos_eps: f32,
        vel_eps: f32,
    ) -> bool {
        if dt_secs <= 0.0 {
            return !self.is_settled(pos_eps, vel_eps);
        }
        let dt = dt_secs.min(0.1);
        let omega0 = (2.0 * std::f32::consts::PI) / response.max(0.05);
        let zeta = damping_ratio.clamp(0.4, 2.0);
        let dx = self.position - self.target;
        let v = self.velocity;

        if zeta < 0.9999 {
            let wd = omega0 * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * omega0 * dt).exp();
            let c1 = dx;
            let c2 = (v + zeta * omega0 * dx) / wd;
            let (sin_t, cos_t) = (wd * dt).sin_cos();
            let new_dx = decay * (c1 * cos_t + c2 * sin_t);
            let new_v = decay
                * ((c2 * wd - c1 * zeta * omega0) * cos_t - (c1 * wd + c2 * zeta * omega0) * sin_t);
            self.position = self.target + new_dx;
            self.velocity = new_v;
        } else if (zeta - 1.0).abs() <= 0.0001 {
            let decay = (-omega0 * dt).exp();
            let c1 = dx;
            let c2 = v + omega0 * dx;
            let new_dx = decay * (c1 + c2 * dt);
            let new_v = decay * (c2 - omega0 * (c1 + c2 * dt));
            self.position = self.target + new_dx;
            self.velocity = new_v;
        } else {
            let s = omega0 * (zeta * zeta - 1.0).sqrt();
            let r1 = -zeta * omega0 + s;
            let r2 = -zeta * omega0 - s;
            let c2 = (v - r1 * dx) / (r2 - r1);
            let c1 = dx - c2;
            let e1 = (r1 * dt).exp();
            let e2 = (r2 * dt).exp();
            let new_dx = c1 * e1 + c2 * e2;
            let new_v = c1 * r1 * e1 + c2 * r2 * e2;
            self.position = self.target + new_dx;
            self.velocity = new_v;
        }

        if self.is_settled(pos_eps, vel_eps) {
            self.snap(self.target);
            false
        } else {
            true
        }
    }
}

fn spring_damping_ratio(bounciness: f32) -> f32 {
    1.0 - bounciness.clamp(0.0, 1.0) * 0.36
}

fn zeta_for_max_overshoot(max_frac: f32) -> f32 {
    if max_frac <= 0.0001 {
        return 1.0;
    }
    if max_frac >= 0.30 {
        return 0.35;
    }
    let k = -max_frac.ln() / std::f32::consts::PI;
    k / (1.0 + k * k).sqrt()
}

fn axis_spring_zeta(start: f32, target: f32, bounciness: f32, expanding: bool) -> f32 {
    let b = bounciness.clamp(0.0, 1.0);
    if b <= 0.001 {
        return 1.0;
    }
    let base_zeta = spring_damping_ratio(b);
    let base = if expanding {
        base_zeta
    } else {
        (base_zeta + 0.04 * b).min(1.0)
    };
    let delta = (target - start).abs();
    let ratio = delta / target.max(1.0);
    if ratio <= 0.0001 {
        return base;
    }
    let max_rel_target = if expanding { 0.032 } else { 0.036 } * b.powf(1.15);
    let min_zeta = zeta_for_max_overshoot(max_rel_target / ratio);
    base.max(min_zeta).min(1.0)
}

fn spring_response_secs(duration: Duration) -> f32 {
    (duration.as_secs_f32() * 1.78).clamp(0.18, 1.35)
}

fn smoothstep(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}

fn ease_out_quad(u: f32) -> f32 {
    1.0 - (1.0 - u) * (1.0 - u)
}

fn ease_out_cubic(u: f32) -> f32 {
    1.0 - (1.0 - u).powi(3)
}

pub fn spring_eval(t: f32, zeta: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let zeta = zeta.clamp(0.4, 2.0);
    if zeta >= 0.9999 {
        let omega = 6.0_f32;
        let norm = 1.0 - (1.0 + omega) * (-omega).exp();
        return (1.0 - (1.0 + omega * t) * (-omega * t).exp()) / norm;
    }
    let wd = 1.5 * std::f32::consts::PI;
    let omega0 = wd / (1.0 - zeta * zeta).sqrt();
    let beta = zeta * omega0;
    let end_val = 1.0 - (-beta).exp() * (wd.cos() + (beta / wd) * wd.sin());
    let scale = 1.0 / end_val;
    let envelope = (-beta * t).exp();
    let osc = (wd * t).cos() + (beta / wd) * (wd * t).sin();
    (1.0 - envelope * osc) * scale
}

pub fn apple_island_morph(t: f32, expanding: bool) -> (f32, f32) {
    apple_island_morph_with_bounciness(t, expanding, 0.55)
}

pub fn apple_island_morph_with_bounciness(t: f32, expanding: bool, bounciness: f32) -> (f32, f32) {
    if t <= 0.0 {
        return (0.0, 0.0);
    }
    if t >= 1.0 {
        return (1.0, 1.0);
    }
    let b = bounciness.clamp(0.0, 1.0);
    let base_zeta = spring_damping_ratio(b);
    let (zeta_w, zeta_h) = if expanding {
        (base_zeta, (base_zeta + 0.02 * b).min(1.0))
    } else {
        (
            (base_zeta + 0.04 * b).min(1.0),
            (base_zeta + 0.07 * b).min(1.0),
        )
    };
    let (uw, uh) = if expanding {
        (t.powf(0.96), t.powf(1.03))
    } else {
        (t.powf(1.04), t.powf(0.93))
    };
    (spring_eval(uw, zeta_w), spring_eval(uh, zeta_h))
}

pub fn scalar_progress(t: f32, animation: CapsuleAnimation, bounciness: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    match animation {
        CapsuleAnimation::Fluid => 1.0 - (1.0 - t).powi(5),
        CapsuleAnimation::Cubic => 1.0 - (1.0 - t).powi(3),
        CapsuleAnimation::Expo => {
            let norm = 1.0 - 2.0_f32.powf(-10.0);
            (1.0 - 2.0_f32.powf(-10.0 * t)) / norm
        }
        CapsuleAnimation::Back => {
            let c1 = 1.15;
            let c3 = c1 + 1.0;
            let u = t - 1.0;
            1.0 + c3 * u.powi(3) + c1 * u.powi(2)
        }
        CapsuleAnimation::Spring => apple_island_morph_with_bounciness(t, true, bounciness).0,
    }
}

pub fn morph_progress(
    t: f32,
    expanding: bool,
    animation: CapsuleAnimation,
    bounciness: f32,
) -> (f32, f32) {
    if t <= 0.0 {
        return (0.0, 0.0);
    }
    if t >= 1.0 {
        return (1.0, 1.0);
    }
    match animation {
        CapsuleAnimation::Spring => apple_island_morph_with_bounciness(t, expanding, bounciness),
        _ => {
            let eased = scalar_progress(t, animation, bounciness);
            (eased, eased)
        }
    }
}

pub fn apply_squash_stretch(
    start: Size<Pixels>,
    target: Size<Pixels>,
    width: Pixels,
    height: Pixels,
    t: f32,
) -> Size<Pixels> {
    if t <= 0.0 || t >= 1.0 {
        return Size { width, height };
    }
    let dw = f32::from(target.width - start.width);
    let dh = f32::from(target.height - start.height);
    if dw.abs() < 1.0 && dh.abs() < 1.0 {
        return Size { width, height };
    }
    let norm = (dw * dw + dh * dh).sqrt();
    let norm_w = (dw / norm).abs();
    let norm_h = (dh / norm).abs();
    let pulse = (std::f32::consts::PI * t).sin().powi(2);
    let scale_factor = 0.015 * pulse;
    let factor_w = 1.0 + scale_factor * norm_w - scale_factor * 0.5 * norm_h;
    let factor_h = 1.0 + scale_factor * norm_h - scale_factor * 0.5 * norm_w;
    Size {
        width: width * factor_w,
        height: height * factor_h,
    }
}

pub struct Animator {
    current: Size<Pixels>,
    start: Size<Pixels>,
    target: Size<Pixels>,
    started_at: Option<Instant>,
    last_tick: Option<Instant>,
    duration: Duration,
    delay: Duration,
    animation: CapsuleAnimation,
    content_transition: ContentTransition,
    spring_bounciness: f32,
    squash_stretch: bool,
    reduced_motion: bool,
    spring_w: SpringAxis,
    spring_h: SpringAxis,
    spring_y: SpringAxis,
    spring_expanding: bool,
    content_started_at: Option<Instant>,
    content_duration: Duration,
    content_raw: f32,
    content_progress: f32,
}

impl Animator {
    pub fn new(size: Size<Pixels>, duration: Duration) -> Self {
        Self {
            current: size,
            start: size,
            target: size,
            started_at: None,
            last_tick: None,
            duration,
            delay: Duration::ZERO,
            animation: CapsuleAnimation::default(),
            content_transition: ContentTransition::default(),
            spring_bounciness: 0.55,
            squash_stretch: false,
            reduced_motion: false,
            spring_w: SpringAxis::settled(f32::from(size.width)),
            spring_h: SpringAxis::settled(f32::from(size.height)),
            spring_y: SpringAxis::settled(0.0),
            spring_expanding: true,
            content_started_at: None,
            content_duration: Duration::from_millis(240),
            content_raw: 1.0,
            content_progress: 1.0,
        }
    }

    pub fn with_animation(mut self, animation: CapsuleAnimation) -> Self {
        self.animation = animation;
        self
    }

    pub fn with_content_transition(mut self, transition: ContentTransition) -> Self {
        self.content_transition = transition;
        self
    }

    pub fn with_spring_bounciness(mut self, bounciness: f32) -> Self {
        self.spring_bounciness = bounciness;
        self
    }

    pub fn with_squash_stretch(mut self, squash_stretch: bool) -> Self {
        self.squash_stretch = squash_stretch;
        self
    }

    pub fn with_reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }

    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = duration;
    }

    pub fn set_animation(&mut self, animation: CapsuleAnimation) {
        self.animation = animation;
    }

    pub fn animation(&self) -> CapsuleAnimation {
        self.animation
    }

    pub fn set_content_transition(&mut self, transition: ContentTransition) {
        self.content_transition = transition;
    }

    #[allow(dead_code)]
    pub fn content_transition(&self) -> ContentTransition {
        self.content_transition
    }

    pub fn set_spring_bounciness(&mut self, bounciness: f32) {
        self.spring_bounciness = bounciness;
    }

    #[allow(dead_code)]
    pub fn spring_bounciness(&self) -> f32 {
        self.spring_bounciness
    }

    pub fn set_squash_stretch(&mut self, squash_stretch: bool) {
        self.squash_stretch = squash_stretch;
    }

    #[allow(dead_code)]
    pub fn squash_stretch(&self) -> bool {
        self.squash_stretch
    }

    pub fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.reduced_motion = reduced_motion;
    }

    #[allow(dead_code)]
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn animating(&self) -> bool {
        self.started_at.is_some() || self.content_started_at.is_some()
    }

    pub fn is_size_animating(&self) -> bool {
        self.started_at.is_some()
    }

    pub fn size(&self) -> Size<Pixels> {
        self.current
    }

    pub fn start(&self) -> Size<Pixels> {
        self.start
    }

    pub fn target(&self) -> Size<Pixels> {
        self.target
    }

    pub fn is_expanding(&self) -> bool {
        f32::from(self.target.width) * f32::from(self.target.height)
            >= f32::from(self.start.width) * f32::from(self.start.height)
    }

    pub fn y_offset(&self) -> Pixels {
        px(self.spring_y.position)
    }

    pub fn morph_ratio(&self) -> f32 {
        if !self.is_size_animating() {
            return 1.0;
        }
        let dw = f32::from(self.target.width - self.start.width);
        let dh = f32::from(self.target.height - self.start.height);
        let denom = dw * dw + dh * dh;
        if denom <= f32::EPSILON {
            return 1.0;
        }
        let cw = f32::from(self.current.width - self.start.width);
        let ch = f32::from(self.current.height - self.start.height);
        ((cw * dw + ch * dh) / denom).clamp(0.0, 1.0)
    }

    pub fn transition_to(&mut self, target: Size<Pixels>, now: Instant) {
        self.transition_to_with_delay(target, Duration::ZERO, now);
    }

    pub fn transition_to_with_delay(
        &mut self,
        target: Size<Pixels>,
        delay: Duration,
        now: Instant,
    ) {
        if self.started_at.is_some() && self.animation == CapsuleAnimation::Spring {
            self.advance_size(now);
        }
        if self.target == target {
            if !self.is_size_animating() {
                self.spring_expanding = true;
            }
            return;
        }
        let was_animating = self.started_at.is_some();
        let prev_h = f32::from(self.current.height);
        let target_area = f32::from(target.width) * f32::from(target.height);
        let current_area = f32::from(self.current.width) * f32::from(self.current.height);
        let expanding = target_area >= current_area;
        self.start = self.current;
        self.target = target;
        self.spring_expanding = expanding;

        if self.reduced_motion || self.duration.is_zero() {
            self.current = target;
            self.spring_w.snap(f32::from(target.width));
            self.spring_h.snap(f32::from(target.height));
            self.spring_y.snap(0.0);
            self.started_at = None;
            self.last_tick = None;
            self.delay = Duration::ZERO;
            return;
        }

        if !was_animating {
            self.spring_w.snap(f32::from(self.current.width));
            self.spring_h.snap(f32::from(self.current.height));
        }
        self.spring_w.set_target(f32::from(target.width));
        self.spring_h.set_target(f32::from(target.height));
        self.spring_y.set_target(0.0);

        if self.animation == CapsuleAnimation::Spring {
            self.spring_y.velocity *= 0.25;
            let b = self.spring_bounciness.clamp(0.0, 1.0);
            if b > 0.01 {
                let dh = f32::from(target.height) - prev_h;
                let mag = (dh.abs() / 160.0).clamp(0.35, 1.0);
                let scale = 0.3 + 0.7 * b;
                if dh < -12.0 {
                    self.spring_y.impulse(-62.0 * mag * scale);
                } else if dh > 12.0 {
                    self.spring_y.impulse(22.0 * mag * scale);
                }
            }
        }

        self.delay = delay.min(self.duration / 2);
        self.started_at = Some(now);
        self.last_tick = Some(now);
        self.advance(now);
    }

    pub fn content_progress(&self) -> f32 {
        self.content_progress
    }

    pub fn outgoing_opacity(&self) -> f32 {
        if self.content_started_at.is_none() || self.content_raw >= 1.0 {
            return 0.0;
        }
        let end = if self.reduced_motion {
            0.35
        } else if self.spring_expanding {
            0.22
        } else {
            0.28
        };
        let u = (self.content_raw / end).clamp(0.0, 1.0);
        1.0 - smoothstep(u)
    }

    pub fn incoming_opacity(&self) -> f32 {
        if self.content_started_at.is_none() || self.content_raw >= 1.0 {
            return 1.0;
        }
        let (start, span) = if self.reduced_motion {
            (0.30, 0.70)
        } else if self.spring_expanding {
            (0.20, 0.65)
        } else {
            (0.52, 0.44)
        };
        let u = ((self.content_raw - start) / span).clamp(0.0, 1.0);
        ease_out_cubic(u)
    }

    pub fn outgoing_blur(&self) -> f32 {
        if self.reduced_motion
            || self.content_transition == ContentTransition::Fade
            || self.content_started_at.is_none()
            || self.content_raw >= 1.0
        {
            return 0.0;
        }
        if self.spring_expanding {
            let u = (self.content_raw / 0.22).clamp(0.0, 1.0);
            u.powf(1.2) * 10.0
        } else {
            let u = (self.content_raw / 0.28).clamp(0.0, 1.0);
            u.powf(1.1) * 16.0
        }
    }

    pub fn incoming_blur(&self) -> f32 {
        if self.reduced_motion
            || self.content_transition == ContentTransition::Fade
            || self.content_started_at.is_none()
            || self.content_raw >= 1.0
        {
            return 0.0;
        }
        let (start, span, max_blur) = if self.spring_expanding {
            (0.20, 0.36, 10.0)
        } else {
            (0.52, 0.26, 6.0)
        };
        let u = ((self.content_raw - start) / span).clamp(0.0, 1.0);
        if u >= 1.0 {
            0.0
        } else {
            (1.0 - ease_out_quad(u)) * max_blur
        }
    }

    pub fn content_slide_offset(&self) -> Pixels {
        if self.reduced_motion
            || self.content_started_at.is_none()
            || self.content_transition == ContentTransition::Fade
        {
            return px(0.0);
        }
        px((-(1.0 - self.incoming_opacity()) * 8.0).round())
    }

    pub fn content_scale(&self) -> f32 {
        if self.reduced_motion {
            return 1.0;
        }
        match self.content_transition {
            ContentTransition::FadeScale => 0.98 + self.content_progress * 0.02,
            ContentTransition::Fade => 1.0,
        }
    }

    pub fn reveal_content(&mut self, now: Instant) {
        if self.duration.is_zero() {
            self.content_raw = 1.0;
            self.content_progress = 1.0;
            self.content_started_at = None;
            return;
        }
        self.content_duration = if self.reduced_motion {
            Duration::from_millis(50)
        } else if self.animation == CapsuleAnimation::Spring {
            Duration::from_secs_f32((spring_response_secs(self.duration) * 0.78).clamp(0.18, 0.42))
        } else {
            self.duration
                .saturating_sub(self.delay)
                .min(Duration::from_millis(160))
        };
        self.content_started_at = Some(now);
        self.content_raw = 0.0;
        self.content_progress = 0.0;
        self.advance(now);
    }

    pub fn advance(&mut self, now: Instant) -> bool {
        let size_running = self.advance_size(now);
        let content_running = if let Some(started_at) = self.content_started_at {
            let elapsed = now.saturating_duration_since(started_at);
            if elapsed < self.delay {
                true
            } else {
                let active_elapsed = elapsed - self.delay;
                let duration = if self.reduced_motion {
                    self.content_duration.min(Duration::from_millis(50))
                } else {
                    self.content_duration
                };
                if duration.is_zero() || active_elapsed >= duration {
                    self.content_raw = 1.0;
                    self.content_progress = 1.0;
                    self.content_started_at = None;
                    false
                } else {
                    let progress =
                        (active_elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
                    self.content_raw = progress;
                    self.content_progress = 1.0 - (1.0 - progress).powi(3);
                    true
                }
            }
        } else {
            false
        };
        size_running || content_running
    }

    fn advance_size(&mut self, now: Instant) -> bool {
        let Some(started_at) = self.started_at else {
            return false;
        };
        if self.reduced_motion || self.duration.is_zero() {
            self.current = self.target;
            self.spring_w.snap(f32::from(self.target.width));
            self.spring_h.snap(f32::from(self.target.height));
            self.spring_y.snap(0.0);
            self.started_at = None;
            self.last_tick = None;
            self.delay = Duration::ZERO;
            return false;
        }
        let elapsed = now.saturating_duration_since(started_at);
        if elapsed < self.delay {
            self.last_tick = Some(now);
            return true;
        }
        let active_elapsed = elapsed - self.delay;

        if self.animation == CapsuleAnimation::Spring {
            if active_elapsed >= Duration::from_millis(1800) {
                self.current = self.target;
                self.spring_w.snap(f32::from(self.target.width));
                self.spring_h.snap(f32::from(self.target.height));
                self.spring_y.snap(0.0);
                self.started_at = None;
                self.last_tick = None;
                self.delay = Duration::ZERO;
                return false;
            }
            let dt = now
                .saturating_duration_since(self.last_tick.unwrap_or(now))
                .as_secs_f32();
            self.last_tick = Some(now);
            let b = self.spring_bounciness.clamp(0.0, 1.0);
            let response = spring_response_secs(self.duration);
            let zeta_w = axis_spring_zeta(
                f32::from(self.start.width),
                f32::from(self.target.width),
                b,
                self.spring_expanding,
            );
            let zeta_h = axis_spring_zeta(
                f32::from(self.start.height),
                f32::from(self.target.height),
                b,
                self.spring_expanding,
            );
            let (resp_w, resp_h) = if self.spring_expanding {
                (response * 0.94, response * 1.03)
            } else {
                (response * 0.98, response * 0.88)
            };
            let w_run = self.spring_w.step(dt, resp_w, zeta_w, 0.25, 1.5);
            let h_run = self.spring_h.step(dt, resp_h, zeta_h, 0.25, 1.5);
            let y_run =
                self.spring_y
                    .step(dt, response * 1.30, (0.76 - 0.08 * b).max(0.68), 0.08, 0.8);

            let (factor_w, factor_h) = if self.squash_stretch {
                let vw_norm = (self.spring_w.velocity / 2500.0).clamp(-1.0, 1.0).abs();
                let vh_norm = (self.spring_h.velocity / 2500.0).clamp(-1.0, 1.0).abs();
                (
                    1.0 + 0.012 * vw_norm - 0.006 * vh_norm,
                    1.0 + 0.012 * vh_norm - 0.006 * vw_norm,
                )
            } else {
                (1.0, 1.0)
            };

            if !w_run && !h_run && !y_run {
                self.current = self.target;
                self.spring_w.snap(f32::from(self.target.width));
                self.spring_h.snap(f32::from(self.target.height));
                self.spring_y.snap(0.0);
                self.started_at = None;
                self.last_tick = None;
                self.delay = Duration::ZERO;
                return false;
            }
            self.current = Size {
                width: px((self.spring_w.position * factor_w).max(1.0)),
                height: px((self.spring_h.position * factor_h).max(1.0)),
            };
            return true;
        }

        let active_duration = self.duration.saturating_sub(self.delay);
        if active_elapsed >= active_duration {
            self.current = self.target;
            self.spring_w.snap(f32::from(self.target.width));
            self.spring_h.snap(f32::from(self.target.height));
            self.spring_y.snap(0.0);
            self.started_at = None;
            self.last_tick = None;
            self.delay = Duration::ZERO;
            return false;
        }
        let progress = active_elapsed.as_secs_f32() / active_duration.as_secs_f32();
        let expanding =
            self.target.width > self.start.width || self.target.height > self.start.height;

        let (width_eased, height_eased) =
            morph_progress(progress, expanding, self.animation, self.spring_bounciness);

        let raw_width =
            (self.start.width + (self.target.width - self.start.width) * width_eased).max(px(1.0));
        let raw_height = (self.start.height
            + (self.target.height - self.start.height) * height_eased)
            .max(px(1.0));

        self.current = if self.squash_stretch {
            apply_squash_stretch(self.start, self.target, raw_width, raw_height, progress)
        } else {
            Size {
                width: raw_width,
                height: raw_height,
            }
        };
        self.spring_w.snap(f32::from(self.current.width));
        self.spring_h.snap(f32::from(self.current.height));
        self.spring_y.snap(0.0);
        true
    }
}
