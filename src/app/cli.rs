use std::path::PathBuf;

use crate::domain::fps::OutputFps;
use crate::domain::preset::ShaderPreset;
use crate::error::AppError;

/// Parsed startup options for opening Urushi directly to a specific state.
#[derive(Debug, Default)]
pub struct LaunchOptions {
    pub probe_json: bool,
    pub file: Option<PathBuf>,
    pub preset: Option<ShaderPreset>,
    pub output_fps: Option<OutputFps>,
    pub timestamp_secs: Option<f64>,
    pub view: Option<i32>,
    pub split_ratio: Option<f32>,
    pub compare_mode: Option<i32>,
    pub zoom_index: Option<i32>,
    pub auto_verify_sample: Option<u32>,
    pub auto_motion_test: Option<u32>,
    pub inspector_override: Option<i32>,
}

/// Optional startup verification job launched once the initial file finishes probing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoAction {
    VerifySample(u32),
    MotionTest(u32),
}

impl LaunchOptions {
    pub fn auto_action(&self) -> Option<AutoAction> {
        if let Some(secs) = self.auto_motion_test {
            Some(AutoAction::MotionTest(secs))
        } else {
            self.auto_verify_sample.map(AutoAction::VerifySample)
        }
    }
}

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<LaunchOptions, AppError> {
    let mut opts = LaunchOptions::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        apply_flag(&mut opts, &arg, &mut iter)?;
    }
    Ok(opts)
}

fn apply_flag(
    opts: &mut LaunchOptions,
    arg: &str,
    iter: &mut impl Iterator<Item = String>,
) -> Result<(), AppError> {
    match arg {
        "--probe-json" => opts.probe_json = true,
        "--file" => opts.file = Some(PathBuf::from(next_value(iter, "--file")?)),
        "--mode" => opts.preset = Some(parse_mode(&next_value(iter, "--mode")?)?),
        "--fps" => opts.output_fps = Some(parse_fps(&next_value(iter, "--fps")?)?),
        "--timestamp" => {
            let secs: f64 = parse_num(&next_value(iter, "--timestamp")?, "--timestamp")?;
            if !secs.is_finite() {
                return Err(AppError::InvalidArg("--timestamp must be finite".into()));
            }
            opts.timestamp_secs = Some(secs.max(0.0));
        }
        "--view" => opts.view = Some(parse_view(&next_value(iter, "--view")?)?),
        "--split" => {
            let ratio: f32 = parse_num(&next_value(iter, "--split")?, "--split")?;
            if !ratio.is_finite() {
                return Err(AppError::InvalidArg("--split must be finite".into()));
            }
            opts.split_ratio = Some(ratio.clamp(0.02, 0.98));
        }
        "--compare" => opts.compare_mode = Some(parse_compare(&next_value(iter, "--compare")?)?),
        "--zoom" => opts.zoom_index = Some(parse_zoom(&next_value(iter, "--zoom")?)?),
        "--verify-sample" => {
            let secs: u32 = parse_num(&next_value(iter, "--verify-sample")?, "--verify-sample")?;
            opts.auto_verify_sample = Some(secs.clamp(1, 30));
        }
        "--test-motion" => {
            let secs: u32 = parse_num(&next_value(iter, "--test-motion")?, "--test-motion")?;
            opts.auto_motion_test = Some(secs.clamp(1, 30));
        }
        "--inspector" => {
            opts.inspector_override = Some(parse_inspector(&next_value(iter, "--inspector")?)?);
        }
        "--help" | "-h" => {
            println!(
                "urushi [--probe-json] [--file PATH] [--mode 1..6] [--fps off|60] [--timestamp SECS] [--view compare|batch|preflight] [--compare split|side-by-side|left|right] [--zoom fit|200|400] [--split 0..1] [--verify-sample SECS] [--test-motion SECS] [--inspector auto|open|hidden]"
            );
            std::process::exit(0);
        }
        other if !other.starts_with('-') && opts.file.is_none() => {
            opts.file = Some(PathBuf::from(other));
        }
        other => return Err(AppError::InvalidArg(format!("unknown argument: {other}"))),
    }
    Ok(())
}

