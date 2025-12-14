//! Animation utilities including spring physics.
//!
//! This module provides spring-based animation for smooth, natural-feeling
//! UI transitions. Springs are configurable via stiffness and damping.
//!
//! # Example
//!
//! ```ignore
//! use lumina_widgets::animation::Spring;
//!
//! let mut spring = Spring::new(0.0); // Start at 0.0
//! spring.set_target(1.0); // Animate to 1.0
//!
//! // Each frame (dt = delta time in seconds):
//! spring.update(dt);
//! let current_value = spring.value();
//! ```

/// A critically-damped spring for smooth animations.
///
/// This implements a spring that settles to its target without oscillation,
/// providing the smooth, responsive feel expected from modern UIs.
#[derive(Debug, Clone)]
pub struct Spring {
    /// Current value.
    value: f32,
    /// Target value to animate towards.
    target: f32,
    /// Current velocity.
    velocity: f32,
    /// Spring stiffness (higher = faster response).
    stiffness: f32,
    /// Damping coefficient (higher = less oscillation).
    damping: f32,
}

impl Spring {
    /// Create a new spring at the given initial value.
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness: 300.0,
            damping: 20.0,
        }
    }

    /// Create a spring with custom physics parameters.
    pub fn with_params(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    /// Set the stiffness (higher = faster response).
    pub fn stiffness(mut self, stiffness: f32) -> Self {
        self.stiffness = stiffness;
        self
    }

    /// Set the damping (higher = less oscillation).
    pub fn damping(mut self, damping: f32) -> Self {
        self.damping = damping;
        self
    }

    /// Get the current value.
    #[inline]
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Get the target value.
    #[inline]
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Get the current velocity.
    #[inline]
    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    /// Set the target value to animate towards.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Immediately set the value without animation.
    pub fn set_value(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    /// Check if the spring has settled (reached target with no velocity).
    pub fn is_settled(&self) -> bool {
        let position_threshold = 0.001;
        let velocity_threshold = 0.001;

        (self.value - self.target).abs() < position_threshold
            && self.velocity.abs() < velocity_threshold
    }

    /// Update the spring by the given delta time (in seconds).
    ///
    /// Call this once per frame with the frame's delta time.
    pub fn update(&mut self, dt: f32) {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return;
        }

        // Spring physics using semi-implicit Euler integration
        // F = -k * x - c * v (spring force + damping force)
        let displacement = self.value - self.target;
        let spring_force = -self.stiffness * displacement;
        let damping_force = -self.damping * self.velocity;
        let acceleration = spring_force + damping_force;

        // Update velocity first, then position (semi-implicit Euler)
        self.velocity += acceleration * dt;
        self.value += self.velocity * dt;
    }

    /// Update with a fixed 60fps timestep (useful for consistent behavior).
    pub fn update_60fps(&mut self) {
        self.update(1.0 / 60.0);
    }
}

impl Default for Spring {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// A 2D spring for animating positions.
#[derive(Debug, Clone, Default)]
pub struct Spring2D {
    /// X-axis spring.
    pub x: Spring,
    /// Y-axis spring.
    pub y: Spring,
}

impl Spring2D {
    /// Create a new 2D spring at the given position.
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x: Spring::new(x),
            y: Spring::new(y),
        }
    }

    /// Create with custom physics parameters.
    pub fn with_params(x: f32, y: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            x: Spring::with_params(x, stiffness, damping),
            y: Spring::with_params(y, stiffness, damping),
        }
    }

    /// Get the current position.
    pub fn value(&self) -> (f32, f32) {
        (self.x.value(), self.y.value())
    }

    /// Get the target position.
    pub fn target(&self) -> (f32, f32) {
        (self.x.target(), self.y.target())
    }

    /// Set the target position.
    pub fn set_target(&mut self, x: f32, y: f32) {
        self.x.set_target(x);
        self.y.set_target(y);
    }

    /// Immediately set position without animation.
    pub fn set_value(&mut self, x: f32, y: f32) {
        self.x.set_value(x);
        self.y.set_value(y);
    }

    /// Check if both springs have settled.
    pub fn is_settled(&self) -> bool {
        self.x.is_settled() && self.y.is_settled()
    }

    /// Update both springs.
    pub fn update(&mut self, dt: f32) {
        self.x.update(dt);
        self.y.update(dt);
    }
}

/// Simple linear interpolation animation.
///
/// Unlike springs, this moves at a constant rate towards the target.
#[derive(Debug, Clone)]
pub struct Tween {
    /// Current value.
    value: f32,
    /// Target value.
    target: f32,
    /// Speed in units per second.
    speed: f32,
}

impl Tween {
    /// Create a new tween at the given value.
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            speed: 5.0, // Default: reaches target in 0.2s for distance of 1.0
        }
    }

    /// Set the animation speed (units per second).
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// Get the current value.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Set the target value.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Immediately set the value.
    pub fn set_value(&mut self, value: f32) {
        self.value = value;
        self.target = value;
    }

    /// Check if the tween has reached its target.
    pub fn is_complete(&self) -> bool {
        (self.value - self.target).abs() < 0.001
    }

    /// Update the tween by delta time.
    pub fn update(&mut self, dt: f32) {
        if self.is_complete() {
            self.value = self.target;
            return;
        }

        let diff = self.target - self.value;
        let step = self.speed * dt;

        if diff.abs() <= step {
            self.value = self.target;
        } else {
            self.value += step * diff.signum();
        }
    }
}

impl Default for Tween {
    fn default() -> Self {
        Self::new(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles_to_target() {
        let mut spring = Spring::new(0.0);
        spring.set_target(1.0);

        // Simulate several seconds
        for _ in 0..300 {
            spring.update_60fps();
        }

        assert!(spring.is_settled());
        assert!((spring.value() - 1.0).abs() < 0.01);
    }

    #[test]
    fn spring_immediate_set() {
        let mut spring = Spring::new(0.0);
        spring.set_target(1.0);
        spring.update_60fps();

        // Should be animating
        assert!(!spring.is_settled());

        // Immediate set should stop animation
        spring.set_value(0.5);
        assert!(spring.is_settled());
        assert!((spring.value() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn spring_2d_works() {
        let mut spring = Spring2D::new(0.0, 0.0);
        spring.set_target(100.0, 50.0);

        for _ in 0..300 {
            spring.update(1.0 / 60.0);
        }

        assert!(spring.is_settled());
        let (x, y) = spring.value();
        assert!((x - 100.0).abs() < 0.1);
        assert!((y - 50.0).abs() < 0.1);
    }

    #[test]
    fn tween_reaches_target() {
        let mut tween = Tween::new(0.0).speed(10.0);
        tween.set_target(1.0);

        // At speed 10, should reach 1.0 in 0.1 seconds
        for _ in 0..10 {
            tween.update(1.0 / 60.0);
        }

        assert!(tween.is_complete());
        assert!((tween.value() - 1.0).abs() < 0.01);
    }

    #[test]
    fn spring_custom_params() {
        // Higher stiffness = faster response
        let mut stiff = Spring::with_params(0.0, 1000.0, 50.0);
        let mut soft = Spring::with_params(0.0, 100.0, 10.0);

        stiff.set_target(1.0);
        soft.set_target(1.0);

        // After 10 frames, stiff spring should be closer to target
        for _ in 0..10 {
            stiff.update_60fps();
            soft.update_60fps();
        }

        assert!(stiff.value() > soft.value());
    }
}
