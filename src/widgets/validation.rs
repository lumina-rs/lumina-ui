//! Form validation system.
//!
//! Provides a [`ValidationRule`] trait and built-in rules for validating text
//! input values. Validation results can be `Valid`, `Error`, or `Warning`.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::validation::{Required, MinLength, ValidationRule};
//!
//! let rules: Vec<Box<dyn ValidationRule>> = vec![
//!     Box::new(Required),
//!     Box::new(MinLength(3)),
//! ];
//!
//! // Use with text_input:
//! let view = text_input(&state)
//!     .key("name")
//!     .validate(Required)
//!     .validate(MinLength(3))
//!     .build(ctx);
//! ```

/// Result of validating a text value.
#[derive(Debug, Clone, PartialEq)]
pub enum ValidationResult {
    /// The value passes validation.
    Valid,
    /// The value fails validation with an error message.
    Error(String),
    /// The value is acceptable but has a warning.
    Warning(String),
}

impl ValidationResult {
    /// Returns `true` if the result is [`Valid`](ValidationResult::Valid).
    pub fn is_valid(&self) -> bool {
        matches!(self, Self::Valid)
    }

    /// Returns `true` if the result is an [`Error`](ValidationResult::Error).
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error(_))
    }

    /// Returns `true` if the result is a [`Warning`](ValidationResult::Warning).
    pub fn is_warning(&self) -> bool {
        matches!(self, Self::Warning(_))
    }

    /// Returns the message if this is an Error or Warning, `None` if Valid.
    pub fn message(&self) -> Option<&str> {
        match self {
            Self::Valid => None,
            Self::Error(msg) | Self::Warning(msg) => Some(msg),
        }
    }
}

/// A rule that validates a text value.
///
/// Implement this trait for custom validation logic. Built-in rules are
/// provided for common patterns.
pub trait ValidationRule {
    /// Validates the given text value.
    fn validate(&self, value: &str) -> ValidationResult;
}

// =============================================================================
// Built-in Rules
// =============================================================================

/// Requires a non-empty value.
pub struct Required;

impl ValidationRule for Required {
    fn validate(&self, value: &str) -> ValidationResult {
        if value.trim().is_empty() {
            ValidationResult::Error("This field is required".into())
        } else {
            ValidationResult::Valid
        }
    }
}

/// Requires a minimum number of characters.
pub struct MinLength(pub usize);

impl ValidationRule for MinLength {
    fn validate(&self, value: &str) -> ValidationResult {
        if value.is_empty() {
            // Don't double-report with Required; skip empty values
            return ValidationResult::Valid;
        }
        let count = value.chars().count();
        if count < self.0 {
            ValidationResult::Error(format!(
                "Must be at least {} character{}",
                self.0,
                if self.0 == 1 { "" } else { "s" }
            ))
        } else {
            ValidationResult::Valid
        }
    }
}

/// Requires at most a given number of characters. Produces a warning
/// when approaching the limit (within 10% or 5 chars).
pub struct MaxLength(pub usize);

impl ValidationRule for MaxLength {
    fn validate(&self, value: &str) -> ValidationResult {
        let count = value.chars().count();
        if count > self.0 {
            ValidationResult::Error(format!(
                "Must be at most {} character{}",
                self.0,
                if self.0 == 1 { "" } else { "s" }
            ))
        } else {
            let threshold = self.0.saturating_sub((self.0 / 10).max(5));
            if count >= threshold && self.0 > 0 {
                ValidationResult::Warning(format!("{}/{} characters", count, self.0))
            } else {
                ValidationResult::Valid
            }
        }
    }
}

/// Requires the value to match a regex-like pattern.
///
/// Uses a simple character-class matcher (no regex crate dependency).
/// For complex patterns, implement [`ValidationRule`] directly.
pub struct Pattern {
    /// The pattern description shown in error messages.
    pub description: String,
    /// The predicate function that tests the value.
    pub predicate: fn(&str) -> bool,
}

impl Pattern {
    /// Creates a new pattern rule with a description and predicate.
    pub fn new(description: impl Into<String>, predicate: fn(&str) -> bool) -> Self {
        Self {
            description: description.into(),
            predicate,
        }
    }
}

impl ValidationRule for Pattern {
    fn validate(&self, value: &str) -> ValidationResult {
        if value.is_empty() {
            return ValidationResult::Valid;
        }
        if (self.predicate)(value) {
            ValidationResult::Valid
        } else {
            ValidationResult::Error(self.description.clone())
        }
    }
}

/// Validates a basic email format (contains `@` with text on both sides).
pub struct Email;

impl ValidationRule for Email {
    fn validate(&self, value: &str) -> ValidationResult {
        if value.is_empty() {
            return ValidationResult::Valid;
        }
        // Simple check: non-empty parts around a single @
        let parts: Vec<&str> = value.split('@').collect();
        if parts.len() == 2 && !parts[0].is_empty() && parts[1].contains('.') && !parts[1].starts_with('.') && !parts[1].ends_with('.') {
            ValidationResult::Valid
        } else {
            ValidationResult::Error("Enter a valid email address".into())
        }
    }
}

