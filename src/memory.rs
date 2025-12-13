//! Memory utilities for embedded and performance-critical applications.
//!
//! This module provides allocation-conscious data structures for use in embedded
//! systems or when predictable memory usage is required.
//!
//! # Static Buffers
//!
//! For embedded systems with fixed UI layouts, use static buffers to minimize
//! heap allocations:
//!
//! ```ignore
//! use lumina_widgets::memory::StaticVec;
//!
//! // Pre-allocated buffer for up to 100 quads
//! let mut buffer: StaticVec<u32> = StaticVec::with_capacity(100);
//!
//! buffer.push(42);
//! buffer.push(100);
//!
//! // Render using the slice
//! let items = buffer.as_slice();
//!
//! // Clear for next frame (keeps capacity, no reallocation)
//! buffer.clear();
//! ```
//!
//! # When to Use
//!
//! - **Embedded systems**: Predictable memory, pre-allocated at startup
//! - **Real-time UIs**: Avoid allocation jitter during rendering
//! - **Memory-constrained**: Know your exact memory budget

use core::fmt;

/// Error returned when a static buffer is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferFullError;

impl fmt::Display for BufferFullError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "static buffer is full")
    }
}

impl std::error::Error for BufferFullError {}

/// A pre-allocated vector that doesn't grow beyond its initial capacity.
///
/// Unlike `Vec`, this buffer will return an error when full instead of
/// reallocating. This makes memory usage predictable for embedded systems.
///
/// # Example
///
/// ```ignore
/// use lumina_widgets::memory::StaticVec;
///
/// // Pre-allocate for up to 50 items
/// let mut buffer: StaticVec<u32> = StaticVec::with_capacity(50);
///
/// // Push items (no allocation after initial creation)
/// buffer.push(42);
/// buffer.push(100);
///
/// // Access as slice
/// assert_eq!(buffer.as_slice(), &[42, 100]);
///
/// // Clear for reuse (keeps capacity)
/// buffer.clear();
/// assert!(buffer.is_empty());
/// ```
#[derive(Clone)]
pub struct StaticVec<T> {
    data: Vec<T>,
    capacity: usize,
}

impl<T> StaticVec<T> {
    /// Create a new buffer with the given capacity.
    ///
    /// The buffer will never grow beyond this capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            data: Vec::with_capacity(capacity),
            capacity,
        }
    }

    /// Push an item to the buffer.
    ///
    /// Returns `Err(BufferFullError)` if the buffer is at capacity.
    #[inline]
    pub fn push(&mut self, value: T) -> Result<(), BufferFullError> {
        if self.data.len() >= self.capacity {
            return Err(BufferFullError);
        }
        self.data.push(value);
        Ok(())
    }

    /// Push an item, ignoring if the buffer is full.
    ///
    /// This is useful in embedded contexts where dropping items
    /// is preferable to error handling.
    #[inline]
    pub fn push_or_drop(&mut self, value: T) {
        if self.data.len() < self.capacity {
            self.data.push(value);
        }
    }

    /// Try to push an item, returning it if the buffer is full.
    #[inline]
    pub fn try_push(&mut self, value: T) -> Option<T> {
        if self.data.len() >= self.capacity {
            Some(value)
        } else {
            self.data.push(value);
            None
        }
    }

    /// Clear the buffer, keeping capacity.
    ///
    /// This is efficient - it just resets the length without deallocating.
    #[inline]
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Get the current number of items in the buffer.
    #[inline]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Check if the buffer is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Check if the buffer is full.
    #[inline]
    pub fn is_full(&self) -> bool {
        self.data.len() >= self.capacity
    }

    /// Get the maximum capacity.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Get remaining space in the buffer.
    #[inline]
    pub fn remaining(&self) -> usize {
        self.capacity.saturating_sub(self.data.len())
    }

    /// Get a slice of the current contents.
    #[inline]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Get a mutable slice of the current contents.
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Get a reference to an item by index.
    #[inline]
    pub fn get(&self, index: usize) -> Option<&T> {
        self.data.get(index)
    }

    /// Get a mutable reference to an item by index.
    #[inline]
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.data.get_mut(index)
    }

    /// Pop the last item from the buffer.
    #[inline]
    pub fn pop(&mut self) -> Option<T> {
        self.data.pop()
    }

    /// Iterate over the items.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.data.iter()
    }

    /// Iterate mutably over the items.
    #[inline]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.data.iter_mut()
    }

    /// Extend from an iterator, stopping when full.
    pub fn extend_until_full<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for item in iter {
            if self.push(item).is_err() {
                break;
            }
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for StaticVec<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StaticVec")
            .field("len", &self.data.len())
            .field("capacity", &self.capacity)
            .field("data", &self.data)
            .finish()
    }
}

impl<T> Default for StaticVec<T> {
    fn default() -> Self {
        Self::with_capacity(0)
    }
}

/// Type alias for backwards compatibility and documentation clarity.
pub type StaticBuffer<T> = StaticVec<T>;

