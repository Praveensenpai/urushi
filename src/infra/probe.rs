use std::path::{Path, PathBuf};

use super::tools::{async_command, shader_command};

pub mod rife;

use crate::domain::preset::ShaderPreset;
use crate::domain::probe::{
    CheckStatus, EncoderProbe, ProbeCheck, ProbeReport, ShaderAvailability,
};
use crate::infra::shaders::discover_shader_dir;

const PROBED_ENCODERS: [&str; 4] = ["libx265", "hevc_vaapi", "hevc_videotoolbox", "hevc_nvenc"];

/// Runs a zero-assumption startup preflight probe against the local machine.
pub async fn run_preflight(shader_override: Option<&Path>) -> ProbeReport {
    let mut report = ProbeReport::default();

    let (ffmpeg, ffprobe, mpv) = tokio::join!(
        tool_version("ffmpeg", "-version"),
        tool_version("ffprobe", "-version"),
        tool_version("mpv", "--version")
    );
    report.ffmpeg_version = record_version(&mut report, "ffmpeg", ffmpeg);
    report.ffprobe_version = record_version(&mut report, "ffprobe", ffprobe);
    report.mpv_version = record_version(&mut report, "mpv", mpv);

    if report.ffmpeg_version.is_some() {
        probe_libplacebo(&mut report).await;
        probe_encoders(&mut report).await;
    }

    probe_shaders(&mut report, shader_override);
    rife::probe_rife(&mut report).await;
    report
}

fn record_version(
    report: &mut ProbeReport,
    tool: &str,
    version: std::io::Result<String>,
) -> Option<String> {
    let (status, detail) = match &version {
        Ok(v) => (CheckStatus::Pass, v.clone()),
        Err(err) if tool == "mpv" => (CheckStatus::Warn, err.to_string()),
        Err(err) => (CheckStatus::Fail, err.to_string()),
    };
    report.checks.push(ProbeCheck {
        name: tool.into(),
        status,
        detail,
        error_stderr: String::new(),
        install_hint: if version.is_err() {
            ProbeReport::platform_install_hint(tool)
        } else {
            String::new()
        },
    });
    version.ok()
}

async fn probe_command(tool: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    run_probe(async_command(tool), args).await
}

async fn run_probe(
    mut cmd: tokio::process::Command,
    args: &[&str],
) -> std::io::Result<std::process::Output> {
    let tool = cmd.as_std().get_program().to_string_lossy().into_owned();
    cmd.args(args)
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null());
    tokio::time::timeout(std::time::Duration::from_secs(8), cmd.output())
        .await
        .map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("{tool} timed out after 8s"),
            )
        })?
}

async fn tool_version(tool: &str, arg: &str) -> std::io::Result<String> {
    let out = probe_command(tool, &[arg]).await?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .lines()
        .next()
        .filter(|_| out.status.success())
        .map(|line| line.trim().to_string())
        .ok_or_else(|| std::io::Error::other(format!("{tool} did not report its version")))
}

async fn probe_libplacebo(report: &mut ProbeReport) {
    let filters = probe_command("ffmpeg", &["-hide_banner", "-filters"]).await;
    let listed = filters
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("libplacebo"))
        .unwrap_or(false);
    report.libplacebo_available = listed;

    if !listed {
        report.checks.push(ProbeCheck {
            name: "libplacebo".to_string(),
            status: CheckStatus::Fail,
            detail: "filter missing from ffmpeg build".to_string(),
            error_stderr: String::new(),
            install_hint: ProbeReport::platform_install_hint("libplacebo"),
        });
        return;
    }

    let (ok, detail, stderr, hint) = run_libplacebo_test_frame().await;
    report.gpu_test_ok = ok;
    report.gpu_detail = detail.clone();
    report.checks.push(ProbeCheck {
        name: "libplacebo".to_string(),
        status: if ok {
            CheckStatus::Pass
        } else {
            CheckStatus::Fail
        },
        detail,
        error_stderr: stderr,
        install_hint: hint,
    });
}

async fn run_libplacebo_test_frame() -> (bool, String, String, String) {
    let test = run_probe(
        shader_command(),
        &[
            "-hide_banner",
            "-loglevel",
            "warning",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:d=0.1",
            "-vf",
            "libplacebo=w=64:h=64:format=rgba",
            "-frames:v",
            "1",
            "-f",
            "null",
            "-",
        ],
    )
    .await;

    match test {
        Ok(out) if out.status.success() => (
            true,
            "Vulkan/MoltenVK 1-frame libplacebo test passed".to_string(),
            String::new(),
            String::new(),
        ),
        Ok(out) => (
            false,
            "GPU test frame failed".to_string(),
            trim_stderr(&out.stderr),
            ProbeReport::platform_install_hint("gpu"),
        ),
        Err(err) => (
            false,
            "failed to run GPU test frame".to_string(),
            err.to_string(),
            ProbeReport::platform_install_hint("gpu"),
        ),
    }
}

