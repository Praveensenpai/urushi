# CODEBASE.md: urushi Semantic Digest

> **Notice**: AI-optimized semantic index. Do not write narrative prose. Keep token density high.

## 1. System Topology & Data Flow
```text
Entrypoint ──> CLI/Parser ──> Domain Logic ──> Infra/IO
```

## 2. Global Constraints & Architecture Patterns
- **Primary Language**: Rust 2021 edition
- **Architectural Paradigm**: Role-based (domain/, infra/, api/cli/, tui/)
- **Hard Constraints**: <400 lines/file, <60 lines/fn, zero production unwrap(), 0 warnings.
- **Target Distribution**: Linux x86_64 standalone binary

## 3. Module & Interface Skeleton

### `src/app/batch.rs` (Role: general, Lines: 181)
- **Responsibility**: Core general logic in src/app/batch.rs
- **Imports**: use super :: { AppState , SharedState , tasks :: trigger_batch_run , ui_sync :: refresh_batch_on_ui } , use crate :: { MainWindow , domain :: queue :: { JobProgress , JobState , QueueItem } , infra :: storage :: { save_config , save_queue } , } , use slint :: ComponentHandle , use std :: { path :: PathBuf , sync :: Arc } 

### `src/app/cli.rs` (Role: cli, Lines: 214)
- **Responsibility**: Core cli logic in src/app/cli.rs
- **Imports**: use std :: path :: PathBuf , use crate :: domain :: fps :: OutputFps , use crate :: domain :: preset :: ShaderPreset , use crate :: error :: AppError 
- **Types & Enums**:
  ```rust
  pub struct LaunchOptions
  pub enum AutoAction
  ```
- **Public Functions & Signatures**:
  ```rust
  fn auto_action (& self) -> Option < AutoAction >
  fn parse_args (args : impl IntoIterator < Item = String >) -> Result < LaunchOptions , AppError >
  ```

### `src/app/motion_test.rs` (Role: general, Lines: 176)
- **Responsibility**: Core general logic in src/app/motion_test.rs
- **Imports**: use std :: time :: { Duration , Instant } , use slint :: { SharedString , Weak } , use tokio :: sync :: { mpsc , watch } , use crate :: MainWindow , use crate :: app :: SharedState , use crate :: app :: ui_sync :: { refresh_batch_on_ui , refresh_inspector_on_ui } , use crate :: domain :: motion_test :: { MotionTestBundle , MotionVariant } , use crate :: error :: AppError , use crate :: infra :: preview :: play_video_loop , use crate :: service :: motion_test :: { MotionProgress , MotionTestRequest , run_motion_test } 
- **Public Functions & Signatures**:
  ```rust
  fn start (weak : Weak < MainWindow > , state : SharedState , seconds : u32)
  fn play_variant (weak : & Weak < MainWindow > , state : & SharedState , index : usize)
  fn refresh_motion_on_ui (weak : & Weak < MainWindow > , state : & SharedState)
  fn cleanup_bundle_dir (bundle : & MotionTestBundle)
  ```

### `src/app/sample.rs` (Role: general, Lines: 136)
- **Responsibility**: Core general logic in src/app/sample.rs
- **Imports**: use super :: { tasks :: trigger_preview , ui_sync :: { refresh_batch_on_ui , refresh_inspector_on_ui } , } , use crate :: service :: sample_verify :: { SampleRequest , run_sample_verify } , use crate :: { MainWindow , app :: SharedState , domain :: queue :: { JobProgress , SampleEstimate } , error :: AppError , } , use slint :: Weak , use std :: time :: { Duration , Instant } , use tokio :: sync :: { mpsc , watch } 
- **Public Functions & Signatures**:
  ```rust
  fn start (weak : Weak < MainWindow > , state : SharedState , seconds : u32)
  ```

