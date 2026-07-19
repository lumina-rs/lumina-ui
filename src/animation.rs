//! Animation utilities including spring physics.
//!
//! This module provides spring-based animation for smooth, natural-feeling
//! UI transitions. Springs are configurable via stiffness and damping.
//!
//! # Overview
//!
//! - [`Spring`] / [`Spring2D`]: Low-level spring physics for f32/2D values
//! - [`Tween`]: Simple linear interpolation animation
//! - [`Animated<T>`]: High-level wrapper for any interpolatable type
//! - [`AnimationGroup`]: Coordinate multiple animations (parallel/sequential/staggered)
//!
//! # Example: Simple Spring
//!
//! ```ignore
//! use lumina_ui::animation::Spring;
//!
//! let mut spring = Spring::new(0.0);
//! spring.set_target(1.0);
//!
//! // Each frame:
//! spring.update(dt);
//! let current = spring.value();
//! ```
//!
//! # Example: Animated Value with Transition
//!
//! ```ignore
//! use lumina_ui::animation::Animated;
//! use lumina::Transition;
//!
//! let mut opacity = Animated::new(0.0).with_transition(Transition::SMOOTH);
//! opacity.set(1.0);  // Animates toward 1.0
//!
//! // Each frame:
//! opacity.update(dt);
//! draw_with_opacity(opacity.value());
//! ```
//!
//! # Example: Staggered List Animation
//!
//! ```ignore
//! use lumina_ui::animation::{AnimationGroup, GroupMode};
//! use lumina::Transition;
//!
//! // 10 items with 50ms stagger
//! let mut group = AnimationGroup::new(GroupMode::Staggered { delay_secs: 0.05 }, 10)
//!     .with_transition(Transition::SMOOTH);
//!
//! group.forward();  // All items animate to 1.0 with staggered starts
//!
//! // Each frame:
//! group.update(dt);
//! for i in 0..10 {
//!     draw_item(i, group.progress(i));  // 0.0 to 1.0
//! }
//! ```

