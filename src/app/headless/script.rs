//! Scripted input actions and zero-dependency JSON script parser for headless
//! runs (`--script <path>`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use lumina::{Key, Modifiers};

use super::SnapError;

/// A scripted action executed during a headless run (`--script` or
/// [`SnapConfig::script`](super::SnapConfig::script)).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ScriptAction {
    /// Moves the pointer to logical coordinates `(x, y)`.
    Move {
        /// Logical X coordinate.
        x: f32,
        /// Logical Y coordinate.
        y: f32,
    },
    /// Presses a pointer button (`0` = left, `1` = right, `2` = middle).
    /// When `x`/`y` are `None`, uses the last pointer position.
    Press {
        /// Optional logical X coordinate.
        x: Option<f32>,
        /// Optional logical Y coordinate.
        y: Option<f32>,
        /// Pointer button (`0` = left, `1` = right, `2` = middle).
        button: u8,
    },
    /// Releases a pointer button at `(x, y)` or the last pointer position.
    Release {
        /// Optional logical X coordinate.
        x: Option<f32>,
        /// Optional logical Y coordinate.
        y: Option<f32>,
        /// Pointer button (`0` = left, `1` = right, `2` = middle).
        button: u8,
    },
    /// Moves (if coordinates are given), presses, steps one frame, and releases.
    Click {
        /// Optional logical X coordinate.
        x: Option<f32>,
        /// Optional logical Y coordinate.
        y: Option<f32>,
        /// Pointer button (`0` = left, `1` = right, `2` = middle).
        button: u8,
    },
    /// Finds a laid-out view by its `.key(...)` and clicks its center.
    ClickKey {
        /// View key to locate (searches topmost active overlays first).
        key: String,
        /// Pointer button (`0` = left, `1` = right, `2` = middle).
        button: u8,
    },
    /// Finds a laid-out view by its accessibility `.label(...)` or text content
    /// and clicks its center.
    ClickLabel {
        /// Label or text to locate (searches topmost active overlays first).
        label: String,
        /// Pointer button (`0` = left, `1` = right, `2` = middle).
        button: u8,
    },
    /// Interpolates pointer motion from the current position to `(x, y)` over
    /// `steps` virtual frames while holding `button`.
    Drag {
        /// Target logical X coordinate.
        x: f32,
        /// Target logical Y coordinate.
        y: f32,
        /// Number of intermediate motion frames (`>= 1`).
        steps: u32,
        /// Pointer button (`0` = left, `1` = right, `2` = middle).
        button: u8,
    },
    /// Presses and releases a key with optional modifiers.
    Key {
        /// Physical/logical key to dispatch.
        key: Key,
        /// Modifier keys held during the press.
        modifiers: Modifiers,
    },
    /// Types UTF-8 text into the currently focused view via character key events.
    Type {
        /// Text string to type.
        text: String,
    },
    /// Dispatches a scroll wheel event at `(x, y)` or the last pointer position.
    Scroll {
        /// Optional logical X coordinate.
        x: Option<f32>,
        /// Optional logical Y coordinate.
        y: Option<f32>,
        /// Horizontal scroll delta.
        dx: f32,
        /// Vertical scroll delta (positive = up, negative = down).
        dy: f32,
    },
    /// Resizes the headless viewport to `width × height` logical pixels.
    Resize {
        /// New logical viewport width.
        width: u32,
        /// New logical viewport height.
        height: u32,
    },
    /// Advances the virtual clock by `duration`.
    Wait {
        /// Virtual time to simulate.
        duration: Duration,
    },
    /// Renders and atomically writes a PNG snapshot at this point in the script.
    Snap {
        /// Output PNG path.
        path: PathBuf,
    },
    /// Writes the laid-out element and accessibility tree JSON at this point.
    Tree {
        /// Output JSON path.
        path: PathBuf,
    },
}

/// Loads and parses a JSON script file from disk.
///
/// Relative `snap` / `tree` paths inside the script resolve against the script
/// file's parent directory.
pub(crate) fn load_script_file(path: &Path) -> Result<Vec<ScriptAction>, SnapError> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| SnapError::Script(format!("could not read script {}: {e}", path.display())))?;
    parse_script_json(&raw, path.parent())
}

