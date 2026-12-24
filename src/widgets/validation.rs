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

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use lumina::{Color, Live, Role, Signal, Space, Style, View};

use crate::theme::{StyledText, TextMetrics};
use crate::widgets::collapsible::collapsible;

thread_local! {
    /// Remembers the last non-empty validation message per field key so a
    /// clearing error/warning clips its text smoothly to `0px` instead of
    /// shrinking an empty void.
    static LAST_VALIDATION_MESSAGE: RefCell<HashMap<String, (String, bool)>> =
        RefCell::new(HashMap::new());
}

/// Builds a height-animated validation message drawer beneath a form control.
///
/// While `validation` carries an error or warning, the drawer springs open to
/// reveal the message with a `4px` top gutter. When validation clears, the
/// cached last message stays mounted inside the inert `0px` drawer so closing
/// clips the text away cleanly and refills the form layout in lockstep.
pub(crate) fn validation_message_drawer(
    key: &str,
    validation: &ValidationResult,
    error_color: Color,
    warning_color: Color,
    font: TextMetrics,
) -> View {
    let open = validation.message().is_some();
    let (display_text, is_error) = if let Some(msg) = validation.message() {
        let is_err = validation.is_error();
        LAST_VALIDATION_MESSAGE.with(|cache| {
            cache
                .borrow_mut()
                .insert(key.to_string(), (msg.to_string(), is_err));
        });
        (msg.to_string(), is_err)
    } else {
        LAST_VALIDATION_MESSAGE.with(|cache| {
            cache
                .borrow()
                .get(key)
                .cloned()
                .unwrap_or_else(|| (String::new(), true))
        })
    };

    let msg_color = if is_error { error_color } else { warning_color };
    let mut message_view = View::new()
        .key(format!("{key}::message"))
        .text(&display_text)
        .typography(font)
        .text_color(msg_color)
        .style(
            Style::new()
                .padding_top(Space::Px(4.0))
                .pointer_events(false),
        );
    if open {
        let (role, live) = if is_error {
            (Role::Alert, Live::Assertive)
        } else {
            (Role::Status, Live::Polite)
        };
        message_view = message_view.role(role).live(live).label(&display_text);
    }

    collapsible(open, message_view).key(key).build()
}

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
            #[cfg(feature = "i18n")]
            if let Some(msg) = crate::i18n::try_t("lumina-validation-required") {
                return ValidationResult::Error(msg);
            }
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
            #[cfg(feature = "i18n")]
            {
                let args = crate::i18n::MessageArgs::new().with("min", self.0);
                if let Some(msg) = crate::i18n::try_t_args("lumina-validation-min-length", &args) {
                    return ValidationResult::Error(msg);
                }
            }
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
            #[cfg(feature = "i18n")]
            {
                let args = crate::i18n::MessageArgs::new().with("max", self.0);
                if let Some(msg) = crate::i18n::try_t_args("lumina-validation-max-length", &args) {
                    return ValidationResult::Error(msg);
                }
            }
            ValidationResult::Error(format!(
                "Must be at most {} character{}",
                self.0,
                if self.0 == 1 { "" } else { "s" }
            ))
        } else {
            let threshold = self.0.saturating_sub((self.0 / 10).max(5));
            if count >= threshold && self.0 > 0 {
                #[cfg(feature = "i18n")]
                {
                    let args = crate::i18n::MessageArgs::new()
                        .with("count", count)
                        .with("max", self.0);
                    if let Some(msg) =
                        crate::i18n::try_t_args("lumina-validation-max-length-warning", &args)
                    {
                        return ValidationResult::Warning(msg);
                    }
                }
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
        if is_valid_email(value) {
            ValidationResult::Valid
        } else {
            #[cfg(feature = "i18n")]
            if let Some(msg) = crate::i18n::try_t("lumina-validation-email") {
                return ValidationResult::Error(msg);
            }
            ValidationResult::Error("Enter a valid email address".into())
        }
    }
}

fn is_valid_email(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let parts: Vec<&str> = trimmed.split('@').collect();
    parts.len() == 2
        && !parts[0].is_empty()
        && parts[1].contains('.')
        && !parts[1].starts_with('.')
        && !parts[1].ends_with('.')
}

/// Validates a basic HTTP/HTTPS URL format.
pub struct Url;