// =============================================================================
// Validation runner
// =============================================================================

/// Runs a list of validation rules, returning the first Error or Warning.
///
/// Errors take priority over Warnings. If all rules pass, returns `Valid`.
pub fn validate_all(value: &str, rules: &[Box<dyn ValidationRule>]) -> ValidationResult {
    let mut warning: Option<ValidationResult> = None;

    for rule in rules {
        match rule.validate(value) {
            ValidationResult::Valid => {}
            result @ ValidationResult::Error(_) => return result,
            result @ ValidationResult::Warning(_) => {
                if warning.is_none() {
                    warning = Some(result);
                }
            }
        }
    }

    warning.unwrap_or(ValidationResult::Valid)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_empty() {
        assert!(Required.validate("").is_error());
        assert!(Required.validate("   ").is_error());
    }

    #[test]
    fn required_present() {
        assert!(Required.validate("hello").is_valid());
    }

    #[test]
    fn min_length_skips_empty() {
        assert!(MinLength(3).validate("").is_valid());
    }

    #[test]
    fn min_length_too_short() {
        assert!(MinLength(3).validate("ab").is_error());
    }

    #[test]
    fn min_length_exact() {
        assert!(MinLength(3).validate("abc").is_valid());
    }

    #[test]
    fn min_length_long() {
        assert!(MinLength(3).validate("abcdef").is_valid());
    }

    #[test]
    fn max_length_within() {
        assert!(MaxLength(10).validate("hi").is_valid());
    }

    #[test]
    fn max_length_approaching() {
        let result = MaxLength(10).validate("123456789");
        assert!(result.is_warning());
    }

    #[test]
    fn max_length_exceeded() {
        assert!(MaxLength(5).validate("123456").is_error());
    }

    #[test]
    fn email_valid() {
        assert!(Email.validate("user@example.com").is_valid());
        assert!(Email.validate("a@b.c").is_valid());
    }

    #[test]
    fn email_invalid() {
        assert!(Email.validate("noatsign").is_error());
        assert!(Email.validate("@example.com").is_error());
        assert!(Email.validate("user@").is_error());
        assert!(Email.validate("user@.com").is_error());
        assert!(Email.validate("user@com.").is_error());
    }

    #[test]
    fn email_skips_empty() {
        assert!(Email.validate("").is_valid());
    }

    #[test]
    fn pattern_valid() {
        let numeric = Pattern::new("Must be numeric", |v| v.chars().all(|c| c.is_ascii_digit()));
        assert!(numeric.validate("12345").is_valid());
    }

    #[test]
    fn pattern_invalid() {
        let numeric = Pattern::new("Must be numeric", |v| v.chars().all(|c| c.is_ascii_digit()));
        let result = numeric.validate("12a45");
        assert!(result.is_error());
        assert_eq!(result.message(), Some("Must be numeric"));
    }

    #[test]
    fn pattern_skips_empty() {
        let numeric = Pattern::new("Must be numeric", |v| v.chars().all(|c| c.is_ascii_digit()));
        assert!(numeric.validate("").is_valid());
    }

    #[test]
    fn validate_all_all_pass() {
        let rules: Vec<Box<dyn ValidationRule>> = vec![
            Box::new(Required),
            Box::new(MinLength(3)),
        ];
        assert!(validate_all("hello", &rules).is_valid());
    }

    #[test]
    fn validate_all_first_error() {
        let rules: Vec<Box<dyn ValidationRule>> = vec![
            Box::new(Required),
            Box::new(MinLength(3)),
        ];
        let result = validate_all("", &rules);
        assert!(result.is_error());
        assert_eq!(result.message(), Some("This field is required"));
    }

    #[test]
    fn validate_all_error_over_warning() {
        let rules: Vec<Box<dyn ValidationRule>> = vec![
            Box::new(MaxLength(10)),  // will warn at 6+ chars
            Box::new(MinLength(20)),  // will error
        ];
        let result = validate_all("short", &rules);
        assert!(result.is_error()); // MinLength error wins over MaxLength warning
    }

    #[test]
    fn validate_all_warning_fallback() {
        let rules: Vec<Box<dyn ValidationRule>> = vec![
            Box::new(MaxLength(10)),
        ];
        let result = validate_all("123456789", &rules);
        assert!(result.is_warning());
    }

    #[test]
    fn validation_result_message() {
        assert_eq!(ValidationResult::Valid.message(), None);
        assert_eq!(
            ValidationResult::Error("oops".into()).message(),
            Some("oops")
        );
        assert_eq!(
            ValidationResult::Warning("hmm".into()).message(),
            Some("hmm")
        );
    }

    #[test]
    fn min_length_unicode() {
        // Unicode characters count as single chars
        assert!(MinLength(3).validate("日本語").is_valid());
        assert!(MinLength(4).validate("日本語").is_error());
    }
}