use lumina::Transition;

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
    ///
    /// Note: `damping` is the damping coefficient (force per velocity),
    /// not the damping ratio. For critical damping with a given stiffness,
    /// use `damping = 2 * sqrt(stiffness)`.
    pub fn with_params(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    /// Create a spring from a Lumina Transition.
    ///
    /// This properly converts the Transition's damping ratio to a
    /// damping coefficient for the spring physics.
    pub fn from_transition(initial: f32, transition: Transition) -> Self {
        // Lumina's Transition uses damping ratio (1.0 = critical damping)
        // Our Spring uses damping coefficient (force per velocity)
        // For mass=1: c = ζ * 2 * sqrt(k)
        let damping_coefficient = transition.damping * 2.0 * transition.stiffness.sqrt();
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness: transition.stiffness,
            damping: damping_coefficient,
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

// ============================================================================
// Interpolate Trait
// ============================================================================

/// Trait for types that can be linearly interpolated.
///
/// Implement this trait for custom types to use them with [`Animated<T>`].
///
/// # Example
///
/// ```ignore
/// use lumina_ui::animation::Interpolate;
///
/// struct Point { x: f32, y: f32 }
///
/// impl Interpolate for Point {
///     fn lerp(&self, target: &Self, t: f32) -> Self {
///         Point {
///             x: self.x + (target.x - self.x) * t,
///             y: self.y + (target.y - self.y) * t,
///         }
///     }
/// }
/// ```
pub trait Interpolate: Clone {
    /// Interpolate between self and target.
    ///
    /// - `t = 0.0` returns `self`
    /// - `t = 1.0` returns `target`
    /// - Values between 0 and 1 return intermediate values
    fn lerp(&self, target: &Self, t: f32) -> Self;
}

impl Interpolate for f32 {
    #[inline]
    fn lerp(&self, target: &Self, t: f32) -> Self {
        self + (target - self) * t
    }
}

impl Interpolate for f64 {
    #[inline]
    fn lerp(&self, target: &Self, t: f32) -> Self {
        self + (target - self) * t as f64
    }
}

impl Interpolate for [f32; 2] {
    #[inline]
    fn lerp(&self, target: &Self, t: f32) -> Self {
        [
            self[0] + (target[0] - self[0]) * t,
            self[1] + (target[1] - self[1]) * t,
        ]
    }
}

impl Interpolate for [f32; 3] {
    #[inline]
    fn lerp(&self, target: &Self, t: f32) -> Self {
        [
            self[0] + (target[0] - self[0]) * t,
            self[1] + (target[1] - self[1]) * t,
            self[2] + (target[2] - self[2]) * t,
        ]
    }
}

impl Interpolate for [f32; 4] {
    #[inline]
    fn lerp(&self, target: &Self, t: f32) -> Self {
        [
            self[0] + (target[0] - self[0]) * t,
            self[1] + (target[1] - self[1]) * t,
            self[2] + (target[2] - self[2]) * t,
            self[3] + (target[3] - self[3]) * t,
        ]
    }
}

impl Interpolate for lumina::Color {
    #[inline]
    fn lerp(&self, target: &Self, t: f32) -> Self {
        lumina::Color::linear(
            self.r + (target.r - self.r) * t,
            self.g + (target.g - self.g) * t,
            self.b + (target.b - self.b) * t,
            self.a + (target.a - self.a) * t,
        )
    }
}

// ============================================================================
// Animated<T> - High-level animation wrapper
// ============================================================================

/// A value that automatically animates toward its target using spring physics.
///
/// `Animated<T>` wraps any [`Interpolate`] type and provides smooth transitions
/// when the target value changes. It uses Lumina's [`Transition`] presets for
/// consistent animation timing across the UI.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::animation::Animated;
/// use lumina::Transition;
///
/// // Create an animated opacity starting at 0
/// let mut opacity = Animated::new(0.0_f32)
///     .with_transition(Transition::SMOOTH);
///
/// // Set target - will animate smoothly
/// opacity.set(1.0);
///
/// // In your update loop:
/// while opacity.update(dt) {
///     let current = opacity.value();
///     // Use current value for rendering
/// }
/// ```
///
/// # With Colors
///
/// ```ignore
/// use lumina_ui::animation::Animated;
/// use lumina::{Color, Transition};
///
/// let mut bg = Animated::new(Color::WHITE)
///     .with_transition(Transition::GENTLE);
///
/// bg.set(Color::hex(0x3B82F6));  // Fade to blue
/// ```
#[derive(Debug, Clone)]
pub struct Animated<T: Interpolate> {
    /// Starting value for interpolation.
    start: T,
    /// Current target value.
    target: T,
    /// Spring for animation progress (0.0 to 1.0).
    progress: Spring,
    /// Optional delay before animation starts.
    delay_secs: f32,
    /// Time elapsed since set() was called.
    elapsed: f32,
    /// Whether the animation has started (delay elapsed).
    started: bool,
}

impl<T: Interpolate> Animated<T> {
    /// Creates a new animated value at the given initial value.
    ///
    /// Uses [`Transition::SMOOTH`] by default.
    pub fn new(initial: T) -> Self {
        Self {
            start: initial.clone(),
            target: initial,
            progress: Spring::from_transition(1.0, Transition::SMOOTH), // Start at "arrived"
            delay_secs: 0.0,
            elapsed: 0.0,
            started: true,
        }
    }

    /// Sets the transition timing for this animation.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let opacity = Animated::new(0.0)
    ///     .with_transition(Transition::SNAPPY);  // ~150ms response
    /// ```
    pub fn with_transition(mut self, transition: Transition) -> Self {
        self.progress = Spring::from_transition(1.0, transition);
        self
    }

    /// Sets a delay before the animation starts.
    ///
    /// Useful for staggered animations where items should appear sequentially.
    ///
    /// # Example
    ///
    /// ```ignore
    /// // Item 3 in a list - starts 150ms after set() is called
    /// let opacity = Animated::new(0.0)
    ///     .with_delay(0.05 * 3.0);
    /// ```
    pub fn with_delay(mut self, delay_secs: f32) -> Self {
        self.delay_secs = delay_secs;
        self
    }

    /// Animates toward a new target value.
    ///
    /// The animation starts from the current interpolated value and
    /// smoothly transitions to the new target.
    pub fn set(&mut self, new_target: T) {
        // Capture current interpolated value as new start
        self.start = self.value();
        self.target = new_target;

        // Reset progress spring to animate from current to target
        let stiffness = self.progress.stiffness;
        let damping = self.progress.damping;
        self.progress = Spring::with_params(0.0, stiffness, damping);
        self.progress.set_target(1.0);

        // Reset delay state
        self.elapsed = 0.0;
        self.started = self.delay_secs <= 0.0;
    }

    /// Immediately sets the value without animation.
    pub fn set_immediate(&mut self, value: T) {
        self.start = value.clone();
        self.target = value;
        self.progress.set_value(1.0);
        self.elapsed = 0.0;
        self.started = true;
    }

    /// Returns the current interpolated value.
    #[inline]
    pub fn value(&self) -> T {
        if !self.started {
            return self.start.clone();
        }
        self.start.lerp(&self.target, self.progress.value())
    }

    /// Returns a reference to the target value.
    #[inline]
    pub fn target(&self) -> &T {
        &self.target
    }

    /// Updates the animation by the given delta time.
    ///
    /// Returns `true` if the animation is still in progress, `false` if settled.
    pub fn update(&mut self, dt: f32) -> bool {
        // Handle delay
        if !self.started {
            self.elapsed += dt;
            if self.elapsed >= self.delay_secs {
                self.started = true;
                // Start with remaining time
                let remaining = self.elapsed - self.delay_secs;
                if remaining > 0.0 {
                    self.progress.update(remaining);
                }
            }
            return true; // Still waiting/animating
        }

        // Update spring
        self.progress.update(dt);
        !self.progress.is_settled()
    }

    /// Returns whether the animation is still in progress.
    #[inline]
    pub fn is_animating(&self) -> bool {
        !self.started || !self.progress.is_settled()
    }

    /// Snaps immediately to the target without animation.
    pub fn snap_to_target(&mut self) {
        self.start = self.target.clone();
        self.progress.set_value(1.0);
        self.elapsed = 0.0;
        self.started = true;
    }
}

// ============================================================================
// AnimationGroup - Coordinate multiple animations
// ============================================================================

/// How animations in a group are coordinated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GroupMode {
    /// All animations run simultaneously.
    ///
    /// When `forward()` is called, all animations start at the same time
    /// and animate toward 1.0.
    Parallel,

    /// Animations run one after another.
    ///
    /// Animation N+1 starts when animation N completes.
    Sequential,

    /// Animations start with staggered delays.
    ///
    /// Animation 0 starts immediately, animation 1 starts after `delay_secs`,
    /// animation 2 after `2 * delay_secs`, etc.
    ///
    /// This creates a cascading/wave effect common in list animations.
    Staggered {
        /// Delay between each animation start.
        delay_secs: f32,
    },
}

/// Internal state for each animation in a group.
#[derive(Debug, Clone)]
struct GroupEntry {
    /// Progress spring (0.0 to 1.0).
    progress: Spring,
    /// Delay before this animation starts.
    delay_secs: f32,
    /// Time elapsed since group started.
    elapsed: f32,
    /// Whether this animation has started.
    started: bool,
}

/// Coordinates multiple animations for synchronized effects.
///
/// `AnimationGroup` is useful for:
/// - **Staggered list animations**: Items appear one after another
/// - **Sequential flows**: One animation triggers the next
/// - **Parallel transitions**: Multiple elements change together
///
/// Each animation in the group has a progress value from 0.0 to 1.0.
/// You can use this progress for any property (opacity, position, scale, etc.)
/// by interpolating in your render code.
///
/// # Example: Staggered List
///
/// ```ignore
/// use lumina_ui::animation::{AnimationGroup, GroupMode};
/// use lumina::Transition;
///
/// let items = vec!["Item 1", "Item 2", "Item 3", "Item 4"];
///
/// // Create group with 50ms stagger between items
/// let mut group = AnimationGroup::new(GroupMode::Staggered { delay_secs: 0.05 }, items.len())
///     .with_transition(Transition::BOUNCY);
///
/// // Trigger the entrance animation
/// group.forward();
///
/// // In render loop:
/// group.update(dt);
/// for (i, item) in items.iter().enumerate() {
///     let progress = group.progress(i);
///     // Fade in and slide up
///     let opacity = progress;
///     let y_offset = (1.0 - progress) * 20.0;
///     draw_item_at(item, opacity, y_offset);
/// }
/// ```
///
/// # Example: Sequential Animation
///
/// ```ignore
/// // First fade in title, then fade in content
/// let mut group = AnimationGroup::new(GroupMode::Sequential, 2)
///     .with_transition(Transition::SMOOTH);
///
/// group.forward();
///
/// // Render:
/// let title_opacity = group.progress(0);
/// let content_opacity = group.progress(1);  // Waits for title to finish
/// ```
#[derive(Debug, Clone)]
pub struct AnimationGroup {
    /// Individual animation entries.
    entries: Vec<GroupEntry>,
    /// How animations are coordinated.
    mode: GroupMode,
    /// Whether we're animating forward (to 1.0) or backward (to 0.0).
    forward: bool,
    /// Whether the group has been triggered.
    triggered: bool,
    /// Transition timing (applied to all entries).
    stiffness: f32,
    damping: f32,
}

impl AnimationGroup {
    /// Creates a new animation group with the specified mode and count.
    ///
    /// # Arguments
    ///
    /// * `mode` - How animations should be coordinated
    /// * `count` - Number of animations in the group
    ///
    /// Uses [`Transition::SMOOTH`] by default.
    pub fn new(mode: GroupMode, count: usize) -> Self {
        let transition = Transition::SMOOTH;

        let entries: Vec<GroupEntry> = (0..count)
            .map(|i| {
                let delay = match mode {
                    GroupMode::Parallel => 0.0,
                    GroupMode::Sequential => 0.0, // Handled differently
                    GroupMode::Staggered { delay_secs } => i as f32 * delay_secs,
                };
                GroupEntry {
                    progress: Spring::from_transition(0.0, transition),
                    delay_secs: delay,
                    elapsed: 0.0,
                    started: false,
                }
            })
            .collect();

        Self {
            entries,
            mode,
            forward: true,
            triggered: false,
            stiffness: transition.stiffness,
            damping: transition.damping,
        }
    }

    /// Sets the transition timing for all animations in the group.
    pub fn with_transition(mut self, transition: Transition) -> Self {
        self.stiffness = transition.stiffness;
        self.damping = transition.damping;
        for entry in &mut self.entries {
            entry.progress = Spring::from_transition(entry.progress.value(), transition);
        }
        self
    }

    /// Triggers all animations to animate toward 1.0.
    pub fn forward(&mut self) {
        self.forward = true;
        self.triggered = true;
        for (i, entry) in self.entries.iter_mut().enumerate() {
            entry.progress.set_target(1.0);
            entry.elapsed = 0.0;
            // In Parallel and Staggered, start is based on delay
            // In Sequential, only first one starts immediately
            entry.started = match self.mode {
                GroupMode::Parallel => entry.delay_secs <= 0.0,
                GroupMode::Sequential => i == 0,
                GroupMode::Staggered { .. } => entry.delay_secs <= 0.0,
            };
        }
    }

    /// Triggers all animations to animate back toward 0.0.
    pub fn backward(&mut self) {
        self.forward = false;
        self.triggered = true;

        // For backward, we reverse the order
        let count = self.entries.len();
        for (i, entry) in self.entries.iter_mut().enumerate() {
            entry.progress.set_target(0.0);
            entry.elapsed = 0.0;

            // Reverse delays for staggered
            entry.started = match self.mode {
                GroupMode::Parallel => entry.delay_secs <= 0.0,
                GroupMode::Sequential => i == count - 1, // Last one starts first
                GroupMode::Staggered { delay_secs } => {
                    // Reverse the delay order
                    entry.delay_secs = (count - 1 - i) as f32 * delay_secs;
                    entry.delay_secs <= 0.0
                }
            };
        }
    }

    /// Resets all animations to 0.0 without animation.
    pub fn reset(&mut self) {
        self.triggered = false;
        for entry in &mut self.entries {
            entry.progress.set_value(0.0);
            entry.progress.set_target(0.0);
            entry.elapsed = 0.0;
            entry.started = false;
        }
    }

    /// Returns the progress (0.0 to 1.0) of the animation at the given index.
    ///
    /// Returns 0.0 if the index is out of bounds.
    #[inline]
    pub fn progress(&self, index: usize) -> f32 {
        self.entries
            .get(index)
            .map(|e| e.progress.value())
            .unwrap_or(0.0)
    }

    /// Returns the number of animations in the group.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if the group has no animations.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Updates all animations by the given delta time.
    ///
    /// Returns `true` if any animation is still in progress.
    pub fn update(&mut self, dt: f32) -> bool {
        if !self.triggered {
            return false;
        }

        let mut any_animating = false;

        match self.mode {
            GroupMode::Parallel | GroupMode::Staggered { .. } => {
                for entry in &mut self.entries {
                    if !entry.started {
                        entry.elapsed += dt;
                        if entry.elapsed >= entry.delay_secs {
                            entry.started = true;
                            let remaining = entry.elapsed - entry.delay_secs;
                            if remaining > 0.0 {
                                entry.progress.update(remaining);
                            }
                        }
                        any_animating = true;
                    } else {
                        entry.progress.update(dt);
                        if !entry.progress.is_settled() {
                            any_animating = true;
                        }
                    }
                }
            }
            GroupMode::Sequential => {
                // Find the first non-settled animation and update it
                let mut found_active = false;
                for entry in &mut self.entries {
                    if entry.started && !entry.progress.is_settled() {
                        entry.progress.update(dt);
                        any_animating = true;
                        found_active = true;
                        break;
                    } else if entry.started && entry.progress.is_settled() {
                        // This one is done, move to next
                        continue;
                    } else if !entry.started {
                        // Start this one
                        entry.started = true;
                        entry.progress.update(dt);
                        any_animating = true;
                        found_active = true;
                        break;
                    }
                }

                // For backward, we need to check from the end
                if !self.forward && !found_active {
                    for entry in self.entries.iter_mut().rev() {
                        if entry.started && !entry.progress.is_settled() {
                            entry.progress.update(dt);
                            any_animating = true;
                            break;
                        } else if !entry.started {
                            entry.started = true;
                            entry.progress.update(dt);
                            any_animating = true;
                            break;
                        }
                    }
                }
            }
        }

        any_animating
    }

    /// Returns whether any animation in the group is still in progress.
    pub fn is_animating(&self) -> bool {
        if !self.triggered {
            return false;
        }
        self.entries
            .iter()
            .any(|e| !e.started || !e.progress.is_settled())
    }

    /// Returns whether all animations have completed.
    pub fn is_complete(&self) -> bool {
        self.triggered && !self.is_animating()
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

    // =========================================================================
    // Interpolate tests
    // =========================================================================

    #[test]
    fn interpolate_f32() {
        let a = 0.0_f32;
        let b = 10.0_f32;

        assert_eq!(a.lerp(&b, 0.0), 0.0);
        assert_eq!(a.lerp(&b, 0.5), 5.0);
        assert_eq!(a.lerp(&b, 1.0), 10.0);
    }

    #[test]
    fn interpolate_array() {
        let a = [0.0, 0.0];
        let b = [10.0, 20.0];

        let mid = a.lerp(&b, 0.5);
        assert_eq!(mid, [5.0, 10.0]);
    }

    #[test]
    fn interpolate_color() {
        use crate::animation::Interpolate;
        let white = lumina::Color::WHITE;
        let black = lumina::Color::BLACK;

        let gray = Interpolate::lerp(&white, &black, 0.5);
        assert!((gray.r - 0.5).abs() < 0.01);
        assert!((gray.g - 0.5).abs() < 0.01);
        assert!((gray.b - 0.5).abs() < 0.01);
    }

    // =========================================================================
    // Animated<T> tests
    // =========================================================================

    #[test]
    fn animated_starts_settled() {
        let animated = Animated::new(5.0_f32);
        assert!(!animated.is_animating());
        assert_eq!(animated.value(), 5.0);
    }

    #[test]
    fn animated_animates_to_target() {
        let mut animated = Animated::new(0.0_f32);
        animated.set(1.0);

        assert!(animated.is_animating());

        // Simulate many frames
        for _ in 0..300 {
            animated.update(1.0 / 60.0);
        }

        assert!(!animated.is_animating());
        assert!((animated.value() - 1.0).abs() < 0.01);
    }

    #[test]
    fn animated_set_immediate() {
        let mut animated = Animated::new(0.0_f32);
        animated.set_immediate(1.0);

        assert!(!animated.is_animating());
        assert_eq!(animated.value(), 1.0);
    }

    #[test]
    fn animated_with_delay() {
        let mut animated = Animated::new(0.0_f32).with_delay(0.1);
        animated.set(1.0);

        // Should still be at 0 before delay
        animated.update(0.05);
        assert!((animated.value() - 0.0).abs() < 0.01);

        // After delay, should start animating
        animated.update(0.1);
        assert!(animated.value() > 0.0);
    }

    #[test]
    fn animated_interrupts_smoothly() {
        let mut animated = Animated::new(0.0_f32);
        animated.set(1.0);

        // Animate partway
        for _ in 0..30 {
            animated.update(1.0 / 60.0);
        }

        let mid = animated.value();
        assert!(mid > 0.0 && mid < 1.0);

        // Change target - should animate from current value
        animated.set(0.5);

        // First frame should be near mid (we're animating FROM mid)
        let after_interrupt = animated.value();
        assert!((after_interrupt - mid).abs() < 0.1);
    }

    #[test]
    fn animated_with_color() {
        let mut bg = Animated::new(lumina::Color::WHITE);
        bg.set(lumina::Color::BLACK);

        // Animate
        for _ in 0..300 {
            bg.update(1.0 / 60.0);
        }

        let final_color = bg.value();
        assert!(final_color.r < 0.1);
        assert!(final_color.g < 0.1);
        assert!(final_color.b < 0.1);
    }

    // =========================================================================
    // AnimationGroup tests
    // =========================================================================

    #[test]
    fn group_parallel_starts_all() {
        let mut group = AnimationGroup::new(GroupMode::Parallel, 3);
        group.forward();
        group.update(0.01);

        // All should have some progress (non-zero)
        for i in 0..3 {
            assert!(group.progress(i) > 0.0);
        }
    }

    #[test]
    fn group_sequential_one_at_a_time() {
        let mut group = AnimationGroup::new(GroupMode::Sequential, 3);
        group.forward();

        // First animation starts
        group.update(0.01);
        assert!(group.progress(0) > 0.0);
        assert_eq!(group.progress(1), 0.0);
        assert_eq!(group.progress(2), 0.0);

        // Complete first animation
        for _ in 0..300 {
            group.update(1.0 / 60.0);
        }

        // First should be done, second should be animating or done
        assert!((group.progress(0) - 1.0).abs() < 0.01);
        assert!(group.progress(1) > 0.0);
    }

    #[test]
    fn group_staggered_delays() {
        let mut group = AnimationGroup::new(GroupMode::Staggered { delay_secs: 0.1 }, 3);
        group.forward();

        // First frame - only first should have started
        group.update(0.01);
        assert!(group.progress(0) > 0.0);
        assert_eq!(group.progress(1), 0.0);
        assert_eq!(group.progress(2), 0.0);

        // After 100ms, second should start
        group.update(0.1);
        assert!(group.progress(1) > 0.0);
        assert_eq!(group.progress(2), 0.0);

        // After another 100ms, third should start
        group.update(0.1);
        assert!(group.progress(2) > 0.0);
    }

    #[test]
    fn group_is_complete() {
        let mut group = AnimationGroup::new(GroupMode::Parallel, 2);

        assert!(!group.is_animating());
        assert!(!group.is_complete());

        group.forward();
        assert!(group.is_animating());

        // Animate to completion
        for _ in 0..300 {
            group.update(1.0 / 60.0);
        }

        assert!(!group.is_animating());
        assert!(group.is_complete());
    }

    #[test]
    fn group_reset() {
        let mut group = AnimationGroup::new(GroupMode::Parallel, 2);
        group.forward();

        // Animate partway
        for _ in 0..30 {
            group.update(1.0 / 60.0);
        }

        assert!(group.progress(0) > 0.0);

        group.reset();
        assert_eq!(group.progress(0), 0.0);
        assert_eq!(group.progress(1), 0.0);
        assert!(!group.is_animating());
    }

    #[test]
    fn group_backward() {
        let mut group = AnimationGroup::new(GroupMode::Parallel, 2);

        // First go forward
        group.forward();
        for _ in 0..300 {
            group.update(1.0 / 60.0);
        }
        assert!((group.progress(0) - 1.0).abs() < 0.01);

        // Now go backward
        group.backward();
        for _ in 0..300 {
            group.update(1.0 / 60.0);
        }
        assert!(group.progress(0) < 0.01);
    }
}