/// Parses a JSON script string (either a top-level array of action objects or
/// `{"actions": [...]}`).
pub(crate) fn parse_script_json(
    src: &str,
    base_dir: Option<&Path>,
) -> Result<Vec<ScriptAction>, SnapError> {
    let root = JsonParser::new(src).parse_root()?;
    let items = match root {
        JsonValue::Array(arr) => arr,
        JsonValue::Object(mut map) => match map.remove("actions") {
            Some(JsonValue::Array(arr)) => arr,
            _ => {
                return Err(SnapError::Script(
                    "script JSON object must contain an \"actions\" array".to_owned(),
                ));
            }
        },
        _ => {
            return Err(SnapError::Script(
                "script JSON must be an array of actions or {\"actions\": [...]}".to_owned(),
            ));
        }
    };

    let mut actions = Vec::with_capacity(items.len());
    for (idx, item) in items.into_iter().enumerate() {
        let JsonValue::Object(obj) = item else {
            return Err(SnapError::Script(format!(
                "action[{idx}] must be a JSON object"
            )));
        };
        actions.push(parse_action(idx, &obj, base_dir)?);
    }
    Ok(actions)
}

fn parse_action(
    idx: usize,
    obj: &HashMap<String, JsonValue>,
    base_dir: Option<&Path>,
) -> Result<ScriptAction, SnapError> {
    let kind = require_str(idx, obj, "action")?;
    match kind {
        "move" => Ok(ScriptAction::Move {
            x: require_f32(idx, obj, "x")?,
            y: require_f32(idx, obj, "y")?,
        }),
        "press" => Ok(ScriptAction::Press {
            x: optional_f32(idx, obj, "x")?,
            y: optional_f32(idx, obj, "y")?,
            button: parse_button(idx, obj)?,
        }),
        "release" => Ok(ScriptAction::Release {
            x: optional_f32(idx, obj, "x")?,
            y: optional_f32(idx, obj, "y")?,
            button: parse_button(idx, obj)?,
        }),
        "click" => Ok(ScriptAction::Click {
            x: optional_f32(idx, obj, "x")?,
            y: optional_f32(idx, obj, "y")?,
            button: parse_button(idx, obj)?,
        }),
        "click_key" => Ok(ScriptAction::ClickKey {
            key: require_str(idx, obj, "key")?.to_owned(),
            button: parse_button(idx, obj)?,
        }),
        "click_label" => Ok(ScriptAction::ClickLabel {
            label: require_str(idx, obj, "label")?.to_owned(),
            button: parse_button(idx, obj)?,
        }),
        "drag" => Ok(ScriptAction::Drag {
            x: require_f32(idx, obj, "x")?,
            y: require_f32(idx, obj, "y")?,
            steps: optional_u32(idx, obj, "steps")?.unwrap_or(10).max(1),
            button: parse_button(idx, obj)?,
        }),
        "key" => {
            let key_name = require_str(idx, obj, "key")?;
            let key = parse_key_name(key_name).ok_or_else(|| {
                SnapError::Script(format!("action[{idx}]: unknown key {key_name:?}"))
            })?;
            let modifiers = Modifiers {
                shift: optional_bool(idx, obj, "shift")?.unwrap_or(false),
                ctrl: optional_bool(idx, obj, "ctrl")?.unwrap_or(false),
                alt: optional_bool(idx, obj, "alt")?.unwrap_or(false),
                meta: optional_bool(idx, obj, "meta")?.unwrap_or(false),
            };
            Ok(ScriptAction::Key { key, modifiers })
        }
        "type" => Ok(ScriptAction::Type {
            text: require_str(idx, obj, "text")?.to_owned(),
        }),
        "scroll" => Ok(ScriptAction::Scroll {
            x: optional_f32(idx, obj, "x")?,
            y: optional_f32(idx, obj, "y")?,
            dx: optional_f32(idx, obj, "dx")?.unwrap_or(0.0),
            dy: optional_f32(idx, obj, "dy")?.unwrap_or(0.0),
        }),
        "resize" => {
            let width = require_u32(idx, obj, "width")?;
            let height = require_u32(idx, obj, "height")?;
            if width == 0 || height == 0 {
                return Err(SnapError::Script(format!(
                    "action[{idx}]: resize dimensions must be non-zero"
                )));
            }
            Ok(ScriptAction::Resize { width, height })
        }
        "wait" => {
            let ms = require_u64(idx, obj, "ms")?;
            Ok(ScriptAction::Wait {
                duration: Duration::from_millis(ms),
            })
        }
        "snap" => {
            let raw = require_str(idx, obj, "path")?;
            Ok(ScriptAction::Snap {
                path: resolve_path(raw, base_dir),
            })
        }
        "tree" => {
            let raw = require_str(idx, obj, "path")?;
            Ok(ScriptAction::Tree {
                path: resolve_path(raw, base_dir),
            })
        }
        other => Err(SnapError::Script(format!(
            "action[{idx}]: unknown action {other:?}"
        ))),
    }
}