impl ValidationRule for Url {
    fn validate(&self, value: &str) -> ValidationResult {
        if value.is_empty() {
            return ValidationResult::Valid;
        }
        if is_valid_url(value) {
            ValidationResult::Valid
        } else {
            #[cfg(feature = "i18n")]
            if let Some(msg) = crate::i18n::try_t("lumina-validation-url") {
                return ValidationResult::Error(msg);
            }
            ValidationResult::Error("Enter a valid URL".into())
        }
    }
}

fn is_valid_url(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.split(':').next().unwrap_or("");
    !host.is_empty()
        && (host == "localhost"
            || (host.contains('.') && !host.starts_with('.') && !host.ends_with('.')))
}

/// Validates that a numeric value (parsed from text) lies within `[min, max]`.
pub struct Range {
    /// Inclusive lower bound.
    pub min: f64,
    /// Inclusive upper bound.
    pub max: f64,
}

impl Range {
    /// Creates an inclusive numeric range rule.
    pub fn new(min: f64, max: f64) -> Self {
        Self { min, max }
    }
}

impl ValidationRule for Range {
    fn validate(&self, value: &str) -> ValidationResult {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return ValidationResult::Valid;
        }
        match trimmed.parse::<f64>() {
            Ok(n) if n.is_finite() && n >= self.min && n <= self.max => ValidationResult::Valid,
            _ => {
                #[cfg(feature = "i18n")]
                {
                    let args = crate::i18n::MessageArgs::new()
                        .with("min", self.min)
                        .with("max", self.max);
                    if let Some(msg) = crate::i18n::try_t_args("lumina-validation-range", &args) {
                        return ValidationResult::Error(msg);
                    }
                }
                ValidationResult::Error(format!("Must be between {} and {}", self.min, self.max))
            }
        }
    }
}

/// Returns whether `pattern` is a valid regular expression accepted by
/// [`RegexPattern`] and [`FieldRule::Pattern`].
pub fn is_valid_regex(pattern: &str) -> bool {
    regex_lite::Regex::new(pattern).is_ok()
}

/// Validates that a non-empty value matches a regular expression (`regex-lite`).
pub struct RegexPattern {
    pattern: String,
    compiled: Option<regex_lite::Regex>,
    message: String,
}

impl RegexPattern {
    /// Creates a regex pattern rule with an error message.
    ///
    /// Never panics on invalid regex syntax; check [`Self::is_valid_pattern`]
    /// to surface pattern syntax errors in design-time tooling.
    pub fn new(pattern: impl Into<String>, message: impl Into<String>) -> Self {
        let pattern = pattern.into();
        let compiled = regex_lite::Regex::new(&pattern).ok();
        Self {
            pattern,
            compiled,
            message: message.into(),
        }
    }

    /// Returns `true` if the pattern compiled as a valid regular expression.
    pub fn is_valid_pattern(&self) -> bool {
        self.compiled.is_some()
    }
}

impl ValidationRule for RegexPattern {
    fn validate(&self, value: &str) -> ValidationResult {
        if value.is_empty() {
            return ValidationResult::Valid;
        }
        match &self.compiled {
            Some(re) if re.is_match(value) => ValidationResult::Valid,
            Some(_) => ValidationResult::Error(if self.message.is_empty() {
                format!("Must match pattern {}", self.pattern)
            } else {
                self.message.clone()
            }),
            None => ValidationResult::Error(format!("Invalid pattern: {}", self.pattern)),
        }
    }
}

// =============================================================================
// Data-driven Form Validation Rules, Triggers & Reactive State
// =============================================================================

/// When a form input runs its validation rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ValidationTrigger {
    /// Validate on every value change.
    OnChange,
    /// Validate when the field loses focus (default), then re-validate on change
    /// once touched so fixes clear errors immediately.
    #[default]
    OnBlur,
    /// Validate only when explicitly triggered (e.g., form submit).
    OnSubmit,
}

