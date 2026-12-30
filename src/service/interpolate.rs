use std::path::Path;

use tokio::process::Child;
use tokio::sync::{mpsc, watch};

use crate::domain::config::EncodeConfig;
use crate::domain::queue::JobProgress;
use crate::error::AppError;
use crate::infra::ffmpeg::stderr_tail;
use crate::infra::ffprobe::MediaInfo;
use crate::service::rife_run::{
    EncoderOptions, RifeRunner, spawn_decoder, spawn_encoder, spawn_encoder_with_options,
    stream_enc_progress,
};

mod chunks;
use chunks::{FeedParams, feed_chunks};

/// Request parameters for interpolating a video (or sample window) through RIFE + shaders + x265.
pub struct InterpolateRequest<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    pub media: &'a MediaInfo,
    pub config: &'a EncodeConfig,
    pub filter_graph: &'a str,
    pub sample_window: Option<(f64, u32)>,
}

/// Runs continuous decode -> chunked RIFE (with scene-cut gating) -> shader + libx265 encode.
pub async fn run_rife_encode(
    req: &InterpolateRequest<'_>,
    progress_tx: mpsc::Sender<JobProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let runner = RifeRunner::discover()?;
    let (target_fps, max_out, total_out) = resolve_targets(req);
    let mut decoder = spawn_decoder(req)?;
    let mut encoder = spawn_encoder(req, target_fps)?;
    let feed = build_feed_params(
        &runner,
        req,
        (target_fps, max_out, total_out),
        Some(progress_tx.clone()),
    );
    let res = drive_pipeline(feed, (&mut decoder, &mut encoder), total_out, cancel_rx).await;
    let _ = decoder.kill().await;
    if res.is_err() {
        let _ = encoder.kill().await;
    }
    res
}

/// Runs one RIFE pass and feeds both a plain-scaled encoder and a shader encoder concurrently.
pub async fn run_rife_pair(
    plain_req: &InterpolateRequest<'_>,
    shader_req: &InterpolateRequest<'_>,
    preset: &str,
    progress_tx: mpsc::Sender<JobProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let runner = RifeRunner::discover()?;
    let (target_fps, max_out, total_out) = resolve_targets(shader_req);
    let mut decoder = spawn_decoder(shader_req)?;
    let mut enc_plain = spawn_encoder_with_options(
        plain_req,
        EncoderOptions {
            target_fps,
            preset,
            use_shader_device: false,
        },
    )?;
    let mut enc_shader = spawn_encoder_with_options(
        shader_req,
        EncoderOptions {
            target_fps,
            preset,
            use_shader_device: true,
        },
    )?;
    let feed = build_feed_params(
        &runner,
        shader_req,
        (target_fps, max_out, total_out),
        Some(progress_tx.clone()),
    );
    let res = drive_pair_pipeline(
        feed,
        (&mut decoder, &mut enc_plain, &mut enc_shader),
        total_out,
        cancel_rx,
    )
    .await;
    let _ = decoder.kill().await;
    if res.is_err() {
        let _ = enc_plain.kill().await;
        let _ = enc_shader.kill().await;
    }
    res
}

fn resolve_targets(req: &InterpolateRequest<'_>) -> (f64, Option<u64>, u64) {
    let target_fps = req.config.output_fps.effective_fps(req.media.fps);
    let max_out = req
        .sample_window
        .map(|(_, d)| (f64::from(d) * target_fps).round().max(1.0) as u64);
    let total_out = max_out.unwrap_or_else(|| {
        req.config
            .output_fps
            .output_frame_count(req.media.estimated_frames, req.media.fps)
    });
    (target_fps, max_out, total_out)
}

fn build_feed_params<'a>(
    runner: &'a RifeRunner,
    req: &InterpolateRequest<'_>,
    targets: (f64, Option<u64>, u64),
    progress_tx: Option<mpsc::Sender<JobProgress>>,
) -> FeedParams<'a> {
    let (target_fps, max_out, total_out) = targets;
    FeedParams {
        runner,
        dims: (req.media.width, req.media.height),
        frame_bytes: (req.media.width as usize) * (req.media.height as usize) * 3,
        src_fps: req.media.fps,
        dst_fps: target_fps,
        max_out,
        total_out,
        progress_tx,
    }
}