fn resolve_path(raw: &str, base_dir: Option<&Path>) -> PathBuf {
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return path;
    }
    match base_dir {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(path),
        _ => path,
    }
}

fn parse_button(idx: usize, obj: &HashMap<String, JsonValue>) -> Result<u8, SnapError> {
    match obj.get("button") {
        None | Some(JsonValue::Null) => Ok(0),
        Some(JsonValue::String(name)) => match name.to_ascii_lowercase().as_str() {
            "left" | "primary" => Ok(0),
            "right" | "secondary" => Ok(1),
            "middle" => Ok(2),
            other => Err(SnapError::Script(format!(
                "action[{idx}]: unknown pointer button {other:?}"
            ))),
        },
        Some(JsonValue::Number(n)) if *n >= 0.0 && *n <= 2.0 && n.fract() == 0.0 => Ok(*n as u8),
        _ => Err(SnapError::Script(format!(
            "action[{idx}]: button must be \"left\", \"right\", \"middle\", or 0..=2"
        ))),
    }
}

fn require_str<'a>(
    idx: usize,
    obj: &'a HashMap<String, JsonValue>,
    field: &str,
) -> Result<&'a str, SnapError> {
    match obj.get(field) {
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        _ => Err(SnapError::Script(format!(
            "action[{idx}]: missing or non-string field {field:?}"
        ))),
    }
}

fn optional_f32(
    idx: usize,
    obj: &HashMap<String, JsonValue>,
    field: &str,
) -> Result<Option<f32>, SnapError> {
    match obj.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Number(n)) if n.is_finite() => Ok(Some(*n as f32)),
        _ => Err(SnapError::Script(format!(
            "action[{idx}]: field {field:?} must be a finite number"
        ))),
    }
}

fn require_f32(
    idx: usize,
    obj: &HashMap<String, JsonValue>,
    field: &str,
) -> Result<f32, SnapError> {
    optional_f32(idx, obj, field)?
        .ok_or_else(|| SnapError::Script(format!("action[{idx}]: missing numeric field {field:?}")))
}

fn optional_u32(
    idx: usize,
    obj: &HashMap<String, JsonValue>,
    field: &str,
) -> Result<Option<u32>, SnapError> {
    match obj.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Number(n))
            if n.is_finite() && *n >= 0.0 && *n <= f64::from(u32::MAX) && n.fract() == 0.0 =>
        {
            Ok(Some(*n as u32))
        }
        _ => Err(SnapError::Script(format!(
            "action[{idx}]: field {field:?} must be a non-negative integer"
        ))),
    }
}

fn require_u32(
    idx: usize,
    obj: &HashMap<String, JsonValue>,
    field: &str,
) -> Result<u32, SnapError> {
    optional_u32(idx, obj, field)?
        .ok_or_else(|| SnapError::Script(format!("action[{idx}]: missing integer field {field:?}")))
}

fn require_u64(
    idx: usize,
    obj: &HashMap<String, JsonValue>,
    field: &str,
) -> Result<u64, SnapError> {
    match obj.get(field) {
        Some(JsonValue::Number(n)) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => {
            Ok(*n as u64)
        }
        _ => Err(SnapError::Script(format!(
            "action[{idx}]: field {field:?} must be a non-negative integer"
        ))),
    }
}

fn optional_bool(
    idx: usize,
    obj: &HashMap<String, JsonValue>,
    field: &str,
) -> Result<Option<bool>, SnapError> {
    match obj.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Bool(b)) => Ok(Some(*b)),
        _ => Err(SnapError::Script(format!(
            "action[{idx}]: field {field:?} must be a boolean"
        ))),
    }
}