/// Declarative, static-typed validation rule with a custom error message.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum FieldRule {
    /// Field must not be empty (or whitespace-only).
    Required {
        /// Custom error message (empty falls back to the built-in message).
        message: String,
    },
    /// Field must contain at least `min` Unicode scalar values (empty skips).
    MinLength {
        /// Minimum character count.
        min: usize,
        /// Custom error message (empty falls back to the built-in message).
        message: String,
    },
    /// Field must contain at most `max` Unicode scalar values.
    MaxLength {
        /// Maximum character count.
        max: usize,
        /// Custom error message (empty falls back to the built-in message).
        message: String,
    },
    /// Non-empty field must match the regular expression `pattern`.
    Pattern {
        /// Regular expression pattern string.
        pattern: String,
        /// Custom error message (empty falls back to the built-in message).
        message: String,
    },
    /// Non-empty field must look like an email address.
    Email {
        /// Custom error message (empty falls back to the built-in message).
        message: String,
    },
    /// Non-empty field must look like an HTTP/HTTPS URL.
    Url {
        /// Custom error message (empty falls back to the built-in message).
        message: String,
    },
    /// Non-empty field must parse as a finite number within `[min, max]`.
    Range {
        /// Inclusive lower bound.
        min: f64,
        /// Inclusive upper bound.
        max: f64,
        /// Custom error message (empty falls back to the built-in message).
        message: String,
    },
}

impl FieldRule {
    /// Requires a non-empty value.
    pub fn required(message: impl Into<String>) -> Self {
        Self::Required {
            message: message.into(),
        }
    }

    /// Requires at least `min` characters.
    pub fn min_length(min: usize, message: impl Into<String>) -> Self {
        Self::MinLength {
            min,
            message: message.into(),
        }
    }

    /// Requires at most `max` characters.
    pub fn max_length(max: usize, message: impl Into<String>) -> Self {
        Self::MaxLength {
            max,
            message: message.into(),
        }
    }

    /// Requires matching the given regular expression.
    pub fn pattern(pattern: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Pattern {
            pattern: pattern.into(),
            message: message.into(),
        }
    }

    /// Requires a valid email address.
    pub fn email(message: impl Into<String>) -> Self {
        Self::Email {
            message: message.into(),
        }
    }

    /// Requires a valid HTTP/HTTPS URL.
    pub fn url(message: impl Into<String>) -> Self {
        Self::Url {
            message: message.into(),
        }
    }

    /// Requires a numeric value in `[min, max]`.
    pub fn range(min: f64, max: f64, message: impl Into<String>) -> Self {
        Self::Range {
            min,
            max,
            message: message.into(),
        }
    }
}

impl ValidationRule for FieldRule {
    fn validate(&self, value: &str) -> ValidationResult {
        let or_default = |custom: &str, fallback: String| {
            if custom.is_empty() {
                fallback
            } else {
                custom.to_string()
            }
        };
        match self {
            Self::Required { message } => {
                if value.trim().is_empty() {
                    ValidationResult::Error(or_default(message, "This field is required".into()))
                } else {
                    ValidationResult::Valid
                }
            }
            Self::MinLength { min, message } => {
                if value.is_empty() {
                    return ValidationResult::Valid;
                }
                if value.chars().count() < *min {
                    ValidationResult::Error(or_default(
                        message,
                        format!(
                            "Must be at least {} character{}",
                            min,
                            if *min == 1 { "" } else { "s" }
                        ),
                    ))
                } else {
                    ValidationResult::Valid
                }
            }
            Self::MaxLength { max, message } => {
                if value.chars().count() > *max {
                    ValidationResult::Error(or_default(
                        message,
                        format!(
                            "Must be at most {} character{}",
                            max,
                            if *max == 1 { "" } else { "s" }
                        ),
                    ))
                } else {
                    ValidationResult::Valid
                }
            }
            Self::Pattern { pattern, message } => {
                RegexPattern::new(pattern, message).validate(value)
            }
            Self::Email { message } => {
                if value.is_empty() || is_valid_email(value) {
                    ValidationResult::Valid
                } else {
                    ValidationResult::Error(or_default(
                        message,
                        "Enter a valid email address".into(),
                    ))
                }
            }
            Self::Url { message } => {
                if value.is_empty() || is_valid_url(value) {
                    ValidationResult::Valid
                } else {
                    ValidationResult::Error(or_default(message, "Enter a valid URL".into()))
                }
            }
            Self::Range { min, max, message } => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return ValidationResult::Valid;
                }
                match trimmed.parse::<f64>() {
                    Ok(n) if n.is_finite() && n >= *min && n <= *max => ValidationResult::Valid,
                    _ => ValidationResult::Error(or_default(
                        message,
                        format!("Must be between {min} and {max}"),
                    )),
                }
            }
        }
    }
}

