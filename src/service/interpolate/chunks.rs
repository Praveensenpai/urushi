use std::path::Path;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{ChildStdin, ChildStdout};
use tokio::sync::watch;

use crate::domain::fps::{SCENE_CUT_THRESHOLD, map_frame_position, scene_diff};
use crate::domain::queue::JobProgress;
use crate::error::AppError;
use crate::service::rife_run::{
    RifeChunkArgs, RifeProgress, RifeRunner, downsample_luma, frame_png_path, write_rgb_png,
};

/// Number of source frames owned per RIFE chunk (keeps disk bounded while amortizing model load).
const CHUNK_OWNED_FRAMES: usize = 96;

pub(super) struct FeedParams<'a> {
    pub runner: &'a RifeRunner,
    pub dims: (u32, u32),
    pub frame_bytes: usize,
    pub src_fps: f64,
    pub dst_fps: f64,
    pub max_out: Option<u64>,
    pub total_out: u64,
    pub progress_tx: Option<tokio::sync::mpsc::Sender<JobProgress>>,
}

struct ChunkState {
    carry_rgb: Option<Vec<u8>>,
    carry_gray: Vec<u8>,
    global_src_start: u64,
    next_out_k: u64,
    rife_done: u64,
    started: std::time::Instant,
    rgb_buf: Vec<u8>,
}

struct ChunkData {
    k_frames: usize,
    owned: usize,
    cuts: Vec<bool>,
}

struct ChunkIo<'a> {
    in_dir: &'a Path,
    out_dir: &'a Path,
    enc_ins: &'a mut [ChildStdin],
    cancel_rx: &'a watch::Receiver<bool>,
}

pub(super) async fn feed_chunks(
    params: FeedParams<'_>,
    mut dec_out: ChildStdout,
    mut enc_ins: Vec<ChildStdin>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let mut state = ChunkState {
        carry_rgb: None,
        carry_gray: Vec::new(),
        global_src_start: 0,
        next_out_k: 0,
        rife_done: 0,
        started: std::time::Instant::now(),
        rgb_buf: vec![0u8; params.frame_bytes],
    };
    let mut eof = false;

    while !eof && params.max_out.is_none_or(|m| state.next_out_k < m) {
        let tmp = tempfile::tempdir()?;
        let in_dir = tmp.path().join("in");
        let out_dir = tmp.path().join("out");
        std::fs::create_dir_all(&in_dir)?;
        std::fs::create_dir_all(&out_dir)?;

        let (k_frames, cuts, next_carry) =
            read_chunk_to_png(&params, &mut dec_out, &in_dir, &mut state).await?;
        eof = next_carry.is_none();
        if k_frames == 0 {
            break;
        }
        let owned = if eof {
            k_frames
        } else {
            k_frames.saturating_sub(1)
        };
        let chunk = ChunkData {
            k_frames,
            owned,
            cuts,
        };
        let mut io = ChunkIo {
            in_dir: &in_dir,
            out_dir: &out_dir,
            enc_ins: &mut enc_ins,
            cancel_rx: &cancel_rx,
        };
        emit_chunk(&params, &chunk, &mut state, &mut io).await?;
        state.global_src_start += owned as u64;
        state.carry_rgb = next_carry.map(|(rgb, gray)| {
            state.carry_gray = gray;
            rgb
        });
    }
    for enc_in in &mut enc_ins {
        enc_in.shutdown().await?;
    }
    Ok(())
}

type ReadChunkResult = (usize, Vec<bool>, Option<(Vec<u8>, Vec<u8>)>);

async fn write_png_async(
    path: std::path::PathBuf,
    dims: (u32, u32),
    data: Vec<u8>,
) -> Result<(), AppError> {
    tokio::task::spawn_blocking(move || write_rgb_png(&path, dims.0, dims.1, &data))
        .await
        .map_err(|err| AppError::InvalidOutput(format!("png task failed: {err}")))?
}

