//! Direct headless PNG rendering and scripted CLI tooling for
//! [`AppBuilder`](super::AppBuilder).
//!
//! Runs any `lumina-ui` application without a window or display server using
//! [`HeadlessContext`](lumina::HeadlessContext) on a deterministic virtual
//! clock, triggered either programmatically via
//! [`AppBuilder::render_to_png`](super::AppBuilder::render_to_png) /
//! [`AppBuilder::run_headless`](super::AppBuilder::run_headless) or through CLI
//! flags (`--snap`, `--script`, `--tree`, `--trace`, `--video`, `--scale`,
//! `--size`, `--after-ms`, `--fps`) and environment variable fallbacks
//! (`LUMINA_CAPTURE_*`).

mod inspect;
mod runner;
mod script;

use std::path::PathBuf;
use std::time::Duration;

use lumina::{HeadlessAdapter, SystemPreferences};

pub(crate) use runner::{render_to_png, render_to_png_bytes, run_headless};
pub use script::ScriptAction;

/// Environment variable naming the output PNG path for headless capture.
pub const CAPTURE_PNG_ENV: &str = "LUMINA_CAPTURE_PNG";
/// Environment variable setting the virtual simulation time before capture, in milliseconds.
pub const CAPTURE_AFTER_MS_ENV: &str = "LUMINA_CAPTURE_AFTER_MS";
/// Environment variable setting the display scale factor for headless capture.
pub const CAPTURE_SCALE_ENV: &str = "LUMINA_CAPTURE_SCALE";
/// Environment variable setting the logical viewport size (`WxH`) for headless capture.
pub const CAPTURE_SIZE_ENV: &str = "LUMINA_CAPTURE_SIZE";
/// Environment variable naming a JSON script file of headless actions.
pub const CAPTURE_SCRIPT_ENV: &str = "LUMINA_CAPTURE_SCRIPT";
/// Environment variable naming an output JSON path for the element + a11y tree dump.
pub const CAPTURE_TREE_ENV: &str = "LUMINA_CAPTURE_TREE";
/// Environment variable naming an output JSONL path for the per-frame trace.
pub const CAPTURE_TRACE_ENV: &str = "LUMINA_CAPTURE_TRACE";
/// Environment variable naming an output directory for per-frame PNG video dumps.
pub const CAPTURE_VIDEO_ENV: &str = "LUMINA_CAPTURE_VIDEO";

/// Errors produced while configuring or running a headless capture session.
#[derive(Debug)]
#[non_exhaustive]
pub enum SnapError {
    /// A CLI flag or environment variable controlling headless capture was malformed.
    InvalidArg(String),
    /// A scripted input file or action could not be parsed or resolved.
    Script(String),
    /// Laying out the view tree failed.
    Layout(lumina::LayoutError),
    /// Constructing the root view tree failed.
    ViewTree(String),
    /// Writing a headless output file failed.
    Io(std::io::Error),
}

impl std::fmt::Display for SnapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidArg(msg) => write!(f, "invalid snap option: {msg}"),
            Self::Script(msg) => write!(f, "headless script error: {msg}"),
            Self::Layout(err) => write!(f, "layout failed during headless run: {err}"),
            Self::ViewTree(msg) => write!(f, "view tree error during headless run: {msg}"),
            Self::Io(err) => write!(f, "I/O error during headless run: {err}"),
        }
    }
}

impl std::error::Error for SnapError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Layout(err) => Some(err),
            Self::Io(err) => Some(err),
            Self::InvalidArg(_) | Self::Script(_) | Self::ViewTree(_) => None,
        }
    }
}

impl From<lumina::LayoutError> for SnapError {
    fn from(err: lumina::LayoutError) -> Self {
        Self::Layout(err)
    }
}