fn parse_mode(val: &str) -> Result<ShaderPreset, AppError> {
    let num: u8 = parse_num(val, "--mode")?;
    ShaderPreset::from_mode_number(num)
        .ok_or_else(|| AppError::InvalidArg("--mode must be 1..=6".to_string()))
}

fn parse_fps(val: &str) -> Result<OutputFps, AppError> {
    match val {
        "off" | "Off" | "source" | "Source" => Ok(OutputFps::Source),
        "60" => Ok(OutputFps::Fps60),
        _ => Err(AppError::InvalidArg(format!(
            "invalid --fps: {val} (expected off or 60)"
        ))),
    }
}

fn parse_view(val: &str) -> Result<i32, AppError> {
    match val {
        "compare" => Ok(0),
        "batch" => Ok(1),
        "preflight" => Ok(2),
        _ => Err(AppError::InvalidArg(format!("invalid --view: {val}"))),
    }
}

fn parse_compare(val: &str) -> Result<i32, AppError> {
    match val {
        "split" => Ok(0),
        "side-by-side" => Ok(1),
        "left" => Ok(2),
        "right" => Ok(3),
        _ => Err(AppError::InvalidArg(format!("invalid --compare: {val}"))),
    }
}

fn parse_zoom(val: &str) -> Result<i32, AppError> {
    match val {
        "fit" => Ok(0),
        "200" | "200%" => Ok(2),
        "400" | "400%" => Ok(3),
        _ => Err(AppError::InvalidArg(format!("invalid --zoom: {val}"))),
    }
}

fn parse_inspector(val: &str) -> Result<i32, AppError> {
    match val {
        "auto" => Ok(0),
        "open" => Ok(1),
        "hidden" => Ok(2),
        _ => Err(AppError::InvalidArg(format!("invalid --inspector: {val}"))),
    }
}

fn parse_num<T: std::str::FromStr>(val: &str, flag: &str) -> Result<T, AppError> {
    val.parse()
        .map_err(|_| AppError::InvalidArg(format!("invalid {flag}: {val}")))
}

fn next_value(iter: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, AppError> {
    iter.next()
        .ok_or_else(|| AppError::InvalidArg(format!("missing value for {flag}")))
}

#[cfg(test)]
mod tests {
    use super::parse_args;
    use crate::domain::fps::OutputFps;
    use crate::domain::preset::ShaderPreset;

    #[test]
    fn rejects_non_finite_positions() {
        for flag in ["--timestamp", "--split"] {
            for value in ["NaN", "inf", "-inf"] {
                assert!(parse_args([flag, value].map(String::from)).is_err());
            }
        }
    }

    #[test]
    fn parses_launch_flags() {
        let opts = parse_args(
            [
                "--file",
                "ep01.mkv",
                "--mode",
                "6",
                "--fps",
                "60",
                "--timestamp",
                "12.5",
                "--split",
                "0.35",
                "--compare",
                "side-by-side",
                "--zoom",
                "200",
                "--test-motion",
                "10",
            ]
            .into_iter()
            .map(String::from),
        )
        .expect("valid flags");
        assert_eq!(opts.preset, Some(ShaderPreset::Mode6CA));
        assert_eq!(opts.output_fps, Some(OutputFps::Fps60));
        assert_eq!(opts.timestamp_secs, Some(12.5));
        assert_eq!(opts.split_ratio, Some(0.35));
        assert_eq!(opts.compare_mode, Some(1));
        assert_eq!(opts.zoom_index, Some(2));
        assert_eq!(opts.auto_motion_test, Some(10));
        assert_eq!(opts.auto_action(), Some(super::AutoAction::MotionTest(10)));
    }
}