/// Evaluates a slice of [`FieldRule`]s in order, returning the first error or
/// warning, or [`ValidationResult::Valid`] if every rule passes.
pub fn evaluate_rules(value: &str, rules: &[FieldRule]) -> ValidationResult {
    let mut warning: Option<ValidationResult> = None;
    for rule in rules {
        match rule.validate(value) {
            ValidationResult::Valid => {}
            err @ ValidationResult::Error(_) => return err,
            warn @ ValidationResult::Warning(_) => {
                if warning.is_none() {
                    warning = Some(warn);
                }
            }
        }
    }
    warning.unwrap_or(ValidationResult::Valid)
}

/// Reactive validation state for a form or screen.
///
/// Tracks per-field [`ValidationResult`]s in a [`Signal`] so widgets reading
/// [`Self::result`] rebuild automatically when errors appear or clear, plus
/// per-field touched state for [`ValidationTrigger::OnBlur`].
#[derive(Clone)]
pub struct ValidationState {
    results: Signal<HashMap<String, ValidationResult>>,
    touched: Rc<RefCell<HashSet<String>>>,
}

impl Default for ValidationState {
    fn default() -> Self {
        Self::new()
    }
}

impl ValidationState {
    /// Creates an empty validation state with all fields valid and untouched.
    pub fn new() -> Self {
        Self {
            results: Signal::new(HashMap::new()),
            touched: Rc::new(RefCell::new(HashSet::new())),
        }
    }

    /// Reads the current validation result for `field` reactively.
    pub fn result(&self, field: &str) -> ValidationResult {
        self.results
            .get()
            .get(field)
            .cloned()
            .unwrap_or(ValidationResult::Valid)
    }

    /// Reads the current validation result for `field` without subscribing.
    pub fn result_untracked(&self, field: &str) -> ValidationResult {
        self.results
            .get_untracked()
            .get(field)
            .cloned()
            .unwrap_or(ValidationResult::Valid)
    }

    /// Sets the validation result for `field`, notifying subscribers only when
    /// the stored result actually changes.
    pub fn set(&self, field: &str, result: ValidationResult) {
        let mut map = self.results.get_untracked();
        let changed = match &result {
            ValidationResult::Valid => map.remove(field).is_some(),
            _ => {
                map.get(field) != Some(&result) && {
                    map.insert(field.to_string(), result);
                    true
                }
            }
        };
        if changed {
            self.results.set(map);
        }
    }

    /// Clears a single field's validation result and touched status.
    pub fn clear_field(&self, field: &str) {
        self.touched.borrow_mut().remove(field);
        self.set(field, ValidationResult::Valid);
    }

    /// Clears all validation results and touched flags.
    pub fn clear(&self) {
        self.touched.borrow_mut().clear();
        if !self.results.get_untracked().is_empty() {
            self.results.set(HashMap::new());
        }
    }

    /// Handles an input value change according to `trigger`.
    ///
    /// - [`ValidationTrigger::OnChange`]: validates immediately.
    /// - [`ValidationTrigger::OnBlur`]: re-validates only after the field has
    ///   been blurred or submitted once, so fixes clear errors as the user types.
    /// - [`ValidationTrigger::OnSubmit`]: no-op until submit.
    pub fn on_change(
        &self,
        field: &str,
        trigger: ValidationTrigger,
        value: &str,
        rules: &[FieldRule],
    ) {
        match trigger {
            ValidationTrigger::OnChange => {
                self.touched.borrow_mut().insert(field.to_string());
                self.set(field, evaluate_rules(value, rules));
            }
            ValidationTrigger::OnBlur => {
                if self.touched.borrow().contains(field) {
                    self.set(field, evaluate_rules(value, rules));
                }
            }
            ValidationTrigger::OnSubmit => {}
        }
    }

    /// Handles an input blur event according to `trigger`.
    pub fn on_blur(
        &self,
        field: &str,
        trigger: ValidationTrigger,
        value: &str,
        rules: &[FieldRule],
    ) {
        if trigger == ValidationTrigger::OnBlur {
            self.touched.borrow_mut().insert(field.to_string());
            self.set(field, evaluate_rules(value, rules));
        }
    }

    /// Unconditionally validates `field` (for submit / form-level validation),
    /// records the result, and returns `true` when there is no error.
    pub fn validate_field(&self, field: &str, value: &str, rules: &[FieldRule]) -> bool {
        self.touched.borrow_mut().insert(field.to_string());
        let res = evaluate_rules(value, rules);
        let ok = !res.is_error();
        self.set(field, res);
        ok
    }