async fn read_chunk_to_png(
    params: &FeedParams<'_>,
    dec_out: &mut ChildStdout,
    in_dir: &Path,
    state: &mut ChunkState,
) -> Result<ReadChunkResult, AppError> {
    let target_len = CHUNK_OWNED_FRAMES + 1;
    let mut count = 0usize;
    let mut cuts = Vec::with_capacity(target_len);
    let mut prev_gray = Vec::new();
    let mut last_rgb = Vec::new();

    if let Some(carried) = state.carry_rgb.take() {
        let data = carried.clone();
        write_png_async(frame_png_path(in_dir, 0), params.dims, data).await?;
        prev_gray = std::mem::take(&mut state.carry_gray);
        last_rgb = carried;
        count = 1;
    }

    while count < target_len {
        if !read_exact_frame(dec_out, &mut state.rgb_buf).await? {
            cuts.push(false);
            return Ok((count, cuts, None));
        }
        let curr_gray = downsample_luma(
            &state.rgb_buf,
            params.dims.0 as usize,
            params.dims.1 as usize,
        );
        if count > 0 {
            cuts.push(scene_diff(&prev_gray, &curr_gray) > SCENE_CUT_THRESHOLD);
        }
        let data = state.rgb_buf.clone();
        write_png_async(frame_png_path(in_dir, count), params.dims, data).await?;
        prev_gray = curr_gray;
        last_rgb.clone_from(&state.rgb_buf);
        count += 1;
    }
    cuts.push(false);
    Ok((count, cuts, Some((last_rgb, prev_gray))))
}

async fn read_exact_frame(reader: &mut ChildStdout, buf: &mut [u8]) -> Result<bool, AppError> {
    let mut filled = 0usize;
    while filled < buf.len() {
        let n = reader.read(&mut buf[filled..]).await?;
        if n == 0 {
            return if filled == 0 {
                Ok(false)
            } else {
                Err(AppError::FrameDecode("truncated rawvideo frame".into()))
            };
        }
        filled += n;
    }
    Ok(true)
}

async fn emit_chunk(
    params: &FeedParams<'_>,
    chunk: &ChunkData,
    state: &mut ChunkState,
    io: &mut ChunkIo<'_>,
) -> Result<(), AppError> {
    let ratio = params.dst_fps / params.src_fps;
    let m_chunk = ((chunk.k_frames as f64) * ratio)
        .round()
        .max(chunk.k_frames as f64) as usize;
    if chunk.k_frames >= 2 {
        let progress = params.progress_tx.as_ref().map(|tx| RifeProgress {
            base_frames: state.rife_done,
            total_frames: params.total_out,
            tx,
            started: state.started,
        });
        params
            .runner
            .interpolate_dir(
                RifeChunkArgs {
                    in_dir: io.in_dir,
                    out_dir: io.out_dir,
                    target_frames: m_chunk as u64,
                    progress,
                },
                io.cancel_rx.clone(),
            )
            .await?;
        state.rife_done = (state.rife_done + m_chunk as u64).min(params.total_out);
    }
    let src_end = state.global_src_start as f64 + chunk.owned as f64;
    let t_step = params.src_fps / params.dst_fps;
    while params.max_out.is_none_or(|m| state.next_out_k < m) {
        let global_pos = state.next_out_k as f64 * t_step;
        if chunk.owned > 0 && global_pos >= src_end {
            break;
        }
        let local_pos = global_pos - state.global_src_start as f64;
        let frame_path = select_frame_path(io.in_dir, io.out_dir, chunk, (local_pos, m_chunk));
        let bytes = tokio::fs::read(&frame_path).await?;
        for enc_in in io.enc_ins.iter_mut() {
            enc_in.write_all(&bytes).await?;
        }
        state.next_out_k += 1;
        if chunk.owned == 0 {
            break;
        }
    }
    Ok(())
}

fn select_frame_path(
    in_dir: &Path,
    out_dir: &Path,
    chunk: &ChunkData,
    pos: (f64, usize),
) -> std::path::PathBuf {
    let (local_pos, m_chunk) = pos;
    let mapping = map_frame_position(local_pos, chunk.k_frames);
    let cut = chunk.cuts.get(mapping.left).copied().unwrap_or(false);
    match mapping.direct_source_index(cut) {
        Some(src_idx) => frame_png_path(in_dir, src_idx),
        None if chunk.k_frames < 2 => frame_png_path(in_dir, 0),
        None => {
            let rife_idx = ((local_pos * (m_chunk as f64 / chunk.k_frames as f64)).round()
                as usize)
                .min(m_chunk.saturating_sub(1));
            frame_png_path(out_dir, rife_idx)
        }
    }
}