/// Render output using pre-allocated buffers for predictable memory usage.
///
/// This is the embedded-friendly alternative to `WidgetRenderOutput` that uses
/// fixed-capacity buffers instead of growable `Vec`s.
///
/// # Example
///
/// ```ignore
/// use lumina_widgets::memory::StaticRenderOutput;
/// use lumina::{QuadInstance, TextInstance};
///
/// // Output buffer for up to 200 quads and 50 text instances
/// let mut output = StaticRenderOutput::new(200, 50);
///
/// output.push_quad(QuadInstance::default());
///
/// // Use for rendering
/// let quads = output.quads();
/// let text = output.text();
///
/// // Clear for next frame (keeps capacity)
/// output.clear();
/// ```
#[derive(Clone)]
pub struct StaticRenderOutput {
    quads: StaticVec<lumina::QuadInstance>,
    text: StaticVec<lumina::TextInstance>,
}

impl StaticRenderOutput {
    /// Create a new render output with the given capacities.
    ///
    /// # Arguments
    ///
    /// * `quad_capacity` - Maximum number of quad instances
    /// * `text_capacity` - Maximum number of text instances
    pub fn new(quad_capacity: usize, text_capacity: usize) -> Self {
        Self {
            quads: StaticVec::with_capacity(quad_capacity),
            text: StaticVec::with_capacity(text_capacity),
        }
    }

    /// Create with default capacities suitable for simple UIs.
    ///
    /// Default: 256 quads, 128 text instances.
    pub fn with_defaults() -> Self {
        Self::new(256, 128)
    }

    /// Push a quad instance.
    ///
    /// Returns `Err(BufferFullError)` if the quad buffer is full.
    #[inline]
    pub fn push_quad(&mut self, quad: lumina::QuadInstance) -> Result<(), BufferFullError> {
        self.quads.push(quad)
    }

    /// Push a quad instance, dropping it if the buffer is full.
    #[inline]
    pub fn push_quad_or_drop(&mut self, quad: lumina::QuadInstance) {
        self.quads.push_or_drop(quad);
    }

    /// Push a text instance.
    ///
    /// Returns `Err(BufferFullError)` if the text buffer is full.
    #[inline]
    pub fn push_text(&mut self, text: lumina::TextInstance) -> Result<(), BufferFullError> {
        self.text.push(text)
    }

    /// Push a text instance, dropping it if the buffer is full.
    #[inline]
    pub fn push_text_or_drop(&mut self, text: lumina::TextInstance) {
        self.text.push_or_drop(text);
    }

    /// Get the quad instances as a slice.
    #[inline]
    pub fn quads(&self) -> &[lumina::QuadInstance] {
        self.quads.as_slice()
    }

    /// Get the text instances as a slice.
    #[inline]
    pub fn text(&self) -> &[lumina::TextInstance] {
        self.text.as_slice()
    }

    /// Clear both buffers for the next frame.
    ///
    /// This keeps capacity - no reallocation occurs.
    #[inline]
    pub fn clear(&mut self) {
        self.quads.clear();
        self.text.clear();
    }

    /// Check if both buffers are empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.quads.is_empty() && self.text.is_empty()
    }

    /// Get the number of quads.
    #[inline]
    pub fn quad_count(&self) -> usize {
        self.quads.len()
    }

    /// Get the number of text instances.
    #[inline]
    pub fn text_count(&self) -> usize {
        self.text.len()
    }

    /// Get remaining quad capacity.
    #[inline]
    pub fn quad_remaining(&self) -> usize {
        self.quads.remaining()
    }

    /// Get remaining text capacity.
    #[inline]
    pub fn text_remaining(&self) -> usize {
        self.text.remaining()
    }

    /// Extend from a standard `WidgetRenderOutput`.
    ///
    /// This allows mixing dynamic and static rendering paths.
    /// Items that don't fit are dropped.
    pub fn extend_from(&mut self, output: &crate::widget::WidgetRenderOutput) {
        for quad in &output.quads {
            self.quads.push_or_drop(*quad);
        }
        for text in &output.text {
            self.text.push_or_drop(*text);
        }
    }

    /// Extend from a standard `WidgetRenderOutput`, returning error if any items dropped.
    pub fn try_extend_from(&mut self, output: &crate::widget::WidgetRenderOutput) -> Result<(), BufferFullError> {
        for quad in &output.quads {
            self.quads.push(*quad)?;
        }
        for text in &output.text {
            self.text.push(*text)?;
        }
        Ok(())
    }
}

impl Default for StaticRenderOutput {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl fmt::Debug for StaticRenderOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StaticRenderOutput")
            .field("quads", &format_args!("{}/{}", self.quads.len(), self.quads.capacity()))
            .field("text", &format_args!("{}/{}", self.text.len(), self.text.capacity()))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_vec_new_is_empty() {
        let buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        assert!(buffer.is_empty());
        assert_eq!(buffer.len(), 0);
        assert_eq!(buffer.capacity(), 10);
    }