### `src/app/tasks.rs` (Role: general, Lines: 317)
- **Responsibility**: Core general logic in src/app/tasks.rs
- **Imports**: use std :: path :: PathBuf , use std :: sync :: Arc , use slint :: { SharedString , Weak } , use tokio :: sync :: { mpsc , watch } , use crate :: MainWindow , use crate :: app :: SharedState , use crate :: app :: cli :: AutoAction , use crate :: app :: motion_test , use crate :: app :: sample , use crate :: app :: ui_sync :: { apply_probe_to_ui , frame_to_image , refresh_batch_on_ui , refresh_inspector_on_ui , sync_timeline , } , use crate :: domain :: queue :: { JobProgress , JobState , QueueItem } , use crate :: infra :: ffprobe :: probe_media , use crate :: infra :: probe :: run_preflight , use crate :: infra :: storage :: save_queue , use crate :: service :: batch_runner :: { BatchJob , process_queue_item } , use crate :: service :: preview_coord :: PairRequest 
- **Public Functions & Signatures**:
  ```rust
  fn trigger_preflight (weak : Weak < MainWindow > , state : SharedState , initial_file : Option < PathBuf > , auto_action : Option < AutoAction > ,)
  fn load_active_file (weak : Weak < MainWindow > , state : SharedState , path : PathBuf , auto_action : Option < AutoAction > ,)
  fn trigger_preview (weak : Weak < MainWindow > , state : SharedState)
  fn trigger_batch_run (weak : Weak < MainWindow > , state : SharedState)
  ```

### `src/app/ui_sync.rs` (Role: tui, Lines: 375)
- **Responsibility**: Core tui logic in src/app/ui_sync.rs
- **Imports**: use std :: rc :: Rc , use slint :: { Image , ModelRc , SharedPixelBuffer , SharedString , VecModel , Weak } , use crate :: app :: { AppState , SharedState } , use crate :: domain :: format :: { format_bytes , format_duration , format_fps , format_timestamp } , use crate :: domain :: fps :: OutputFps , use crate :: domain :: probe :: ProbeReport , use crate :: domain :: queue :: { JobState , QueueItem } , use crate :: infra :: preview :: RgbaFrame , use crate :: { BatchRow , MainWindow , ProbeRow , ShaderItem } 
- **Public Functions & Signatures**:
  ```rust
  fn frame_to_image (frame : RgbaFrame) -> Image
  fn sync_timeline (weak : & Weak < MainWindow > , state : & SharedState)
  fn refresh_inspector_on_ui (weak : & Weak < MainWindow > , state : & SharedState)
  fn refresh_batch_on_ui (weak : & Weak < MainWindow > , state : & SharedState)
  fn apply_probe_to_ui (ui : & MainWindow , report : & ProbeReport)
  ```

### `src/app/update.rs` (Role: general, Lines: 219)
- **Responsibility**: Core general logic in src/app/update.rs
- **Imports**: use std :: sync :: Arc , use slint :: { ComponentHandle , SharedString , Weak } , use crate :: MainWindow , use crate :: app :: SharedState , use crate :: infra :: storage :: save_config , use crate :: service :: update_install :: { InstallOutcome , check_github_updates , install_update } , use crate :: service :: updater :: { CURRENT_VERSION , UpdateCandidate } 
- **Types & Enums**:
  ```rust
  pub enum UpdateState
  ```
- **Public Functions & Signatures**:
  ```rust
  fn refresh_update_on_ui (weak : & Weak < MainWindow > , state : & SharedState)
  fn bind_update_callbacks (ui : & MainWindow , state : & SharedState)
  ```

### `src/app.rs` (Role: general, Lines: 385)
- **Responsibility**: Core general logic in src/app.rs
- **Imports**: use std :: path :: PathBuf , use std :: sync :: { Arc , Mutex } , use slint :: ComponentHandle , use tokio :: runtime :: Handle , use tokio :: sync :: watch , use crate :: MainWindow , use crate :: domain :: compare :: { SlotSource , clamp_split } , use crate :: domain :: config :: { CrfChoice , EncodeConfig , ResolutionTarget } , use crate :: domain :: fps :: OutputFps , use crate :: domain :: motion_test :: { MOTION_TEST_SECS , MotionTestBundle } , use crate :: domain :: preset :: ShaderPreset , use crate :: domain :: probe :: ProbeReport , use crate :: domain :: queue :: { QueueItem , SampleEstimate } , use crate :: infra :: ffprobe :: MediaInfo , use crate :: infra :: preview :: launch_mpv , use crate :: infra :: storage :: { load_config , load_queue , save_config } , use crate :: service :: preview_coord :: PreviewCoordinator , use batch :: { bind_batch_callbacks , push_queue_item } , use motion_test :: refresh_motion_on_ui , use tasks :: { load_active_file , trigger_preflight , trigger_preview } , use ui_sync :: { refresh_batch_on_ui , refresh_inspector_on_ui , sync_timeline } , use update :: { UpdateState , bind_update_callbacks , refresh_update_on_ui } 
- **Types & Enums**:
  ```rust
  pub struct AppState
  ```
- **Public Functions & Signatures**:
  ```rust
  fn new (rt : Handle) -> Self
  fn right_slot (& self) -> SlotSource
  fn bind_and_start (ui : & MainWindow , state : & SharedState , opts : cli :: LaunchOptions)
  ```