/// Parses a human-readable key name (e.g. `"Tab"`, `"Enter"`, `"Escape"`, `"a"`,
/// `"F1"`, `"ArrowDown"`) into a [`lumina::Key`].
pub(crate) fn parse_key_name(name: &str) -> Option<Key> {
    let trimmed = name.trim();
    if trimmed.len() == 1 {
        let ch = trimmed.chars().next()?;
        return match ch.to_ascii_uppercase() {
            'A' => Some(Key::A),
            'B' => Some(Key::B),
            'C' => Some(Key::C),
            'D' => Some(Key::D),
            'E' => Some(Key::E),
            'F' => Some(Key::F),
            'G' => Some(Key::G),
            'H' => Some(Key::H),
            'I' => Some(Key::I),
            'J' => Some(Key::J),
            'K' => Some(Key::K),
            'L' => Some(Key::L),
            'M' => Some(Key::M),
            'N' => Some(Key::N),
            'O' => Some(Key::O),
            'P' => Some(Key::P),
            'Q' => Some(Key::Q),
            'R' => Some(Key::R),
            'S' => Some(Key::S),
            'T' => Some(Key::T),
            'U' => Some(Key::U),
            'V' => Some(Key::V),
            'W' => Some(Key::W),
            'X' => Some(Key::X),
            'Y' => Some(Key::Y),
            'Z' => Some(Key::Z),
            '0' => Some(Key::Num0),
            '1' => Some(Key::Num1),
            '2' => Some(Key::Num2),
            '3' => Some(Key::Num3),
            '4' => Some(Key::Num4),
            '5' => Some(Key::Num5),
            '6' => Some(Key::Num6),
            '7' => Some(Key::Num7),
            '8' => Some(Key::Num8),
            '9' => Some(Key::Num9),
            '+' => Some(Key::Plus),
            '-' => Some(Key::Minus),
            ',' => Some(Key::Comma),
            '.' => Some(Key::Period),
            '/' => Some(Key::Slash),
            ' ' => Some(Key::Space),
            _ => None,
        };
    }

    match trimmed.to_ascii_lowercase().as_str() {
        "escape" | "esc" => Some(Key::Escape),
        "tab" => Some(Key::Tab),
        "space" => Some(Key::Space),
        "enter" | "return" => Some(Key::Enter),
        "backspace" => Some(Key::Backspace),
        "delete" | "del" => Some(Key::Delete),
        "up" | "arrowup" => Some(Key::Up),
        "down" | "arrowdown" => Some(Key::Down),
        "left" | "arrowleft" => Some(Key::Left),
        "right" | "arrowright" => Some(Key::Right),
        "home" => Some(Key::Home),
        "end" => Some(Key::End),
        "pageup" => Some(Key::PageUp),
        "pagedown" => Some(Key::PageDown),
        "f1" => Some(Key::F1),
        "f2" => Some(Key::F2),
        "f3" => Some(Key::F3),
        "f4" => Some(Key::F4),
        "f5" => Some(Key::F5),
        "f6" => Some(Key::F6),
        "f7" => Some(Key::F7),
        "f8" => Some(Key::F8),
        "f9" => Some(Key::F9),
        "f10" => Some(Key::F10),
        "f11" => Some(Key::F11),
        "f12" => Some(Key::F12),
        "plus" => Some(Key::Plus),
        "minus" => Some(Key::Minus),
        "comma" => Some(Key::Comma),
        "period" => Some(Key::Period),
        "slash" => Some(Key::Slash),
        _ => None,
    }
}

// =============================================================================
// Minimal zero-dependency JSON parser (RFC 8259 subset sufficient for scripts)
// =============================================================================

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(HashMap<String, JsonValue>),
}