async fn drive_pipeline(
    feed: FeedParams<'_>,
    procs: (&mut Child, &mut Child),
    total_out: u64,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let (decoder, encoder) = procs;
    let (dec_out, dec_err) = take_decoder_pipes(decoder)?;
    let (enc_in, enc_out, enc_err) = take_encoder_pipes(encoder, "encoder")?;
    let (discard_tx, _discard_rx) = mpsc::channel(1);
    let feed_cancel = cancel_rx.clone();

    tokio::select! {
        biased;
        _ = cancel_rx.wait_for(|stop| *stop) => Err(AppError::Cancelled),
        res = async {
            let (feed_res, dec_wait, dec_tail, enc_wait, enc_prog, enc_tail) = tokio::join!(
                feed_chunks(feed, dec_out, vec![enc_in], feed_cancel),
                decoder.wait(),
                stderr_tail(dec_err),
                encoder.wait(),
                stream_enc_progress(enc_out, total_out, discard_tx),
                stderr_tail(enc_err),
            );
            feed_res?;
            check_exit("ffmpeg", (enc_wait, enc_prog, enc_tail))?;
            check_exit("ffmpeg decode", (dec_wait, Ok(()), dec_tail))
        } => res,
    }
}

async fn drive_pair_pipeline(
    feed: FeedParams<'_>,
    procs: (&mut Child, &mut Child, &mut Child),
    total_out: u64,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let (decoder, enc_plain, enc_shader) = procs;
    let (dec_out, dec_err) = take_decoder_pipes(decoder)?;
    let (plain_in, plain_out, plain_err) = take_encoder_pipes(enc_plain, "plain encoder")?;
    let (shader_in, shader_out, shader_err) = take_encoder_pipes(enc_shader, "shader encoder")?;
    let (discard_plain, _rx_plain) = mpsc::channel(1);
    let (discard_shader, _rx_shader) = mpsc::channel(1);
    let feed_cancel = cancel_rx.clone();

    tokio::select! {
        biased;
        _ = cancel_rx.wait_for(|stop| *stop) => Err(AppError::Cancelled),
        res = async {
            let (feed_res, dec_res, plain_res, shader_res) = tokio::join!(
                feed_chunks(feed, dec_out, vec![plain_in, shader_in], feed_cancel),
                async { (decoder.wait().await, Ok(()), stderr_tail(dec_err).await) },
                async {
                    tokio::join!(
                        enc_plain.wait(),
                        stream_enc_progress(plain_out, total_out, discard_plain),
                        stderr_tail(plain_err),
                    )
                },
                async {
                    tokio::join!(
                        enc_shader.wait(),
                        stream_enc_progress(shader_out, total_out, discard_shader),
                        stderr_tail(shader_err),
                    )
                },
            );
            feed_res?;
            check_exit("ffmpeg (60 fps plain)", plain_res)?;
            check_exit("ffmpeg (60 fps shaders)", shader_res)?;
            check_exit("ffmpeg decode", dec_res)
        } => res,
    }
}

fn take_decoder_pipes(
    decoder: &mut Child,
) -> Result<(tokio::process::ChildStdout, tokio::process::ChildStderr), AppError> {
    let out = decoder
        .stdout
        .take()
        .ok_or_else(|| AppError::InvalidOutput("missing decoder stdout".into()))?;
    let err = decoder
        .stderr
        .take()
        .ok_or_else(|| AppError::InvalidOutput("missing decoder stderr".into()))?;
    Ok((out, err))
}

fn take_encoder_pipes(
    encoder: &mut Child,
    label: &str,
) -> Result<
    (
        tokio::process::ChildStdin,
        tokio::process::ChildStdout,
        tokio::process::ChildStderr,
    ),
    AppError,
> {
    let stdin = encoder
        .stdin
        .take()
        .ok_or_else(|| AppError::InvalidOutput(format!("missing {label} stdin")))?;
    let stdout = encoder
        .stdout
        .take()
        .ok_or_else(|| AppError::InvalidOutput(format!("missing {label} stdout")))?;
    let stderr = encoder
        .stderr
        .take()
        .ok_or_else(|| AppError::InvalidOutput(format!("missing {label} stderr")))?;
    Ok((stdin, stdout, stderr))
}

type ExitTuple = (
    std::io::Result<std::process::ExitStatus>,
    std::io::Result<()>,
    std::io::Result<String>,
);

fn check_exit(tool: &str, res: ExitTuple) -> Result<(), AppError> {
    let (status, prog, tail) = res;
    let status = status.map_err(AppError::Io)?;
    prog.map_err(AppError::Io)?;
    if !status.success() {
        return Err(AppError::ProcessFailed {
            tool: tool.into(),
            code: status.code(),
            stderr: tail.unwrap_or_default(),
        });
    }
    Ok(())
}