### `src/domain/compare.rs` (Role: domain, Lines: 36)
- **Responsibility**: Core domain logic in src/domain/compare.rs
- **Imports**: use crate :: domain :: preset :: ShaderPreset 
- **Types & Enums**:
  ```rust
  pub enum SlotSource
  ```
- **Public Functions & Signatures**:
  ```rust
  fn label (self , crf : u8) -> String
  fn clamp_split (ratio : f32) -> f32
  ```

### `src/domain/config.rs` (Role: domain, Lines: 353)
- **Responsibility**: Core domain logic in src/domain/config.rs
- **Imports**: use std :: path :: { Path , PathBuf } , use serde :: { Deserialize , Serialize } , use crate :: domain :: fps :: OutputFps , use crate :: domain :: preset :: ShaderPreset 
- **Types & Enums**:
  ```rust
  pub enum CrfChoice
  pub enum ResolutionTarget
  pub struct EncodeConfig
  pub struct EncodeRequest
  ```
- **Public Functions & Signatures**:
  ```rust
  fn value (self) -> u8
  fn index (self) -> usize
  fn from_index (idx : usize) -> Self
  fn index (self) -> usize
  fn from_index (idx : usize) -> Self
  fn label (self) -> & 'static str
  fn dimensions (self , src_w : u32 , src_h : u32) -> (u32 , u32)
  fn escape_filter_path (path : & Path) -> String
  fn libplacebo_filter (dims : (u32 , u32) , bundle_path : & Path , cache_dir : Option < & Path > , format : & str ,) -> String
  fn build_encode_args (& self , req : & EncodeRequest < '_ >) -> Vec < String >
  fn resolve_output_path (& self , input : & Path) -> PathBuf
  fn part_path (final_path : & Path) -> PathBuf
  ```

### `src/domain/format.rs` (Role: domain, Lines: 84)
- **Responsibility**: Core domain logic in src/domain/format.rs
- **Public Functions & Signatures**:
  ```rust
  fn format_timestamp (secs : f64) -> String
  fn format_bytes (bytes : u64) -> String
  fn format_duration (secs : f64) -> String
  fn format_fps (fps : f64) -> String
  fn parse_ffmpeg_time (raw : & str) -> Option < f64 >
  ```

### `src/domain/fps.rs` (Role: domain, Lines: 172)
- **Responsibility**: Core domain logic in src/domain/fps.rs
- **Imports**: use serde :: { Deserialize , Serialize } 
- **Types & Enums**:
  ```rust
  pub enum OutputFps
  pub struct FrameMapping
  ```
- **Public Functions & Signatures**:
  ```rust
  fn index (self) -> usize
  fn from_index (idx : usize) -> Self
  fn target_fps (self) -> Option < f64 >
  fn label (self) -> & 'static str
  fn requires_rife (self) -> bool
  fn needs_interpolation (self , source_fps : f64) -> bool
  fn effective_fps (self , source_fps : f64) -> f64
  fn output_frame_count (self , source_frames : u64 , source_fps : f64) -> u64
  fn direct_source_index (self , cut_after_left : bool) -> Option < usize >
  fn map_frame_position (src_pos : f64 , src_len : usize) -> FrameMapping
  fn scene_diff (prev_gray : & [u8] , curr_gray : & [u8]) -> f64
  ```