impl From<std::io::Error> for SnapError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Configuration for direct headless PNG rendering and scripted CLI execution
/// of an [`AppBuilder`](super::AppBuilder).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SnapConfig {
    /// Optional final output PNG file path (`--snap`).
    pub path: Option<PathBuf>,
    /// Optional logical viewport width override; `None` uses the builder's `.size()`.
    pub width: Option<u32>,
    /// Optional logical viewport height override; `None` uses the builder's `.size()`.
    pub height: Option<u32>,
    /// Display scale factor (default `1.0`). Output PNG dimensions are
    /// `round(logical_width * scale) × round(logical_height * scale)`.
    pub scale: f32,
    /// Virtual time to simulate before running scripted actions / final capture.
    pub after: Duration,
    /// Virtual frame rate used to step time (default `60`).
    pub fps: u32,
    /// Programmatic scripted actions to execute on the virtual clock.
    pub script: Vec<ScriptAction>,
    /// Optional path to a JSON script file (`--script`), appended after `script`.
    pub script_path: Option<PathBuf>,
    /// Optional path to write the final laid-out element + a11y tree JSON (`--tree`).
    pub tree_out: Option<PathBuf>,
    /// Optional path to write per-frame JSONL trace records (`--trace`).
    pub trace_out: Option<PathBuf>,
    /// Optional directory to write numbered PNG frames (`frame_0000.png`, …) (`--video`).
    pub video_dir: Option<PathBuf>,
    /// Which GPU adapter to render on (defaults to [`HeadlessAdapter::from_env`]).
    pub adapter: HeadlessAdapter,
    /// Display preferences to render under (defaults to [`SystemPreferences::default`]).
    pub preferences: SystemPreferences,
    /// Skip system font discovery and load bundled fonts only.
    pub bundled_fonts_only: bool,
    /// When `true` (default), tolerate and log dropped content like the windowed
    /// renderer; when `false`, return [`lumina::HeadlessError::ContentDropped`].
    pub report_dropped: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            path: None,
            width: None,
            height: None,
            scale: 1.0,
            after: Duration::ZERO,
            fps: 60,
            script: Vec::new(),
            script_path: None,
            tree_out: None,
            trace_out: None,
            video_dir: None,
            adapter: HeadlessAdapter::from_env(),
            preferences: SystemPreferences::default(),
            bundled_fonts_only: false,
            report_dropped: true,
        }
    }
}