    #[test]
    fn static_vec_push_increments_len() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        buffer.push(42).unwrap();
        assert_eq!(buffer.len(), 1);
        assert!(!buffer.is_empty());
    }

    #[test]
    fn static_vec_push_stores_value() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        buffer.push(42).unwrap();
        buffer.push(100).unwrap();
        assert_eq!(buffer.as_slice(), &[42, 100]);
    }

    #[test]
    fn static_vec_push_fails_when_full() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(2);
        buffer.push(1).unwrap();
        buffer.push(2).unwrap();
        assert!(buffer.is_full());
        assert_eq!(buffer.push(3), Err(BufferFullError));
    }

    #[test]
    fn static_vec_clear_resets_len() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        buffer.push(1).unwrap();
        buffer.push(2).unwrap();
        buffer.clear();
        assert!(buffer.is_empty());
        assert_eq!(buffer.len(), 0);
    }

    #[test]
    fn static_vec_clear_allows_reuse() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(2);
        buffer.push(1).unwrap();
        buffer.push(2).unwrap();
        assert!(buffer.is_full());

        buffer.clear();
        buffer.push(3).unwrap();
        assert_eq!(buffer.as_slice(), &[3]);
    }

    #[test]
    fn static_vec_get_returns_value() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        buffer.push(42).unwrap();
        assert_eq!(buffer.get(0), Some(&42));
        assert_eq!(buffer.get(1), None);
    }

    #[test]
    fn static_vec_get_mut_allows_modification() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        buffer.push(42).unwrap();
        *buffer.get_mut(0).unwrap() = 100;
        assert_eq!(buffer.get(0), Some(&100));
    }

    #[test]
    fn static_vec_pop_removes_last() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        buffer.push(1).unwrap();
        buffer.push(2).unwrap();
        assert_eq!(buffer.pop(), Some(2));
        assert_eq!(buffer.len(), 1);
        assert_eq!(buffer.pop(), Some(1));
        assert_eq!(buffer.pop(), None);
    }

    #[test]
    fn static_vec_remaining_tracks_space() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(5);
        assert_eq!(buffer.remaining(), 5);
        buffer.push(1).unwrap();
        assert_eq!(buffer.remaining(), 4);
        buffer.push(2).unwrap();
        buffer.push(3).unwrap();
        assert_eq!(buffer.remaining(), 2);
    }

    #[test]
    fn static_vec_iter_yields_items() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(10);
        buffer.push(1).unwrap();
        buffer.push(2).unwrap();
        buffer.push(3).unwrap();

        let sum: u32 = buffer.iter().sum();
        assert_eq!(sum, 6);
    }

    #[test]
    fn static_vec_try_push_returns_value_when_full() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(1);
        assert_eq!(buffer.try_push(1), None); // Success
        assert_eq!(buffer.try_push(2), Some(2)); // Full, returns value
    }

    #[test]
    fn static_vec_zero_capacity() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(0);
        assert!(buffer.is_full());
        assert!(buffer.is_empty());
        assert_eq!(buffer.push(1), Err(BufferFullError));
    }

    #[test]
    fn static_vec_push_or_drop_succeeds_when_space() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(2);
        buffer.push_or_drop(1);
        buffer.push_or_drop(2);
        assert_eq!(buffer.as_slice(), &[1, 2]);
    }

    #[test]
    fn static_vec_push_or_drop_drops_when_full() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(1);
        buffer.push_or_drop(1);
        buffer.push_or_drop(2); // Dropped silently
        assert_eq!(buffer.as_slice(), &[1]);
    }

    #[test]
    fn static_vec_extend_until_full() {
        let mut buffer: StaticVec<u32> = StaticVec::with_capacity(3);
        buffer.extend_until_full(vec![1, 2, 3, 4, 5]);
        assert_eq!(buffer.as_slice(), &[1, 2, 3]);
    }

    #[test]
    fn static_render_output_new_is_empty() {
        let output = StaticRenderOutput::new(100, 50);
        assert!(output.is_empty());
        assert_eq!(output.quad_count(), 0);
        assert_eq!(output.text_count(), 0);
    }

    #[test]
    fn static_render_output_clear_resets_both() {
        let mut output = StaticRenderOutput::new(100, 50);
        output.push_quad(lumina::QuadInstance::new()).unwrap();
        output.push_text(lumina::TextInstance::new([0.0, 0.0], [10.0, 10.0], [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0])).unwrap();

        output.clear();
        assert!(output.is_empty());
    }

    #[test]
    fn static_render_output_tracks_remaining() {
        let mut output = StaticRenderOutput::new(10, 5);
        assert_eq!(output.quad_remaining(), 10);
        assert_eq!(output.text_remaining(), 5);

        output.push_quad(lumina::QuadInstance::new()).unwrap();
        assert_eq!(output.quad_remaining(), 9);
    }
}