### `src/domain/motion_test.rs` (Role: domain, Lines: 176)
- **Responsibility**: Core domain logic in src/domain/motion_test.rs
- **Imports**: use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub enum MotionVariant
  pub struct MotionTestBundle
  ```
- **Public Functions & Signatures**:
  ```rust
  fn from_index (idx : usize) -> Option < Self >
  fn file_name (self) -> & 'static str
  fn badge_text (self) -> & 'static str
  fn badge_accent_rgba (self) -> [u8 ; 4]
  fn has_60fps (& self) -> bool
  fn path_for (& self , variant : MotionVariant) -> Option < & Path >
  fn summary (& self) -> String
  fn grid_label (& self) -> & 'static str
  fn grid_pane_dims (src : (u32 , u32) , four_way : bool) -> (u32 , u32)
  ```

### `src/domain/preset.rs` (Role: domain, Lines: 160)
- **Responsibility**: Core domain logic in src/domain/preset.rs
- **Imports**: use serde :: { Deserialize , Serialize } 
- **Types & Enums**:
  ```rust
  pub enum ShaderPreset
  ```
- **Public Functions & Signatures**:
  ```rust
  fn index (self) -> usize
  fn from_index (idx : usize) -> Option < Self >
  fn from_mode_number (mode : u8) -> Option < Self >
  fn short_label (self) -> & 'static str
  fn shaders (self) -> & 'static [& 'static str]
  fn unique_shader_files () -> Vec < & 'static str >
  ```

### `src/domain/probe.rs` (Role: domain, Lines: 169)
- **Responsibility**: Core domain logic in src/domain/probe.rs
- **Imports**: use std :: path :: PathBuf , use serde :: { Deserialize , Serialize } , use crate :: domain :: preset :: ShaderPreset 
- **Types & Enums**:
  ```rust
  pub enum CheckStatus
  pub struct ProbeCheck
  pub struct EncoderProbe
  pub struct ShaderAvailability
  pub struct ProbeReport
  ```
- **Public Functions & Signatures**:
  ```rust
  fn label (self) -> & 'static str
  fn ready_for_baking (& self) -> bool
  fn rife_ready (& self) -> bool
  fn ready_for_fps (& self , fps : crate :: domain :: fps :: OutputFps) -> bool
  fn missing_shaders_for (& self , preset : ShaderPreset) -> Vec < & 'static str >
  fn preset_available (& self , preset : ShaderPreset) -> bool
  fn summary_text (& self) -> String
  fn platform_install_hint (tool : & str) -> String
  ```

### `src/domain/queue.rs` (Role: domain, Lines: 230)
- **Responsibility**: Core domain logic in src/domain/queue.rs
- **Imports**: use std :: path :: PathBuf , use serde :: { Deserialize , Serialize } , use crate :: domain :: config :: { CrfChoice , ResolutionTarget } , use crate :: domain :: fps :: OutputFps , use crate :: domain :: preset :: ShaderPreset 
- **Types & Enums**:
  ```rust
  pub enum JobState
  pub struct JobProgress
  pub struct SampleMeasurement
  pub struct SampleEstimate
  pub struct QueueItem
  ```
- **Public Functions & Signatures**:
  ```rust
  fn label (self) -> & 'static str
  fn fraction (& self , duration_secs : f64) -> f32
  fn eta_secs (& self , duration_secs : f64) -> Option < f64 >
  fn from_measurement (m : SampleMeasurement) -> Self
  fn covers_timestamp (& self , ts_secs : f64) -> bool
  fn est_bytes_for_duration (& self , duration_secs : f64) -> u64
  fn file_name (& self) -> String
  ```

### `src/domain.rs` (Role: domain, Lines: 8)
- **Responsibility**: Core domain logic in src/domain.rs

### `src/error.rs` (Role: general, Lines: 47)
- **Responsibility**: Core general logic in src/error.rs
- **Imports**: use std :: path :: PathBuf , use thiserror :: Error 
- **Types & Enums**:
  ```rust
  pub enum AppError
  ```

### `src/infra/ffmpeg.rs` (Role: infra, Lines: 176)
- **Responsibility**: Core infra logic in src/infra/ffmpeg.rs
- **Imports**: use std :: path :: Path , use std :: process :: Stdio , use super :: tools :: shader_command , use tokio :: io :: { AsyncBufReadExt , AsyncRead , AsyncReadExt , BufReader } , use tokio :: sync :: { mpsc , watch } , use crate :: domain :: format :: parse_ffmpeg_time , use crate :: domain :: queue :: JobProgress , use crate :: error :: AppError 
- **Public Functions & Signatures**:
  ```rust
  async fn run_ffmpeg_with_progress (args : & [String] , total_frames : u64 , progress_tx : mpsc :: Sender < JobProgress > , mut cancel_rx : watch :: Receiver < bool > ,) -> Result < () , AppError >
  fn apply_progress_line (progress : & mut JobProgress , line : & str) -> bool
  async fn cleanup_part_file (path : & Path)
  ```

### `src/infra/ffprobe.rs` (Role: infra, Lines: 289)
- **Responsibility**: Core infra logic in src/infra/ffprobe.rs
- **Imports**: use std :: path :: Path , use super :: tools :: async_command , use serde_json :: Value , use crate :: error :: AppError 
- **Types & Enums**:
  ```rust
  pub struct MediaInfo
  ```
- **Public Functions & Signatures**:
  ```rust
  fn frame_timestamp (& self , target : f64) -> f64
  async fn probe_media (path : & Path) -> Result < MediaInfo , AppError >
  async fn verify_encoded_output (source : & MediaInfo , output_path : & Path , dims : (u32 , u32) , expected_fps : Option < f64 > ,) -> Result < MediaInfo , AppError >
  ```

### `src/infra/preview.rs` (Role: infra, Lines: 272)
- **Responsibility**: Core infra logic in src/infra/preview.rs
- **Imports**: use std :: collections :: VecDeque , use std :: path :: { Path , PathBuf } , use super :: tools :: { async_command , shader_command } , use crate :: domain :: compare :: SlotSource , use crate :: domain :: config :: EncodeConfig , use crate :: error :: AppError , use crate :: infra :: shaders :: { build_shader_bundle , shader_cache_dir } 
- **Types & Enums**:
  ```rust
  pub struct RgbaFrame
  pub struct CacheKey
  pub struct FrameCache
  pub struct FrameRequest
  ```
- **Public Functions & Signatures**:
  ```rust
  fn get (& mut self , key : & CacheKey) -> Option < RgbaFrame >
  fn insert (& mut self , key : CacheKey , frame : RgbaFrame)
  fn cache_key (& self) -> Option < CacheKey >
  async fn render_frame (req : & FrameRequest) -> Result < RgbaFrame , AppError >
  fn launch_mpv (input : & Path , timestamp_secs : f64 , shader_paths : & [PathBuf] ,) -> Result < () , AppError >
  fn play_video_loop (path : & Path) -> Result < () , AppError >
  ```

### `src/infra/probe/rife.rs` (Role: infra, Lines: 239)
- **Responsibility**: Core infra logic in src/infra/probe/rife.rs
- **Imports**: use std :: path :: { Path , PathBuf } , use crate :: domain :: probe :: { CheckStatus , ProbeCheck , ProbeReport } , use crate :: infra :: tools :: async_command_path 
- **Types & Enums**:
  ```rust
  pub struct RifeModel
  ```
- **Public Functions & Signatures**:
  ```rust
  fn find_rife_binary () -> Option < PathBuf >
  fn discover_rife_model (binary : & Path) -> Option < RifeModel >
  fn is_v4_model (name : & str) -> bool
  async fn probe_rife (report : & mut ProbeReport)
  ```

### `src/infra/probe.rs` (Role: infra, Lines: 358)
- **Responsibility**: Core infra logic in src/infra/probe.rs
- **Imports**: use std :: path :: { Path , PathBuf } , use super :: tools :: { async_command , shader_command } , use crate :: domain :: preset :: ShaderPreset , use crate :: domain :: probe :: { CheckStatus , EncoderProbe , ProbeCheck , ProbeReport , ShaderAvailability , } , use crate :: infra :: shaders :: discover_shader_dir 
- **Public Functions & Signatures**:
  ```rust
  async fn run_preflight (shader_override : Option < & Path >) -> ProbeReport
  ```

### `src/infra/shaders.rs` (Role: infra, Lines: 177)
- **Responsibility**: Core infra logic in src/infra/shaders.rs
- **Imports**: use std :: fs , use std :: path :: { Path , PathBuf } , use crate :: domain :: preset :: ShaderPreset , use crate :: error :: AppError 
- **Public Functions & Signatures**:
  ```rust
  fn discover_shader_dir (override_dir : Option < & Path >) -> Option < PathBuf >
  fn shader_cache_dir () -> PathBuf
  fn build_shader_bundle (shader_dir : & Path , preset : ShaderPreset) -> Result < PathBuf , AppError >
  ```

### `src/infra/storage.rs` (Role: infra, Lines: 55)
- **Responsibility**: Core infra logic in src/infra/storage.rs
- **Imports**: use std :: fs , use std :: path :: PathBuf , use crate :: domain :: config :: EncodeConfig , use crate :: domain :: queue :: { JobState , QueueItem } , use crate :: error :: AppError 
- **Public Functions & Signatures**:
  ```rust
  fn load_config () -> EncodeConfig
  fn save_config (cfg : & EncodeConfig) -> Result < () , AppError >
  fn load_queue () -> Vec < QueueItem >
  fn save_queue (items : & [QueueItem]) -> Result < () , AppError >
  ```

### `src/infra/tools.rs` (Role: infra, Lines: 53)
- **Responsibility**: Core infra logic in src/infra/tools.rs
- **Imports**: use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn command (tool : & str) -> Command
  fn async_command (tool : & str) -> tokio :: process :: Command
  fn async_command_path (path : & std :: path :: Path) -> tokio :: process :: Command
  fn shader_command () -> tokio :: process :: Command
  ```