impl SnapConfig {
    /// Creates a snapshot configuration targeting `path` at 1× scale and `t = 0`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Some(path.into()),
            ..Self::default()
        }
    }

    /// Sets the final output PNG path.
    pub fn snap_out(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Overrides the logical viewport size in logical pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = Some(width.max(1));
        self.height = Some(height.max(1));
        self
    }

    /// Sets the display scale factor (clamped above zero).
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.001);
        self
    }

    /// Simulates `duration` of virtual time before scripted actions / final capture.
    pub fn after(mut self, duration: Duration) -> Self {
        self.after = duration;
        self
    }

    /// Sets the simulated frame rate used when stepping virtual time (clamped to `>= 1`).
    pub fn fps(mut self, fps: u32) -> Self {
        self.fps = fps.max(1);
        self
    }

    /// Sets programmatic scripted actions to execute on the virtual clock.
    pub fn script(mut self, actions: Vec<ScriptAction>) -> Self {
        self.script = actions;
        self
    }

    /// Loads additional scripted actions from a JSON file (`--script`).
    pub fn script_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.script_path = Some(path.into());
        self
    }

    /// Writes the final laid-out element and accessibility tree JSON to `path` (`--tree`).
    pub fn tree_out(mut self, path: impl Into<PathBuf>) -> Self {
        self.tree_out = Some(path.into());
        self
    }

    /// Writes a per-frame JSONL trace to `path` (`--trace`).
    pub fn trace_out(mut self, path: impl Into<PathBuf>) -> Self {
        self.trace_out = Some(path.into());
        self
    }

    /// Writes numbered PNG frames (`frame_0000.png`, …) into `dir` (`--video`).
    pub fn video_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.video_dir = Some(dir.into());
        self
    }

    /// Pins the GPU adapter used for headless rendering.
    pub fn adapter(mut self, adapter: HeadlessAdapter) -> Self {
        self.adapter = adapter;
        self
    }

    /// Selects a CPU/software adapter (lavapipe/SwiftShader) when available.
    pub fn software(self) -> Self {
        self.adapter(HeadlessAdapter::Software)
    }

    /// Sets the display preferences the snapshot renders under.
    pub fn preferences(mut self, preferences: SystemPreferences) -> Self {
        self.preferences = preferences;
        self
    }

    /// Uses bundled fonts only, skipping system font scans.
    pub fn bundled_fonts_only(mut self, enabled: bool) -> Self {
        self.bundled_fonts_only = enabled;
        self
    }

    /// Fails the capture with [`lumina::HeadlessError::ContentDropped`] if the
    /// frame drops any content.
    pub fn fail_on_dropped(mut self) -> Self {
        self.report_dropped = false;
        self
    }

    /// Parses headless capture options from process CLI arguments with
    /// environment variable fallbacks.
    ///
    /// Returns `Ok(None)` when none of the headless trigger flags (`--snap`,
    /// `--script`, `--tree`, `--trace`, `--video`) or their `LUMINA_CAPTURE_*`
    /// env vars are present, leaving all other flags untouched for the app.
    pub fn from_args_and_env() -> Result<Option<Self>, SnapError> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        Self::parse(&args, |name| std::env::var(name).ok())
    }

    /// Pure parser behind [`from_args_and_env`](Self::from_args_and_env).
    pub(crate) fn parse<F>(args: &[String], mut env_get: F) -> Result<Option<Self>, SnapError>
    where
        F: FnMut(&str) -> Option<String>,
    {
        // First scan only for headless mode trigger flags so unrelated flags
        // (e.g. an app's own `--size`, `--scale`, or `--fps`) are never parsed
        // or rejected when headless mode is inactive.
        let mut cli_snap: Option<String> = None;
        let mut cli_script: Option<String> = None;
        let mut cli_tree: Option<String> = None;
        let mut cli_trace: Option<String> = None;
        let mut cli_video: Option<String> = None;

        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            if arg == "--" {
                break;
            }
            if let Some(val) = take_flag_value(args, &mut i, "--snap")? {
                cli_snap = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--script")? {
                cli_script = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--tree")? {
                cli_tree = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--trace")? {
                cli_trace = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--video")? {
                cli_video = Some(val);
            } else {
                i += 1;
            }
        }

        let snap = cli_snap.or_else(|| env_get(CAPTURE_PNG_ENV));
        let script = cli_script.or_else(|| env_get(CAPTURE_SCRIPT_ENV));
        let tree = cli_tree.or_else(|| env_get(CAPTURE_TREE_ENV));
        let trace = cli_trace.or_else(|| env_get(CAPTURE_TRACE_ENV));
        let video = cli_video.or_else(|| env_get(CAPTURE_VIDEO_ENV));

        if snap.is_none()
            && script.is_none()
            && tree.is_none()
            && trace.is_none()
            && video.is_none()
        {
            return Ok(None);
        }

        let mut config = Self::default();
        if let Some(p) = snap {
            config.path = Some(non_empty_path("--snap / LUMINA_CAPTURE_PNG", &p)?);
        }
        if let Some(p) = script {
            config.script_path = Some(non_empty_path("--script / LUMINA_CAPTURE_SCRIPT", &p)?);
        }
        if let Some(p) = tree {
            config.tree_out = Some(non_empty_path("--tree / LUMINA_CAPTURE_TREE", &p)?);
        }
        if let Some(p) = trace {
            config.trace_out = Some(non_empty_path("--trace / LUMINA_CAPTURE_TRACE", &p)?);
        }
        if let Some(p) = video {
            config.video_dir = Some(non_empty_path("--video / LUMINA_CAPTURE_VIDEO", &p)?);
        }

        let mut cli_scale: Option<String> = None;
        let mut cli_size: Option<String> = None;
        let mut cli_after_ms: Option<String> = None;
        let mut cli_fps: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            if arg == "--" {
                break;
            }
            if take_flag_value(args, &mut i, "--snap")?.is_some()
                || take_flag_value(args, &mut i, "--script")?.is_some()
                || take_flag_value(args, &mut i, "--tree")?.is_some()
                || take_flag_value(args, &mut i, "--trace")?.is_some()
                || take_flag_value(args, &mut i, "--video")?.is_some()
            {
                continue;
            } else if let Some(val) = take_flag_value(args, &mut i, "--scale")? {
                cli_scale = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--size")? {
                cli_size = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--after-ms")? {
                cli_after_ms = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--fps")? {
                cli_fps = Some(val);
            } else {
                i += 1;
            }
        }

        if let Some(scale_raw) = cli_scale.or_else(|| env_get(CAPTURE_SCALE_ENV)) {
            config.scale = parse_scale(&scale_raw)?;
        }
        if let Some(size_raw) = cli_size.or_else(|| env_get(CAPTURE_SIZE_ENV)) {
            let (w, h) = parse_size(&size_raw)?;
            config.width = Some(w);
            config.height = Some(h);
        }
        if let Some(after_raw) = cli_after_ms.or_else(|| env_get(CAPTURE_AFTER_MS_ENV)) {
            config.after = Duration::from_millis(parse_after_ms(&after_raw)?);
        }
        if let Some(fps_raw) = cli_fps {
            config.fps = parse_fps(&fps_raw)?;
        }

        Ok(Some(config))
    }
}