    /// Returns `true` when no tracked field currently holds an error.
    pub fn is_valid(&self) -> bool {
        !self.has_errors()
    }

    /// Returns `true` when at least one tracked field holds an error.
    pub fn has_errors(&self) -> bool {
        self.results.get().values().any(ValidationResult::is_error)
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
        let rules: Vec<Box<dyn ValidationRule>> = vec![Box::new(Required), Box::new(MinLength(3))];
        assert!(validate_all("hello", &rules).is_valid());
    }

    #[test]
    fn validate_all_first_error() {
        let rules: Vec<Box<dyn ValidationRule>> = vec![Box::new(Required), Box::new(MinLength(3))];
        let result = validate_all("", &rules);
        assert!(result.is_error());
        assert_eq!(result.message(), Some("This field is required"));
    }

    #[test]
    fn validate_all_error_over_warning() {
        let rules: Vec<Box<dyn ValidationRule>> = vec![
            Box::new(MaxLength(10)), // will warn at 6+ chars
            Box::new(MinLength(20)), // will error
        ];
        let result = validate_all("short", &rules);
        assert!(result.is_error()); // MinLength error wins over MaxLength warning
    }

    #[test]
    fn validate_all_warning_fallback() {
        let rules: Vec<Box<dyn ValidationRule>> = vec![Box::new(MaxLength(10))];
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

    #[test]
    fn url_validation() {
        assert!(Url.validate("").is_valid());
        assert!(Url.validate("https://example.com").is_valid());
        assert!(Url.validate("http://localhost:8080/api").is_valid());
        assert!(Url.validate("ftp://example.com").is_error());
        assert!(Url.validate("not a url").is_error());
        assert!(Url.validate("https://").is_error());
        assert!(Url.validate("https://.com").is_error());
    }

    #[test]
    fn range_validation() {
        let r = Range::new(1.0, 100.0);
        assert!(r.validate("").is_valid());
        assert!(r.validate("1").is_valid());
        assert!(r.validate("50.5").is_valid());
        assert!(r.validate("100").is_valid());
        assert!(r.validate("0.9").is_error());
        assert!(r.validate("101").is_error());
        assert!(r.validate("abc").is_error());
    }

    #[test]
    fn regex_pattern_validation() {
        let re = RegexPattern::new(r"^[A-Z]{2}\d{4}$", "Use 2 letters + 4 digits");
        assert!(re.is_valid_pattern());
        assert!(re.validate("").is_valid());
        assert!(re.validate("AB1234").is_valid());
        let err = re.validate("ab12");
        assert_eq!(err.message(), Some("Use 2 letters + 4 digits"));

        let bad = RegexPattern::new("[unclosed", "oops");
        assert!(!bad.is_valid_pattern());
        assert!(!is_valid_regex("[unclosed"));
        assert!(is_valid_regex(r"^\S+@\S+\.\S+$"));
        assert!(bad.validate("anything").is_error());
    }

    #[test]
    fn field_rules_custom_messages_and_ordering() {
        let rules = vec![
            FieldRule::required("Email is required"),
            FieldRule::email("Bad email"),
        ];
        assert_eq!(
            evaluate_rules("", &rules),
            ValidationResult::Error("Email is required".into())
        );
        assert_eq!(
            evaluate_rules("nope", &rules),
            ValidationResult::Error("Bad email".into())
        );
        assert_eq!(evaluate_rules("a@b.co", &rules), ValidationResult::Valid);
    }

    #[test]
    fn validation_state_respects_triggers() {
        let state = ValidationState::new();
        let rules = vec![
            FieldRule::required("Required"),
            FieldRule::min_length(3, "Too short"),
        ];

        // OnBlur: typing before blur does not show errors.
        state.on_change("name", ValidationTrigger::OnBlur, "a", &rules);
        assert!(state.result_untracked("name").is_valid());

        // Blur triggers validation.
        state.on_blur("name", ValidationTrigger::OnBlur, "a", &rules);
        assert_eq!(state.result_untracked("name").message(), Some("Too short"));

        // Once touched, typing clears the error live.
        state.on_change("name", ValidationTrigger::OnBlur, "alice", &rules);
        assert!(state.result_untracked("name").is_valid());

        // OnSubmit: neither change nor blur triggers errors.
        state.on_change("code", ValidationTrigger::OnSubmit, "", &rules);
        state.on_blur("code", ValidationTrigger::OnSubmit, "", &rules);
        assert!(state.result_untracked("code").is_valid());
        assert!(!state.validate_field("code", "", &rules));
        assert_eq!(state.result_untracked("code").message(), Some("Required"));
        assert!(state.has_errors());
        assert!(state.validate_field("code", "abc", &rules));
        assert!(state.is_valid());

        // OnChange validates immediately.
        state.on_change("bio", ValidationTrigger::OnChange, "x", &rules);
        assert_eq!(state.result_untracked("bio").message(), Some("Too short"));
    }

    #[test]
    fn validation_message_drawer_animates_open_and_clips_on_clear() {
        use lumina::{InteractionContext, Rect, ViewTree};

        struct FixedText;
        impl lumina::TextMeasurer for FixedText {
            fn measure_text(
                &mut self,
                text: &str,
                _: f32,
                _: f32,
                _: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                if text.is_empty() {
                    (0.0, 0.0)
                } else {
                    (text.len() as f32 * 7.0, 16.0)
                }
            }
        }

        const DT: f32 = 1.0 / 60.0;
        let build_scene = |result: ValidationResult| {
            crate::widgets::reset_widget_keys();
            let font = crate::theme::ThemeContext::current_theme()
                .text_style(crate::theme::TextTier::Caption);
            let drawer = validation_message_drawer(
                "val-drawer-test",
                &result,
                Color::RED,
                Color::rgb(230, 180, 0),
                font,
            );
            View::new()
                .style(
                    Style::new()
                        .column()
                        .gap(Space::Px(0.0))
                        .width(260.0)
                        .height(120.0),
                )
                .children(vec![
                    drawer,
                    View::new()
                        .key("next-field")
                        .style(Style::new().width_percent(100.0).height(32.0)),
                ])
        };

        let bounds = |tree: &ViewTree, key: &str| -> Rect { tree.view_by_key(key).expect(key).1 };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build_scene(ValidationResult::Valid)).expect("tree");
        ctx.layout_frame(&mut tree, 260.0, 120.0, DT, &mut FixedText)
            .expect("valid layout");
        assert_eq!(bounds(&tree, "val-drawer-test").height, 0.0);
        assert_eq!(bounds(&tree, "next-field").y, 0.0);

        // Trigger error: drawer springs open and pushes next-field down smoothly.
        tree.set_root(build_scene(ValidationResult::Error(
            "Required field".into(),
        )))
        .expect("error root");
        ctx.layout_frame(&mut tree, 260.0, 120.0, DT, &mut FixedText)
            .expect("open frame");
        assert!(tree.has_animating_sizes());
        let open_mid = bounds(&tree, "val-drawer-test").height;
        assert!(
            open_mid > 0.0 && open_mid < 20.0,
            "expected mid-flight open height, got {open_mid}"
        );
        assert!(
            (bounds(&tree, "next-field").y - open_mid).abs() < 0.5,
            "next field must stay flush below animating validation drawer"
        );

        for _ in 0..90 {
            ctx.layout_frame(&mut tree, 260.0, 120.0, DT, &mut FixedText)
                .expect("settle open");
        }
        let open_settled = bounds(&tree, "val-drawer-test").height;
        assert!(
            (open_settled - 20.0).abs() < 0.5,
            "settled open height should match 16px text + 4px top gutter, got {open_settled}"
        );

        // Clear error: cached message stays inside the inert drawer while clipping smoothly to 0.
        let cleared = build_scene(ValidationResult::Valid);
        let drawer_view = &cleared.child_views()[0];
        assert!(drawer_view.a11y().hidden);
        assert_eq!(
            drawer_view.child_views()[0].child_views()[0]
                .text_content()
                .expect("cached message")
                .text,
            "Required field"
        );

        tree.set_root(cleared).expect("clear root");
        ctx.layout_frame(&mut tree, 260.0, 120.0, DT, &mut FixedText)
            .expect("close frame");
        assert!(tree.has_animating_sizes());
        let close_mid = bounds(&tree, "val-drawer-test").height;
        assert!(
            close_mid > 0.0 && close_mid < open_settled,
            "expected mid-flight close height, got {close_mid}"
        );

        for _ in 0..90 {
            ctx.layout_frame(&mut tree, 260.0, 120.0, DT, &mut FixedText)
                .expect("settle close");
        }
        assert!(bounds(&tree, "val-drawer-test").height < 0.5);
        assert!(bounds(&tree, "next-field").y < 0.5);
    }
}