### `src/infra.rs` (Role: infra, Lines: 7)
- **Responsibility**: Core infra logic in src/infra.rs

### `src/main.rs` (Role: general, Lines: 47)
- **Responsibility**: Core general logic in src/main.rs
- **Imports**: use std :: sync :: { Arc , Mutex } , use app :: { AppState , bind_and_start , cli } , use error :: AppError , use infra :: probe :: run_preflight 

### `src/service/batch_runner.rs` (Role: general, Lines: 173)
- **Responsibility**: Core general logic in src/service/batch_runner.rs
- **Imports**: use std :: path :: Path , use tokio :: sync :: { mpsc , watch } , use crate :: domain :: config :: { EncodeConfig , EncodeRequest } , use crate :: domain :: queue :: { JobProgress , JobState , QueueItem } , use crate :: error :: AppError , use crate :: infra :: ffmpeg :: run_ffmpeg_with_progress , use crate :: infra :: ffprobe :: { probe_media , verify_encoded_output } , use crate :: infra :: shaders :: { build_shader_bundle , shader_cache_dir } , use crate :: service :: interpolate :: { InterpolateRequest , run_rife_encode } 
- **Types & Enums**:
  ```rust
  pub struct JobOutcome
  pub struct BatchJob
  ```
- **Public Functions & Signatures**:
  ```rust
  async fn process_queue_item (job : BatchJob < '_ > , progress_tx : mpsc :: Sender < (u64 , JobProgress) > , mut cancel_rx : watch :: Receiver < bool > ,) -> JobOutcome
  ```