async fn probe_encoders(report: &mut ProbeReport) {
    let listed_out = probe_command("ffmpeg", &["-hide_banner", "-encoders"])
        .await
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    for name in PROBED_ENCODERS {
        let listed = listed_out.contains(name);
        let probe = probe_single_encoder(name, listed).await;
        report.encoders.push(probe);
    }

    if let Some(x265) = report.encoders.iter().find(|e| e.name == "libx265") {
        report.checks.push(ProbeCheck {
            name: "libx265".to_string(),
            status: x265.status,
            detail: x265.detail.clone(),
            error_stderr: x265.error_stderr.clone(),
            install_hint: if x265.test_encode_ok {
                String::new()
            } else {
                ProbeReport::platform_install_hint("ffmpeg")
            },
        });
    }
}

async fn probe_single_encoder(name: &str, listed: bool) -> EncoderProbe {
    let miss_status = if name == "libx265" {
        CheckStatus::Fail
    } else {
        CheckStatus::Warn
    };
    if !listed {
        return EncoderProbe {
            name: name.to_string(),
            listed: false,
            test_encode_ok: false,
            status: miss_status,
            detail: "not built into ffmpeg".to_string(),
            error_stderr: String::new(),
        };
    }

    let out = run_encoder_test_encode(name).await;
    match out {
        Ok(res) if res.status.success() => EncoderProbe {
            name: name.to_string(),
            listed: true,
            test_encode_ok: true,
            status: CheckStatus::Pass,
            detail: "2-frame test encode passed".to_string(),
            error_stderr: String::new(),
        },
        Ok(res) => EncoderProbe {
            name: name.to_string(),
            listed: true,
            test_encode_ok: false,
            status: miss_status,
            detail: "Test encode failed".into(),
            error_stderr: trim_stderr(&res.stderr),
        },
        Err(err) => EncoderProbe {
            name: name.to_string(),
            listed: true,
            test_encode_ok: false,
            status: miss_status,
            detail: err.to_string(),
            error_stderr: err.to_string(),
        },
    }
}

async fn run_encoder_test_encode(name: &str) -> std::io::Result<std::process::Output> {
    if name == "hevc_vaapi" {
        return probe_command(
            "ffmpeg",
            &[
                "-hide_banner",
                "-loglevel",
                "error",
                "-vaapi_device",
                "/dev/dri/renderD128",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=128x128:d=0.1",
                "-vf",
                "format=nv12,hwupload",
                "-frames:v",
                "2",
                "-c:v",
                "hevc_vaapi",
                "-f",
                "null",
                "-",
            ],
        )
        .await;
    }
    probe_command(
        "ffmpeg",
        &[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=128x128:d=0.1",
            "-frames:v",
            "2",
            "-pix_fmt",
            if name == "libx265" {
                "yuv420p10le"
            } else {
                "yuv420p"
            },
            "-c:v",
            name,
            "-f",
            "null",
            "-",
        ],
    )
    .await
}

fn probe_shaders(report: &mut ProbeReport, override_dir: Option<&Path>) {
    let dir = discover_shader_dir(override_dir);
    report.shader_dir = dir.clone();

    let mut found_count = 0usize;
    let required = ShaderPreset::unique_shader_files();
    for file in &required {
        let candidate: Option<PathBuf> = dir.as_ref().map(|d| d.join(file)).filter(|p| p.is_file());
        let exists = candidate.is_some();
        if exists {
            found_count += 1;
        }
        report.shaders.push(ShaderAvailability {
            file: (*file).to_string(),
            exists,
            path: candidate,
        });
    }

    let status = if found_count == required.len() {
        CheckStatus::Pass
    } else if found_count > 0 {
        CheckStatus::Warn
    } else {
        CheckStatus::Fail
    };
    let detail = match dir {
        Some(d) => format!(
            "{found_count}/{} HQ shaders in {}",
            required.len(),
            d.display()
        ),
        None => "no Anime4K shader directory found".to_string(),
    };
    report.checks.push(ProbeCheck {
        name: "shaders".to_string(),
        status,
        detail,
        error_stderr: String::new(),
        install_hint: if found_count == required.len() {
            String::new()
        } else {
            ProbeReport::platform_install_hint("shaders")
        },
    });
}

fn trim_stderr(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim();
    if trimmed.chars().count() > 600 {
        trimmed.chars().take(600).collect::<String>() + "..."
    } else {
        trimmed.to_string()
    }
}
