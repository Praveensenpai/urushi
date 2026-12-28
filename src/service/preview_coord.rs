use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::Mutex;

use crate::domain::compare::SlotSource;
use crate::error::AppError;
use crate::infra::preview::{FrameCache, FrameRequest, RgbaFrame, render_frame};

/// Renders left and right comparison frames with generation-based cancellation.
#[derive(Clone)]
pub struct PreviewCoordinator {
    generation: Arc<AtomicU64>,
    cache: Arc<Mutex<FrameCache>>,
}

impl Default for PreviewCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

/// Paired frame output delivered to the UI thread when a generation finishes.
pub struct PreviewPair {
    pub left: Result<RgbaFrame, AppError>,
    pub right: Result<RgbaFrame, AppError>,
}

/// Input spec for rendering both sides of the comparison canvas.
pub struct PairRequest {
    pub input: PathBuf,
    pub timestamp_secs: f64,
    pub dims: (u32, u32),
    pub left_slot: SlotSource,
    pub right_slot: SlotSource,
    pub shader_dir: Option<PathBuf>,
    pub sample_path: Option<PathBuf>,
    pub sample_start_secs: f64,
}

impl PreviewCoordinator {
    pub fn new() -> Self {
        Self {
            generation: Arc::new(AtomicU64::new(0)),
            cache: Arc::new(Mutex::new(FrameCache::default())),
        }
    }

    pub fn next_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    pub async fn render_pair(&self, req: PairRequest, generation: u64) -> Option<PreviewPair> {
        let left_req = FrameRequest {
            input: req.input.clone(),
            timestamp_secs: req.timestamp_secs,
            dims: req.dims,
            slot: req.left_slot,
            shader_dir: req.shader_dir.clone(),
            sample_path: req.sample_path.clone(),
            sample_start_secs: req.sample_start_secs,
        };
        let right_req = FrameRequest {
            input: req.input,
            timestamp_secs: req.timestamp_secs,
            dims: req.dims,
            slot: req.right_slot,
            shader_dir: req.shader_dir,
            sample_path: req.sample_path,
            sample_start_secs: req.sample_start_secs,
        };

        let left = self.fetch_or_render(&left_req).await;
        if !self.is_current(generation) {
            return None;
        }
        let right = self.fetch_or_render(&right_req).await;
        if !self.is_current(generation) {
            return None;
        }
        Some(PreviewPair { left, right })
    }

    async fn fetch_or_render(&self, req: &FrameRequest) -> Result<RgbaFrame, AppError> {
        if let Some(key) = req.cache_key() {
            let mut cache = self.cache.lock().await;
            if let Some(hit) = cache.get(&key) {
                return Ok(hit);
            }
        }
        let frame = tokio::time::timeout(std::time::Duration::from_secs(45), render_frame(req))
            .await
            .map_err(|_| AppError::FrameDecode("preview timed out after 45s".into()))??;
        if let Some(key) = req.cache_key() {
            let mut cache = self.cache.lock().await;
            cache.insert(key, frame.clone());
        }
        Ok(frame)
    }
}