### `src/service/interpolate/chunks.rs` (Role: general, Lines: 252)
- **Responsibility**: Core general logic in src/service/interpolate/chunks.rs
- **Imports**: use std :: path :: Path , use tokio :: io :: { AsyncReadExt , AsyncWriteExt } , use tokio :: process :: { ChildStdin , ChildStdout } , use tokio :: sync :: watch , use crate :: domain :: fps :: { SCENE_CUT_THRESHOLD , map_frame_position , scene_diff } , use crate :: domain :: queue :: JobProgress , use crate :: error :: AppError , use crate :: service :: rife_run :: { RifeChunkArgs , RifeProgress , RifeRunner , downsample_luma , frame_png_path , write_rgb_png , } 

### `src/service/interpolate.rs` (Role: general, Lines: 266)
- **Responsibility**: Core general logic in src/service/interpolate.rs
- **Imports**: use std :: path :: Path , use tokio :: process :: Child , use tokio :: sync :: { mpsc , watch } , use crate :: domain :: config :: EncodeConfig , use crate :: domain :: queue :: JobProgress , use crate :: error :: AppError , use crate :: infra :: ffmpeg :: stderr_tail , use crate :: infra :: ffprobe :: MediaInfo , use crate :: service :: rife_run :: { EncoderOptions , RifeRunner , spawn_decoder , spawn_encoder , spawn_encoder_with_options , stream_enc_progress , } , use chunks :: { FeedParams , feed_chunks } 
- **Types & Enums**:
  ```rust
  pub struct InterpolateRequest
  ```
- **Public Functions & Signatures**:
  ```rust
  async fn run_rife_encode (req : & InterpolateRequest < '_ > , progress_tx : mpsc :: Sender < JobProgress > , cancel_rx : watch :: Receiver < bool > ,) -> Result < () , AppError >
  async fn run_rife_pair (plain_req : & InterpolateRequest < '_ > , shader_req : & InterpolateRequest < '_ > , preset : & str , progress_tx : mpsc :: Sender < JobProgress > , cancel_rx : watch :: Receiver < bool > ,) -> Result < () , AppError >
  ```

### `src/service/motion_test/grid.rs` (Role: general, Lines: 185)
- **Responsibility**: Core general logic in src/service/motion_test/grid.rs
- **Imports**: use std :: path :: { Path , PathBuf } , use std :: process :: Stdio , use tokio :: sync :: watch , use crate :: domain :: config :: { ENCODER_CODEC , EncodeConfig } , use crate :: domain :: motion_test :: { MotionVariant , grid_pane_dims } , use crate :: error :: AppError , use crate :: infra :: ffmpeg :: stderr_tail , use crate :: infra :: tools :: async_command , use crate :: service :: motion_test :: label_png :: write_label_badge 