const MAX_JSON_DEPTH: usize = 64;

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn parse_root(mut self) -> Result<JsonValue, SnapError> {
        self.skip_ws();
        let val = self.parse_value(0)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(self.err("trailing characters after JSON value"));
        }
        Ok(val)
    }

    fn err(&self, msg: &str) -> SnapError {
        SnapError::Script(format!("JSON error at byte {}: {msg}", self.pos))
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, SnapError> {
        if depth > MAX_JSON_DEPTH {
            return Err(self.err("JSON nesting depth exceeded"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(_) => Err(self.err("unexpected token")),
            None => Err(self.err("unexpected end of input")),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, SnapError> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(self.err("invalid literal"))
        }
    }

    fn parse_number(&mut self) -> Result<f64, SnapError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut has_digit = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                has_digit = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if !has_digit {
            return Err(self.err("expected digit in number"));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let mut frac_digit = false;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    frac_digit = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if !frac_digit {
                return Err(self.err("expected digit after decimal point"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let mut exp_digit = false;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    exp_digit = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if !exp_digit {
                return Err(self.err("expected digit in exponent"));
            }
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("invalid UTF-8 in number"))?;
        slice.parse::<f64>().map_err(|_| self.err("invalid number"))
    }

    fn parse_string(&mut self) -> Result<String, SnapError> {
        if self.peek() != Some(b'"') {
            return Err(self.err("expected opening quote"));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self.peek().ok_or_else(|| self.err("unterminated escape"))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&code) {
                                // UTF-16 surrogate pair
                                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err(
                                        self.err("expected low surrogate after high surrogate")
                                    );
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.err("invalid low surrogate"));
                                }
                                let combined = 0x10000
                                    + ((u32::from(code) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                char::from_u32(combined)
                                    .ok_or_else(|| self.err("invalid Unicode scalar"))?
                            } else {
                                char::from_u32(u32::from(code))
                                    .ok_or_else(|| self.err("invalid Unicode escape"))?
                            };
                            out.push(ch);
                        }
                        _ => return Err(self.err("unknown escape sequence")),
                    }
                }
                0x00..=0x1F => return Err(self.err("unescaped control character in string")),
                _ => {
                    let rest = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| self.err("invalid UTF-8 in string"))?;
                    let ch = rest
                        .chars()
                        .next()
                        .ok_or_else(|| self.err("unterminated string"))?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(self.err("unterminated string"))
    }

    fn parse_hex4(&mut self) -> Result<u16, SnapError> {
        let Some(slice) = self.bytes.get(self.pos..self.pos + 4) else {
            return Err(self.err("short \\u escape"));
        };
        let hex = std::str::from_utf8(slice).map_err(|_| self.err("invalid \\u escape"))?;
        let val =
            u16::from_str_radix(hex, 16).map_err(|_| self.err("invalid hex in \\u escape"))?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, SnapError> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(self.err("expected ',' or ']' in array")),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, SnapError> {
        self.pos += 1; // '{'
        let mut map = HashMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err("expected ':' after object key"));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(self.err("expected ',' or '}' in object")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_action_variants_and_resolves_relative_paths() {
        let json = r#"{
            "actions": [
                {"action": "move", "x": 100, "y": 50.5},
                {"action": "click", "button": "right"},
                {"action": "click_key", "key": "submit-btn"},
                {"action": "click_label", "label": "Save"},
                {"action": "press", "x": 10, "y": 20},
                {"action": "drag", "x": 200, "y": 20, "steps": 5},
                {"action": "release"},
                {"action": "key", "key": "Tab", "shift": true},
                {"action": "type", "text": "hi \"world\"\n\u0041\uD83D\uDE00"},
                {"action": "scroll", "dy": -120},
                {"action": "resize", "width": 1280, "height": 720},
                {"action": "wait", "ms": 250},
                {"action": "snap", "path": "shot.png"},
                {"action": "tree", "path": "/tmp/tree.json"}
            ]
        }"#;
        let actions = parse_script_json(json, Some(Path::new("/work/scripts"))).expect("parse");
        assert_eq!(actions.len(), 14);
        assert_eq!(actions[0], ScriptAction::Move { x: 100.0, y: 50.5 });
        assert_eq!(
            actions[1],
            ScriptAction::Click {
                x: None,
                y: None,
                button: 1,
            }
        );
        assert_eq!(
            actions[2],
            ScriptAction::ClickKey {
                key: "submit-btn".to_owned(),
                button: 0,
            }
        );
        assert_eq!(
            actions[3],
            ScriptAction::ClickLabel {
                label: "Save".to_owned(),
                button: 0,
            }
        );
        assert_eq!(
            actions[5],
            ScriptAction::Drag {
                x: 200.0,
                y: 20.0,
                steps: 5,
                button: 0,
            }
        );
        assert_eq!(
            actions[7],
            ScriptAction::Key {
                key: Key::Tab,
                modifiers: Modifiers {
                    shift: true,
                    ctrl: false,
                    alt: false,
                    meta: false,
                },
            }
        );
        assert_eq!(
            actions[8],
            ScriptAction::Type {
                text: "hi \"world\"\nA😀".to_owned(),
            }
        );
        assert_eq!(
            actions[10],
            ScriptAction::Resize {
                width: 1280,
                height: 720,
            }
        );
        assert_eq!(
            actions[11],
            ScriptAction::Wait {
                duration: Duration::from_millis(250),
            }
        );
        assert_eq!(
            actions[12],
            ScriptAction::Snap {
                path: PathBuf::from("/work/scripts/shot.png"),
            }
        );
        assert_eq!(
            actions[13],
            ScriptAction::Tree {
                path: PathBuf::from("/tmp/tree.json"),
            }
        );
    }

    #[test]
    fn rejects_invalid_scripts() {
        assert!(parse_script_json("{}", None).is_err());
        assert!(parse_script_json(r#"[{"action": "nope"}]"#, None).is_err());
        assert!(
            parse_script_json(r#"[{"action": "resize", "width": 0, "height": 10}]"#, None).is_err()
        );
        assert!(parse_script_json(r#"[{"action": "key", "key": "NotAKey"}]"#, None).is_err());
        assert!(parse_script_json(r#"[{"action": "wait", "ms": -5}]"#, None).is_err());
        assert!(parse_script_json(r#"[{"action": "move", "x": 1}]"#, None).is_err());
        assert!(parse_script_json("[123]", None).is_err());
    }
}