fn non_empty_path(label: &str, raw: &str) -> Result<PathBuf, SnapError> {
    if raw.trim().is_empty() {
        return Err(SnapError::InvalidArg(format!(
            "output path for {label} must not be empty"
        )));
    }
    Ok(PathBuf::from(raw))
}

fn take_flag_value(
    args: &[String],
    index: &mut usize,
    flag: &str,
) -> Result<Option<String>, SnapError> {
    let arg = args[*index].as_str();
    if arg == flag {
        let Some(next) = args.get(*index + 1) else {
            return Err(SnapError::InvalidArg(format!("{flag} requires a value")));
        };
        *index += 2;
        return Ok(Some(next.clone()));
    }
    if let Some(rest) = arg.strip_prefix(flag).and_then(|s| s.strip_prefix('=')) {
        *index += 1;
        return Ok(Some(rest.to_owned()));
    }
    Ok(None)
}

fn parse_scale(raw: &str) -> Result<f32, SnapError> {
    let trimmed = raw.trim();
    let value: f32 = trimmed
        .parse()
        .map_err(|_| SnapError::InvalidArg(format!("scale {trimmed:?} is not a valid number")))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(SnapError::InvalidArg(format!(
            "scale {trimmed:?} must be finite and greater than 0"
        )));
    }
    Ok(value)
}

fn parse_size(raw: &str) -> Result<(u32, u32), SnapError> {
    let trimmed = raw.trim();
    let Some((w_str, h_str)) = trimmed.split_once(['x', 'X']) else {
        return Err(SnapError::InvalidArg(format!(
            "size {trimmed:?} must be in WxH form (e.g. 1280x720)"
        )));
    };
    let w: u32 = w_str.trim().parse().map_err(|_| {
        SnapError::InvalidArg(format!(
            "size width in {trimmed:?} is not a positive integer"
        ))
    })?;
    let h: u32 = h_str.trim().parse().map_err(|_| {
        SnapError::InvalidArg(format!(
            "size height in {trimmed:?} is not a positive integer"
        ))
    })?;
    if w == 0 || h == 0 {
        return Err(SnapError::InvalidArg(format!(
            "size {trimmed:?} must have non-zero width and height"
        )));
    }
    Ok((w, h))
}

fn parse_after_ms(raw: &str) -> Result<u64, SnapError> {
    let trimmed = raw.trim();
    trimmed.parse::<u64>().map_err(|_| {
        SnapError::InvalidArg(format!(
            "after-ms {trimmed:?} is not a whole number of milliseconds"
        ))
    })
}