### `src/service/motion_test/label_png.rs` (Role: general, Lines: 162)
- **Responsibility**: Core general logic in src/service/motion_test/label_png.rs
- **Imports**: use std :: fs :: File , use std :: io :: BufWriter , use std :: path :: Path , use crate :: error :: AppError 
- **Public Functions & Signatures**:
  ```rust
  fn write_label_badge (path : & Path , text : & str , accent : [u8 ; 4]) -> Result < () , AppError >
  ```

### `src/service/motion_test.rs` (Role: general, Lines: 379)
- **Responsibility**: Core general logic in src/service/motion_test.rs
- **Imports**: use std :: path :: { Path , PathBuf } , use std :: sync :: atomic :: { AtomicU64 , Ordering } , use tokio :: sync :: { mpsc , watch } , use crate :: domain :: config :: { ENCODER_CODEC , ENCODER_PIX_FMT , EncodeConfig } , use crate :: domain :: fps :: OutputFps , use crate :: domain :: motion_test :: { MotionTestBundle , MotionVariant } , use crate :: domain :: queue :: JobProgress , use crate :: error :: AppError , use crate :: infra :: ffmpeg :: { cleanup_part_file , run_ffmpeg_with_progress } , use crate :: infra :: ffprobe :: MediaInfo , use crate :: infra :: shaders :: { build_shader_bundle , shader_cache_dir } , use crate :: service :: interpolate :: { InterpolateRequest , run_rife_pair } , use crate :: service :: rife_run :: RifeRunner , use grid :: { GridRequest , build_compare_grid } 
- **Types & Enums**:
  ```rust
  pub struct MotionTestRequest
  pub struct MotionProgress
  ```
- **Public Functions & Signatures**:
  ```rust
  async fn run_motion_test (req : MotionTestRequest < '_ > , progress_tx : mpsc :: Sender < MotionProgress > , cancel_rx : watch :: Receiver < bool > ,) -> Result < MotionTestBundle , AppError >
  ```

### `src/service/preview_coord.rs` (Role: general, Lines: 105)
- **Responsibility**: Core general logic in src/service/preview_coord.rs
- **Imports**: use std :: path :: PathBuf , use std :: sync :: Arc , use std :: sync :: atomic :: { AtomicU64 , Ordering } , use tokio :: sync :: Mutex , use crate :: domain :: compare :: SlotSource , use crate :: error :: AppError , use crate :: infra :: preview :: { FrameCache , FrameRequest , RgbaFrame , render_frame } 
- **Types & Enums**:
  ```rust
  pub struct PreviewCoordinator
  pub struct PreviewPair
  pub struct PairRequest
  ```
- **Public Functions & Signatures**:
  ```rust
  fn new () -> Self
  fn next_generation (& self) -> u64
  fn is_current (& self , generation : u64) -> bool
  async fn render_pair (& self , req : PairRequest , generation : u64) -> Option < PreviewPair >
  ```

### `src/service/rife_run.rs` (Role: general, Lines: 376)
- **Responsibility**: Core general logic in src/service/rife_run.rs
- **Imports**: use std :: fs :: File , use std :: io :: BufWriter , use std :: path :: Path , use std :: process :: Stdio , use std :: time :: { Duration , Instant } , use tokio :: io :: { AsyncBufReadExt , AsyncRead , BufReader } , use tokio :: process :: Child , use tokio :: sync :: { mpsc , watch } , use crate :: domain :: config :: { ENCODER_CODEC , ENCODER_PIX_FMT , ENCODER_PRESET } , use crate :: domain :: queue :: JobProgress , use crate :: error :: AppError , use crate :: infra :: ffmpeg :: { apply_progress_line , stderr_tail } , use crate :: infra :: probe :: rife :: { discover_rife_model , find_rife_binary } , use crate :: infra :: tools :: { async_command , async_command_path , shader_command } , use crate :: service :: interpolate :: InterpolateRequest 
- **Types & Enums**:
  ```rust
  pub struct RifeRunner
  pub struct RifeProgress
  pub struct RifeChunkArgs
  pub struct EncoderOptions
  ```
- **Public Functions & Signatures**:
  ```rust
  fn discover () -> Result < Self , AppError >
  async fn interpolate_dir (& self , args : RifeChunkArgs < '_ > , mut cancel_rx : watch :: Receiver < bool > ,) -> Result < () , AppError >
  fn count_png_files (dir : & Path) -> u64
  fn downsample_luma (rgb : & [u8] , width : usize , height : usize) -> Vec < u8 >
  fn write_rgb_png (path : & Path , width : u32 , height : u32 , rgb : & [u8]) -> Result < () , AppError >
  fn frame_png_path (dir : & Path , zero_based_idx : usize) -> std :: path :: PathBuf
  fn spawn_decoder (req : & InterpolateRequest < '_ >) -> Result < Child , AppError >
  fn spawn_encoder (req : & InterpolateRequest < '_ > , target_fps : f64) -> Result < Child , AppError >
  fn spawn_encoder_with_options (req : & InterpolateRequest < '_ > , opts : EncoderOptions < '_ > ,) -> Result < Child , AppError >
  async fn stream_enc_progress (stdout : impl AsyncRead + Unpin , total_frames : u64 , tx : mpsc :: Sender < JobProgress > ,) -> std :: io :: Result < () >
  ```

### `src/service/sample_verify.rs` (Role: general, Lines: 113)
- **Responsibility**: Core general logic in src/service/sample_verify.rs
- **Imports**: use std :: path :: Path , use std :: time :: Instant , use tokio :: sync :: { mpsc , watch } , use crate :: domain :: config :: { EncodeConfig , EncodeRequest } , use crate :: domain :: queue :: { JobProgress , SampleEstimate , SampleMeasurement } , use crate :: error :: AppError , use crate :: infra :: ffmpeg :: { cleanup_part_file , run_ffmpeg_with_progress } , use crate :: infra :: ffprobe :: { MediaInfo , probe_media } , use crate :: infra :: shaders :: { build_shader_bundle , shader_cache_dir } , use crate :: service :: interpolate :: { InterpolateRequest , run_rife_encode } 
- **Types & Enums**:
  ```rust
  pub struct SampleRequest
  ```
- **Public Functions & Signatures**:
  ```rust
  async fn run_sample_verify (req : SampleRequest < '_ > , progress_tx : mpsc :: Sender < JobProgress > , mut cancel_rx : watch :: Receiver < bool > ,) -> Result < SampleEstimate , AppError >
  fn sample_path () -> std :: path :: PathBuf
  ```

### `src/service/update_install.rs` (Role: general, Lines: 264)
- **Responsibility**: Core general logic in src/service/update_install.rs
- **Imports**: use std :: path :: Path , use std :: process :: Stdio , use crate :: error :: AppError , use crate :: infra :: tools :: async_command , # [cfg (windows)] use crate :: infra :: tools :: command , use crate :: service :: updater :: { CURRENT_VERSION , GithubRelease , UpdateCandidate , current_platform_asset , parse_sha256_file , releases_api_url , select_update , } 
- **Types & Enums**:
  ```rust
  pub enum InstallOutcome
  ```
- **Public Functions & Signatures**:
  ```rust
  async fn check_github_updates (include_beta : bool) -> Result < Option < UpdateCandidate > , AppError >
  async fn install_update (candidate : & UpdateCandidate) -> Result < InstallOutcome , AppError >
  ```

### `src/service/updater.rs` (Role: general, Lines: 310)
- **Responsibility**: Core general logic in src/service/updater.rs
- **Imports**: use std :: cmp :: Ordering , use serde :: Deserialize 
- **Types & Enums**:
  ```rust
  pub struct ReleaseAsset
  pub struct GithubRelease
  pub struct UpdateCandidate
  pub struct SemVer
  pub enum PreIdent
  ```
- **Public Functions & Signatures**:
  ```rust
  fn releases_api_url () -> String
  fn parse (raw : & str) -> Option < Self >
  fn is_prerelease (& self) -> bool
  fn platform_asset_name (os : & str , arch : & str , windows_installer : bool) -> Option < & 'static str >
  fn current_platform_asset () -> Option < & 'static str >
  fn select_update (releases : & [GithubRelease] , current : & str , include_beta : bool , asset_name : & str ,) -> Option < UpdateCandidate >
  fn parse_sha256_file (contents : & str , expected_filename : & str) -> Option < String >
  ```

### `src/service.rs` (Role: general, Lines: 8)
- **Responsibility**: Core general logic in src/service.rs

## 4. Execution Lifecycle Trace
1. **Startup**: Entrypoint parses CLI flags & dispatches command.
2. **Execution**: Core domain logic processes inputs and evaluates rules.
3. **Persistence / I/O**: Domain logic calls infra for disk/terminal I/O.
4. **Exit**: Graceful termination with standard exit codes.

## 5. Build, Test & Lint Gates (Not Runtime Verification)
```bash
cargo build --release --target x86_64-unknown-linux-gnu
cargo test --all-targets
cargo clippy --all-targets -- -D warnings && cargo fmt --check
# Gates only; verify changed behavior by running the app/binary/UI.
```