fn parse_fps(raw: &str) -> Result<u32, SnapError> {
    let trimmed = raw.trim();
    let value: u32 = trimmed
        .parse()
        .map_err(|_| SnapError::InvalidArg(format!("fps {trimmed:?} is not a positive integer")))?;
    if value == 0 {
        return Err(SnapError::InvalidArg(
            "fps must be greater than 0".to_owned(),
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parse_returns_none_without_headless_trigger_flag_or_env() {
        // Unrelated app flags (including bare `--size` / `--fps` at end of argv)
        // must not trigger headless mode or error.
        let parsed = SnapConfig::parse(&args(&["--scale", "abc", "--fps", "--size"]), |_| None)
            .expect("parse");
        assert!(parsed.is_none());
    }

    #[test]
    fn parse_cli_flags_all_tier2_options() {
        let parsed = SnapConfig::parse(
            &args(&[
                "--snap",
                "/tmp/out.png",
                "--script=/tmp/flow.json",
                "--tree",
                "/tmp/tree.json",
                "--trace=/tmp/trace.jsonl",
                "--video",
                "/tmp/frames",
                "--scale=2.0",
                "--size",
                "1280x720",
                "--after-ms=350",
                "--fps",
                "30",
            ]),
            |_| None,
        )
        .expect("parse")
        .expect("some");
        assert_eq!(parsed.path, Some(PathBuf::from("/tmp/out.png")));
        assert_eq!(parsed.script_path, Some(PathBuf::from("/tmp/flow.json")));
        assert_eq!(parsed.tree_out, Some(PathBuf::from("/tmp/tree.json")));
        assert_eq!(parsed.trace_out, Some(PathBuf::from("/tmp/trace.jsonl")));
        assert_eq!(parsed.video_dir, Some(PathBuf::from("/tmp/frames")));
        assert_eq!(parsed.scale, 2.0);
        assert_eq!(parsed.width, Some(1280));
        assert_eq!(parsed.height, Some(720));
        assert_eq!(parsed.after, Duration::from_millis(350));
        assert_eq!(parsed.fps, 30);
    }

    #[test]
    fn parse_tree_or_script_alone_triggers_headless_mode() {
        let parsed = SnapConfig::parse(&args(&["--tree", "/tmp/only_tree.json"]), |_| None)
            .expect("parse")
            .expect("some");
        assert_eq!(parsed.path, None);
        assert_eq!(parsed.tree_out, Some(PathBuf::from("/tmp/only_tree.json")));
    }

    #[test]
    fn parse_env_fallback_and_cli_precedence() {
        let parsed = SnapConfig::parse(&args(&["--scale", "1.5"]), |key| match key {
            CAPTURE_PNG_ENV => Some("/tmp/env.png".to_owned()),
            CAPTURE_AFTER_MS_ENV => Some("200".to_owned()),
            CAPTURE_SCALE_ENV => Some("2.0".to_owned()),
            CAPTURE_SIZE_ENV => Some("900X600".to_owned()),
            CAPTURE_TREE_ENV => Some("/tmp/env_tree.json".to_owned()),
            _ => None,
        })
        .expect("parse")
        .expect("some");
        assert_eq!(parsed.path, Some(PathBuf::from("/tmp/env.png")));
        assert_eq!(parsed.tree_out, Some(PathBuf::from("/tmp/env_tree.json")));
        assert_eq!(parsed.scale, 1.5);
        assert_eq!(parsed.width, Some(900));
        assert_eq!(parsed.height, Some(600));
        assert_eq!(parsed.after, Duration::from_millis(200));
    }

    #[test]
    fn parse_rejects_malformed_values() {
        assert!(SnapConfig::parse(&args(&["--snap"]), |_| None).is_err());
        assert!(SnapConfig::parse(&args(&["--snap="]), |_| None).is_err());
        assert!(SnapConfig::parse(&args(&["--script"]), |_| None).is_err());
        assert!(SnapConfig::parse(&args(&["--tree="]), |_| None).is_err());
        assert!(SnapConfig::parse(&args(&["--snap", "a.png", "--scale", "0"]), |_| None).is_err());
        assert!(
            SnapConfig::parse(&args(&["--snap", "a.png", "--scale", "nan"]), |_| None).is_err()
        );
        assert!(SnapConfig::parse(&args(&["--snap", "a.png", "--size", "800"]), |_| None).is_err());
        assert!(
            SnapConfig::parse(&args(&["--snap", "a.png", "--size", "0x600"]), |_| None).is_err()
        );
        assert!(
            SnapConfig::parse(&args(&["--snap", "a.png", "--after-ms", "-5"]), |_| None).is_err()
        );
        assert!(SnapConfig::parse(&args(&["--snap", "a.png", "--fps", "0"]), |_| None).is_err());
    }

    #[test]
    fn parse_stops_at_double_dash() {
        let parsed = SnapConfig::parse(&args(&["--", "--snap", "/tmp/ignored.png"]), |_| None)
            .expect("parse");
        assert!(parsed.is_none());
    }
}
