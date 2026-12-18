use anyhow::Result;
#[cfg(feature = "onnx")]
use anyhow::{bail, Context};
use forgeflow_core::config::IndexerMode;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Official EmbeddingGemma 2 task instruction prefixes (required for peak retrieval accuracy).
pub fn format_query_prompt(query: &str, code_mode: bool) -> String {
    if code_mode {
        format!("task: code retrieval | query: {query}")
    } else {
        format!("task: search result | query: {query}")
    }
}

pub fn format_document_prompt(title: &str, content: &str) -> String {
    let clean_title = if title.trim().is_empty() {
        "none"
    } else {
        title.trim()
    };
    format!("title: {clean_title} | text: {content}")
}

/// L2-normalize a vector in-place after Matryoshka (MRL) truncation (e.g., 768d -> 256d).
pub fn l2_normalize(vec: &mut [f32]) {
    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-12 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

pub trait Embedder: Send + Sync {
    fn dim(&self) -> usize;
    fn backend_name(&self) -> &'static str;
    fn embed_query(&self, query: &str, code_mode: bool) -> Result<Vec<f32>>;
    fn embed_document(&self, title: &str, content: &str) -> Result<Vec<f32>>;
    fn embed_image(&self, path: &Path) -> Result<Vec<f32>>;
}

/// Zero-dependency deterministic feature-hash embedder used as an instant offline fallback
/// when the binary is built without `--features onnx` or before model weights are downloaded.
/// Paired with SQLite FTS5 BM25 in `store.rs` for fast hybrid lexical + vector search.
pub struct LightweightHashEmbedder {
    dim: usize,
}

impl LightweightHashEmbedder {
    pub fn new(dim: usize) -> Self {
        Self { dim: dim.max(64) }
    }

    fn hash_tokens(&self, text: &str) -> Vec<f32> {
        let mut vec = vec![0.0f32; self.dim];
        for raw_tok in text
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .filter(|t| t.len() >= 2)
        {
            let h = blake3::hash(raw_tok.as_bytes());
            let bytes = h.as_bytes();
            let idx =
                u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize % self.dim;
            let sign = if bytes[4] & 1 == 0 { 1.0 } else { -1.0 };
            vec[idx] += sign;

            // Character trigram projection for fuzzy/stemming resilience
            if raw_tok.len() >= 4 {
                for win in raw_tok.as_bytes().windows(3) {
                    let th = blake3::hash(win);
                    let tb = th.as_bytes();
                    let tidx = u32::from_le_bytes([tb[0], tb[1], tb[2], tb[3]]) as usize % self.dim;
                    let tsign = if tb[4] & 1 == 0 { 0.35 } else { -0.35 };
                    vec[tidx] += tsign;
                }
            }
        }
        l2_normalize(&mut vec);
        vec
    }
}

impl Embedder for LightweightHashEmbedder {
    fn dim(&self) -> usize {
        self.dim
    }

    fn backend_name(&self) -> &'static str {
        "hybrid-fts5-hash (rebuild with --features onnx for EmbeddingGemma 2)"
    }

    fn embed_query(&self, query: &str, _code_mode: bool) -> Result<Vec<f32>> {
        Ok(self.hash_tokens(query))
    }

    fn embed_document(&self, title: &str, content: &str) -> Result<Vec<f32>> {
        Ok(self.hash_tokens(&format!("{title} {content}")))
    }

    fn embed_image(&self, path: &Path) -> Result<Vec<f32>> {
        let name = path.to_string_lossy();
        Ok(self.hash_tokens(&name))
    }
}

// ---------------------------------------------------------------------------
// Model planning, size limits, and existing-model reuse
// ---------------------------------------------------------------------------

pub const HF_REPO_ID: &str = "onnx-community/embeddinggemma-2-ONNX";
pub const HF_REPO_CACHE_DIR: &str = "models--onnx-community--embeddinggemma-2-ONNX";
pub const TEXT_HIDDEN_DIM: usize = 768;
pub const VISION_FEATURE_DIM: usize = 512;
pub const VISION_MAX_SOFT_TOKENS: usize = 280;
pub const VISION_PATCH_SIZE: usize = 16;
pub const VISION_POOLING_KERNEL: usize = 3;
pub const MAX_CONTEXT_TOKENS: usize = 8192;
/// Default download budget in decimal MB. Text + vision q8 (the default) is ~542 MB.
pub const DEFAULT_MAX_DOWNLOAD_MB: u64 = 1024;
/// Hard ceiling for opted-in downloads ("up to ~3 GB sweet spot").
pub const HARD_MAX_DOWNLOAD_MB: u64 = 3072;
const TOKENIZER_BYTES: u64 = 32_170_510;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingPrecision {
    Q8,
    Q4,
    Fp16,
    Fp32,
}

impl EmbeddingPrecision {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "q8" | "int8" | "quantized" => Some(Self::Q8),
            "q4" | "int4" => Some(Self::Q4),
            "fp16" | "f16" => Some(Self::Fp16),
            "fp32" | "f32" | "full" => Some(Self::Fp32),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Q8 => "q8",
            Self::Q4 => "q4",
            Self::Fp16 => "fp16",
            Self::Fp32 => "fp32",
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Q8 => "_quantized",
            Self::Q4 => "_q4",
            Self::Fp16 => "_fp16",
            Self::Fp32 => "",
        }
    }

    /// Highest quality first; used when downgrading to fit a download budget.
    fn fallbacks(self) -> &'static [EmbeddingPrecision] {
        match self {
            Self::Fp32 => &[Self::Fp32, Self::Fp16, Self::Q8, Self::Q4],
            Self::Fp16 => &[Self::Fp16, Self::Q8, Self::Q4],
            Self::Q8 => &[Self::Q8, Self::Q4],
            Self::Q4 => &[Self::Q4],
        }
    }

    pub fn text_model_file(self) -> String {
        format!("onnx/model{}.onnx", self.suffix())
    }

    pub fn text_data_file(self) -> String {
        format!("onnx/model{}.onnx_data", self.suffix())
    }

    pub fn vision_model_file(self) -> String {
        format!("onnx/vision_encoder{}.onnx", self.suffix())
    }

    pub fn vision_data_file(self) -> String {
        format!("onnx/vision_encoder{}.onnx_data", self.suffix())
    }

    /// Graph + external weights; measured from the Hugging Face repo.
    pub fn text_bytes(self) -> u64 {
        match self {
            Self::Q4 => 174_028_800 + 490_742,
            Self::Q8 => 313_724_928 + 495_165,
            Self::Fp16 => 542_085_120 + 425_780,
            Self::Fp32 => 1_084_170_240 + 421_421,
        }
    }

    pub fn vision_bytes(self) -> u64 {
        match self {
            Self::Q4 => 108_957_696 + 159_400,
            Self::Q8 => 195_228_672 + 162_495,
            Self::Fp16 => 335_513_088 + 112_253,
            Self::Fp32 => 671_026_176 + 121_253,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EmbeddingModelPlan {
    /// Text-only or Multimodal (only these trigger model downloads).
    pub multimodal: bool,
    pub precision: EmbeddingPrecision,
    pub requested: Option<EmbeddingPrecision>,
    pub downgraded: bool,
    pub max_download_mb: u64,
    pub files: Vec<String>,
    pub download_bytes: u64,
    pub note: Option<String>,
}

impl EmbeddingModelPlan {
    pub fn from_env(mode: IndexerMode) -> Self {
        let requested_raw = env::var("FORGEFLOW_EMBEDDING_PRECISION").ok();
        let requested = requested_raw.as_deref().and_then(EmbeddingPrecision::parse);
        let max_mb = env::var("FORGEFLOW_EMBEDDING_MAX_MB")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(DEFAULT_MAX_DOWNLOAD_MB)
            .clamp(64, HARD_MAX_DOWNLOAD_MB);
        let mut note = None;
        if let Some(raw) = requested_raw.as_deref() {
            if requested.is_none() && !raw.trim().is_empty() {
                note = Some(format!(
                    "ignoring unknown FORGEFLOW_EMBEDDING_PRECISION={raw:?} (use q4|q8|fp16|fp32)"
                ));
            }
        }
        Self::resolve(
            mode != IndexerMode::Disabled,
            mode == IndexerMode::Multimodal,
            requested,
            max_mb,
            note,
        )
    }

    pub fn resolve(
        enabled: bool,
        multimodal: bool,
        requested: Option<EmbeddingPrecision>,
        max_download_mb: u64,
        mut note: Option<String>,
    ) -> Self {
        let max_mb = max_download_mb.clamp(64, HARD_MAX_DOWNLOAD_MB);
        let max_bytes = max_mb.saturating_mul(1_000_000);
        // Auto mode prefers q8 (near-fp32 quality, CPU-friendly, ~542 MB text+vision);
        // fp16/fp32 are opt-in because fp16 matmuls are slow on many CPUs.
        let candidates: &[EmbeddingPrecision] = match requested {
            Some(p) => p.fallbacks(),
            None => &[EmbeddingPrecision::Q8, EmbeddingPrecision::Q4],
        };
        let mut chosen = candidates[0];
        let mut chosen_bytes = Self::bytes_for(enabled, multimodal, chosen);
        for &candidate in candidates {
            let bytes = Self::bytes_for(enabled, multimodal, candidate);
            if bytes <= max_bytes {
                chosen = candidate;
                chosen_bytes = bytes;
                break;
            }
        }
        let downgraded = requested.is_some_and(|r| chosen != r);
        if downgraded {
            note = Some(format!(
                "requested {} needs {} MB, over the {} MB download limit; using {} ({} MB)",
                requested.unwrap().as_str(),
                Self::megabytes(Self::bytes_for(enabled, multimodal, requested.unwrap())),
                max_mb,
                chosen.as_str(),
                Self::megabytes(chosen_bytes)
            ));
        } else if enabled && chosen_bytes > max_bytes {
            note = Some(format!(
                "even {} needs {} MB, over the {} MB download limit",
                chosen.as_str(),
                Self::megabytes(chosen_bytes),
                max_mb
            ));
        }
        Self {
            multimodal,
            precision: chosen,
            requested,
            downgraded,
            max_download_mb: max_mb,
            files: Self::files_for(enabled, multimodal, chosen),
            download_bytes: chosen_bytes,
            note,
        }
    }

    fn files_for(enabled: bool, multimodal: bool, precision: EmbeddingPrecision) -> Vec<String> {
        if !enabled {
            return Vec::new();
        }
        let mut files = vec![
            "tokenizer.json".to_string(),
            precision.text_model_file(),
            precision.text_data_file(),
        ];
        if multimodal {
            files.push(precision.vision_model_file());
            files.push(precision.vision_data_file());
        }
        files
    }

    fn bytes_for(enabled: bool, multimodal: bool, precision: EmbeddingPrecision) -> u64 {
        if !enabled {
            return 0;
        }
        let mut bytes = TOKENIZER_BYTES + precision.text_bytes();
        if multimodal {
            bytes += precision.vision_bytes();
        }
        bytes
    }

    pub fn megabytes(bytes: u64) -> u64 {
        bytes.div_ceil(1_000_000)
    }

    pub fn download_mb(&self) -> u64 {
        Self::megabytes(self.download_bytes)
    }

    pub fn fits_budget(&self) -> bool {
        self.download_bytes <= self.max_download_mb.saturating_mul(1_000_000)
    }
}

/// Where a complete set of model files was found or fetched.
#[derive(Debug, Clone)]
pub struct ResolvedModelFiles {
    pub tokenizer: PathBuf,
    pub text_model: PathBuf,
    pub vision_model: Option<PathBuf>,
    pub source: PathBuf,
    pub reused_cached: bool,
}

/// Status report for `forgeflow doctor` (does not download anything).
#[derive(Debug, Clone)]
pub struct EmbeddingModelStatus {
    pub mode: String,
    pub precision: String,
    pub download_mb: u64,
    pub max_download_mb: u64,
    pub cached: bool,
    pub cache_dir: Option<PathBuf>,
    pub runtime_available: bool,
    pub note: Option<String>,
}

impl EmbeddingModelStatus {
    pub fn fits_budget(&self) -> bool {
        self.download_mb <= self.max_download_mb
    }
}

pub fn embedding_model_status(mode: IndexerMode) -> EmbeddingModelStatus {
    let plan = EmbeddingModelPlan::from_env(mode);
    let cached = find_cached_model(&plan);
    EmbeddingModelStatus {
        mode: if plan.multimodal {
            "multimodal text+image".to_string()
        } else if mode == IndexerMode::Disabled {
            "disabled".to_string()
        } else {
            "text-only".to_string()
        },
        precision: plan.precision.as_str().to_string(),
        download_mb: plan.download_mb(),
        max_download_mb: plan.max_download_mb,
        cached: cached.is_some(),
        cache_dir: cached.map(|c| c.dir),
        runtime_available: cfg!(feature = "onnx"),
        note: plan.note.clone(),
    }
}

/// A complete local copy of the planned model files.
#[derive(Debug, Clone)]
struct CachedModel {
    dir: PathBuf,
    #[allow(dead_code)] // read by the ONNX loader; the doctor status only needs `dir`
    files: ResolvedModelFiles,
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("USERPROFILE")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
}

fn hf_hub_cache_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("HF_HUB_CACHE").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    if let Some(home) = env::var_os("HF_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home).join("hub"));
    }
    home_dir().map(|h| h.join(".cache").join("huggingface").join("hub"))
}

/// Resolve a repo-relative file inside a model directory. Accepts the Hugging Face
/// snapshot layout (`onnx/model_quantized.onnx`) and a flat local directory
/// (`model_quantized.onnx`) so users can point at a pre-downloaded copy.
fn locate_file(dir: &Path, rel: &str) -> Option<PathBuf> {
    let direct = dir.join(rel);
    if is_nonempty_file(&direct) {
        return Some(direct);
    }
    let base = Path::new(rel).file_name()?;
    let flat = dir.join(base);
    if is_nonempty_file(&flat) {
        return Some(flat);
    }
    None
}

fn is_nonempty_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

fn complete_model_in(dir: &Path, plan: &EmbeddingModelPlan) -> Option<ResolvedModelFiles> {
    let tokenizer = locate_file(dir, "tokenizer.json")?;
    let text_model = locate_file(dir, &plan.precision.text_model_file())?;
    locate_file(dir, &plan.precision.text_data_file())?;
    let vision_model = if plan.multimodal {
        let vision = locate_file(dir, &plan.precision.vision_model_file())?;
        locate_file(dir, &plan.precision.vision_data_file())?;
        Some(vision)
    } else {
        None
    };
    Some(ResolvedModelFiles {
        tokenizer,
        text_model,
        vision_model,
        source: dir.to_path_buf(),
        reused_cached: true,
    })
}

fn cached_snapshot_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    // Explicit local model directory always wins and needs no network access.
    if let Some(local) = env::var_os("FORGEFLOW_EMBEDDING_MODEL_DIR").filter(|v| !v.is_empty()) {
        let dir = PathBuf::from(local);
        if dir.is_dir() {
            dirs.push(dir);
        }
    }
    if let Some(cache) = hf_hub_cache_dir() {
        let repo = cache.join(HF_REPO_CACHE_DIR);
        let snapshots = repo.join("snapshots");
        if let Ok(entries) = fs::read_dir(&snapshots) {
            let mut found: Vec<(std::time::SystemTime, PathBuf)> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .filter_map(|p| {
                    let mtime = fs::metadata(&p).and_then(|m| m.modified()).ok()?;
                    Some((mtime, p))
                })
                .collect();
            found.sort_by_key(|a| std::cmp::Reverse(a.0));
            dirs.extend(found.into_iter().map(|(_, p)| p));
        }
    }
    dirs
}

fn find_cached_model(plan: &EmbeddingModelPlan) -> Option<CachedModel> {
    if plan.files.is_empty() {
        return None;
    }
    for dir in cached_snapshot_dirs() {
        if let Some(files) = complete_model_in(&dir, plan) {
            return Some(CachedModel { dir, files });
        }
    }
    None
}

#[cfg(feature = "onnx")]
fn is_offline() -> bool {
    let truthy = |key: &str| {
        env::var(key)
            .map(|v| {
                matches!(
                    v.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            })
            .unwrap_or(false)
    };
    truthy("HF_HUB_OFFLINE") || truthy("FORGEFLOW_EMBEDDING_OFFLINE")
}

#[cfg(feature = "onnx")]
fn ensure_model_files(plan: &EmbeddingModelPlan) -> Result<ResolvedModelFiles> {
    // Reuse an existing local/HF-cache copy before any network access.
    if let Some(cached) = find_cached_model(plan) {
        return Ok(cached.files);
    }
    if is_offline() {
        bail!(
            "EmbeddingGemma 2 ({} {}) is not present locally and offline mode is enabled; \
             set FORGEFLOW_EMBEDDING_MODEL_DIR to a local model directory or unset HF_HUB_OFFLINE",
            plan.precision.as_str(),
            if plan.multimodal {
                "text+image"
            } else {
                "text-only"
            }
        );
    }
    if !plan.fits_budget() {
        bail!(
            "EmbeddingGemma 2 {} download needs ~{} MB, over the {} MB limit \
             (raise FORGEFLOW_EMBEDDING_MAX_MB up to {} or reuse an existing local copy)",
            plan.precision.as_str(),
            plan.download_mb(),
            plan.max_download_mb,
            HARD_MAX_DOWNLOAD_MB
        );
    }
    eprintln!(
        "forgeflow: downloading EmbeddingGemma 2 ({}, {}, ~{} MB) to the Hugging Face cache; \
         existing files are reused and nothing is fetched if already present",
        plan.precision.as_str(),
        if plan.multimodal {
            "text+image"
        } else {
            "text-only"
        },
        plan.download_mb()
    );
    let api = hf_hub::api::sync::ApiBuilder::new()
        .build()
        .context("failed to initialize Hugging Face cache client")?;
    let repo = api.model(HF_REPO_ID.to_string());
    let mut fetched: Vec<(String, PathBuf)> = Vec::new();
    for file in &plan.files {
        let path = repo
            .get(file)
            .with_context(|| format!("failed to download {file} from {HF_REPO_ID}"))?;
        if !is_nonempty_file(&path) {
            bail!(
                "downloaded model file is missing or empty: {}",
                path.display()
            );
        }
        fetched.push((file.clone(), path));
    }
    let lookup = |rel: &str| -> Option<PathBuf> {
        fetched
            .iter()
            .find(|(f, _)| f == rel)
            .map(|(_, p)| p.clone())
    };
    let tokenizer = lookup("tokenizer.json").context("tokenizer.json missing after download")?;
    let text_model = lookup(&plan.precision.text_model_file())
        .context("text model graph missing after download")?;
    let vision_model = if plan.multimodal {
        Some(
            lookup(&plan.precision.vision_model_file())
                .context("vision encoder graph missing after download")?,
        )
    } else {
        None
    };
    let source = text_model
        .parent()
        .and_then(|p| p.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(HF_REPO_ID));
    Ok(ResolvedModelFiles {
        tokenizer,
        text_model,
        vision_model,
        source,
        reused_cached: false,
    })
}

// ---------------------------------------------------------------------------
// EmbeddingGemma 2 ONNX runtime
// ---------------------------------------------------------------------------

#[cfg(feature = "onnx")]
pub struct EmbeddingGemma2Onnx {
    dim: usize,
    mode: IndexerMode,
    precision: EmbeddingPrecision,
    session: Mutex<ort::session::Session>,
    vision_session: Option<Mutex<ort::session::Session>>,
    tokenizer: tokenizers::Tokenizer,
}

#[cfg(feature = "onnx")]
impl EmbeddingGemma2Onnx {
    pub const HF_REPO: &'static str = HF_REPO_ID;

    pub fn load(mode: IndexerMode, dim: usize) -> Result<Self> {
        if mode == IndexerMode::Disabled {
            bail!("indexer mode is disabled");
        }
        let plan = EmbeddingModelPlan::from_env(mode);
        if let Some(note) = &plan.note {
            eprintln!("forgeflow: embedding model: {note}");
        }
        let files = ensure_model_files(&plan)?;
        if files.reused_cached {
            eprintln!(
                "forgeflow: reusing cached EmbeddingGemma 2 {} ({}) from {}",
                plan.precision.as_str(),
                if plan.multimodal {
                    "text+image"
                } else {
                    "text-only"
                },
                files.source.display()
            );
        }

        let mut tokenizer = tokenizers::Tokenizer::from_file(&files.tokenizer)
            .map_err(|e| anyhow::anyhow!("failed to load tokenizer: {e}"))?;
        tokenizer
            .with_truncation(Some(tokenizers::TruncationParams {
                max_length: MAX_CONTEXT_TOKENS,
                ..Default::default()
            }))
            .map_err(|e| anyhow::anyhow!("failed to configure tokenizer truncation: {e}"))?;

        let text_session = ort::session::Session::builder()?
            .with_intra_threads(4)
            .map_err(|e| anyhow::anyhow!(e.to_string()))?
            .commit_from_file(&files.text_model)
            .with_context(|| format!("failed to load {}", files.text_model.display()))?;

        let vision_session = match &files.vision_model {
            Some(path) => Some(Mutex::new(
                ort::session::Session::builder()?
                    .with_intra_threads(4)
                    .map_err(|e| anyhow::anyhow!(e.to_string()))?
                    .commit_from_file(path)
                    .with_context(|| format!("failed to load vision encoder {}", path.display()))?,
            )),
            None => None,
        };

        Ok(Self {
            dim: dim.clamp(128, TEXT_HIDDEN_DIM),
            mode,
            precision: plan.precision,
            session: Mutex::new(text_session),
            vision_session,
            tokenizer,
        })
    }

    fn encode(&self, prompt: &str) -> Result<(Vec<i64>, Vec<i64>)> {
        let encoding = self
            .tokenizer
            .encode(prompt, true)
            .map_err(|e| anyhow::anyhow!("tokenization failed: {e}"))?;
        let ids: Vec<i64> = encoding.get_ids().iter().map(|&x| x as i64).collect();
        let mask: Vec<i64> = encoding
            .get_attention_mask()
            .iter()
            .map(|&x| x as i64)
            .collect();
        if ids.is_empty() {
            bail!("tokenization produced an empty prompt");
        }
        Ok((ids, mask))
    }

    fn run_encoded(
        &self,
        ids: Vec<i64>,
        mask: Vec<i64>,
        image_features: Option<&[f32]>,
    ) -> Result<Vec<f32>> {
        let seq_len = ids.len() as i64;
        let input_ids = ort::value::Tensor::from_array((vec![1i64, seq_len], ids))?;
        let attention_mask = ort::value::Tensor::from_array((vec![1i64, seq_len], mask))?;

        // The ONNX graph always declares the three soft-token inputs. Text-only runs
        // pass zero-row tensors, exactly like the reference transformers.js forward().
        let image_tensor = match image_features {
            Some(features) => {
                if !features.len().is_multiple_of(VISION_FEATURE_DIM) {
                    bail!("image feature buffer is not a multiple of {VISION_FEATURE_DIM}");
                }
                let rows = (features.len() / VISION_FEATURE_DIM) as i64;
                ort::value::Tensor::from_array((
                    vec![rows, VISION_FEATURE_DIM as i64],
                    features.to_vec(),
                ))?
            }
            None => ort::value::Tensor::from_array((
                vec![0i64, VISION_FEATURE_DIM as i64],
                Vec::<f32>::new(),
            ))?,
        };
        let video_tensor = ort::value::Tensor::from_array((
            vec![0i64, VISION_FEATURE_DIM as i64],
            Vec::<f32>::new(),
        ))?;
        let audio_tensor = ort::value::Tensor::from_array((
            vec![0i64, VISION_FEATURE_DIM as i64],
            Vec::<f32>::new(),
        ))?;

        let mut session = self
            .session
            .lock()
            .map_err(|_| anyhow::anyhow!("embedding session lock poisoned"))?;
        let outputs = session.run(ort::inputs![
            "input_ids" => input_ids,
            "attention_mask" => attention_mask,
            "image_features" => image_tensor,
            "video_features" => video_tensor,
            "audio_features" => audio_tensor
        ])?;

        // `sentence_embedding` is the model's mean-pooled, L2-normalized [batch, 768] output.
        let (_shape, data) = outputs["sentence_embedding"].try_extract_tensor::<f32>()?;
        if data.len() < TEXT_HIDDEN_DIM {
            bail!(
                "unexpected sentence_embedding size {} (expected at least {TEXT_HIDDEN_DIM})",
                data.len()
            );
        }
        // Matryoshka truncation to the configured dimension, then re-normalize.
        let mut out: Vec<f32> = data[..self.dim].to_vec();
        l2_normalize(&mut out);
        Ok(out)
    }

    fn run_text(&self, prompt: &str) -> Result<Vec<f32>> {
        let (ids, mask) = self.encode(prompt)?;
        self.run_encoded(ids, mask, None)
    }

    fn embed_image_with_vision(&self, path: &Path) -> Result<Vec<f32>> {
        let vision = self
            .vision_session
            .as_ref()
            .context("vision encoder is not loaded")?;
        let mut vision = vision
            .lock()
            .map_err(|_| anyhow::anyhow!("vision session lock poisoned"))?;
        let (pixels, positions, num_soft_tokens) = prepare_vision_inputs(path)?;
        let max_patches = VISION_MAX_SOFT_TOKENS * VISION_POOLING_KERNEL * VISION_POOLING_KERNEL;
        let patch_dim = VISION_PATCH_SIZE * VISION_PATCH_SIZE * 3;
        let pixel_values = ort::value::Tensor::from_array((
            vec![1i64, max_patches as i64, patch_dim as i64],
            pixels,
        ))?;
        let pixel_position_ids =
            ort::value::Tensor::from_array((vec![1i64, max_patches as i64, 2], positions))?;
        let outputs = vision.run(ort::inputs![
            "pixel_values" => pixel_values,
            "pixel_position_ids" => pixel_position_ids
        ])?;
        let (_shape, data) = outputs[0].try_extract_tensor::<f32>()?;
        let features: Vec<f32> = data.to_vec();
        if features.is_empty() || !features.len().is_multiple_of(VISION_FEATURE_DIM) {
            bail!(
                "unexpected vision encoder output length {} (expected rows of {VISION_FEATURE_DIM})",
                features.len()
            );
        }
        let rows = features.len() / VISION_FEATURE_DIM;
        if rows != num_soft_tokens {
            bail!(
                "vision encoder returned {rows} soft tokens but preprocessing expected {num_soft_tokens}"
            );
        }

        // One media placeholder expands to BOI + N image soft-token placeholders + EOI,
        // matching EmbeddingGemma2Processor. No task prefix is used for media-only inputs.
        let prompt = format!("<|image>{}<image|>", "<|image|>".repeat(rows));
        let (ids, mask) = self.encode(&prompt)?;
        let image_token_id = self
            .tokenizer
            .token_to_id("<|image|>")
            .context("tokenizer is missing the <|image|> placeholder token")?;
        let placeholder_count = ids
            .iter()
            .filter(|&&id| id == image_token_id as i64)
            .count();
        if placeholder_count != rows {
            bail!(
                "tokenized {placeholder_count} <|image|> placeholders but vision encoder returned {rows} rows"
            );
        }
        self.run_encoded(ids, mask, Some(&features))
    }
}

/// Build the padded patch matrix and position ids exactly like Gemma4ImageProcessor:
/// aspect-ratio-preserving bicubic resize to `max_soft_tokens * pooling^2` patches,
/// patchify to 16x16x3 patches, and `[col, row]` positions with `-1` padding.
#[cfg(feature = "onnx")]
fn prepare_vision_inputs(path: &Path) -> Result<(Vec<f32>, Vec<i64>, usize)> {
    let patch = VISION_PATCH_SIZE;
    let pool = VISION_POOLING_KERNEL;
    let side = (pool * patch) as u32;
    let max_patches = VISION_MAX_SOFT_TOKENS * pool * pool;
    let patch_dim = patch * patch * 3;
    let target_px = (max_patches * patch * patch) as f64;

    let rgb = image::open(path)
        .with_context(|| format!("failed to decode image {}", path.display()))?
        .to_rgb8();
    let (orig_w, orig_h) = rgb.dimensions();
    if orig_w == 0 || orig_h == 0 {
        bail!("image has zero dimensions: {}", path.display());
    }
    let factor = (target_px / (orig_w as f64 * orig_h as f64)).sqrt();
    let target_h = (((factor * orig_h as f64) / side as f64).floor() as u32)
        .max(1)
        .saturating_mul(side);
    let target_w = (((factor * orig_w as f64) / side as f64).floor() as u32)
        .max(1)
        .saturating_mul(side);
    let resized = if (target_w, target_h) != (orig_w, orig_h) {
        image::imageops::resize(
            &rgb,
            target_w,
            target_h,
            image::imageops::FilterType::CatmullRom,
        )
    } else {
        rgb
    };

    let patches_h = (target_h / patch as u32) as usize;
    let patches_w = (target_w / patch as u32) as usize;
    let num_patches = patches_h * patches_w;
    if num_patches == 0 || num_patches > max_patches {
        bail!(
            "image {} produced {num_patches} patches (allowed 1..={max_patches})",
            path.display()
        );
    }

    let mut pixels = vec![0f32; max_patches * patch_dim];
    let mut positions = vec![-1i64; max_patches * 2];
    let mut patch_index = 0usize;
    for ph in 0..patches_h {
        for pw in 0..patches_w {
            let base = patch_index * patch_dim;
            let mut out = base;
            for dy in 0..patch {
                for dx in 0..patch {
                    let px = resized.get_pixel((pw * patch + dx) as u32, (ph * patch + dy) as u32);
                    pixels[out] = px[0] as f32 / 255.0;
                    pixels[out + 1] = px[1] as f32 / 255.0;
                    pixels[out + 2] = px[2] as f32 / 255.0;
                    out += 3;
                }
            }
            positions[patch_index * 2] = pw as i64;
            positions[patch_index * 2 + 1] = ph as i64;
            patch_index += 1;
        }
    }
    let num_soft_tokens = num_patches / (pool * pool);
    if num_soft_tokens == 0 {
        bail!(
            "image {} is too small to produce one soft token",
            path.display()
        );
    }
    Ok((pixels, positions, num_soft_tokens))
}

#[cfg(feature = "onnx")]
impl Embedder for EmbeddingGemma2Onnx {
    fn dim(&self) -> usize {
        self.dim
    }

    fn backend_name(&self) -> &'static str {
        match (self.precision, self.mode) {
            (EmbeddingPrecision::Q8, IndexerMode::Multimodal) => {
                "embeddinggemma-2-onnx-q8-multimodal"
            }
            (EmbeddingPrecision::Q8, _) => "embeddinggemma-2-onnx-q8-text",
            (EmbeddingPrecision::Q4, IndexerMode::Multimodal) => {
                "embeddinggemma-2-onnx-q4-multimodal"
            }
            (EmbeddingPrecision::Q4, _) => "embeddinggemma-2-onnx-q4-text",
            (EmbeddingPrecision::Fp16, IndexerMode::Multimodal) => {
                "embeddinggemma-2-onnx-fp16-multimodal"
            }
            (EmbeddingPrecision::Fp16, _) => "embeddinggemma-2-onnx-fp16-text",
            (EmbeddingPrecision::Fp32, IndexerMode::Multimodal) => {
                "embeddinggemma-2-onnx-fp32-multimodal"
            }
            (EmbeddingPrecision::Fp32, _) => "embeddinggemma-2-onnx-fp32-text",
        }
    }

    fn embed_query(&self, query: &str, code_mode: bool) -> Result<Vec<f32>> {
        self.run_text(&format_query_prompt(query, code_mode))
    }

    fn embed_document(&self, title: &str, content: &str) -> Result<Vec<f32>> {
        self.run_text(&format_document_prompt(title, content))
    }

    fn embed_image(&self, path: &Path) -> Result<Vec<f32>> {
        if self.mode != IndexerMode::Multimodal || self.vision_session.is_none() {
            return self.embed_document("image", &path.to_string_lossy());
        }
        match self.embed_image_with_vision(path) {
            Ok(vec) => Ok(vec),
            Err(err) => {
                eprintln!(
                    "forgeflow: vision embedding failed for {} ({err:#}); falling back to filename text embedding",
                    path.display()
                );
                self.embed_document("image", &path.to_string_lossy())
            }
        }
    }
}

use std::sync::{Arc, Mutex, OnceLock};

type CachedEmbedder = (IndexerMode, usize, Arc<dyn Embedder>);
static EMBEDDER_CACHE: OnceLock<Mutex<Option<CachedEmbedder>>> = OnceLock::new();

/// Construct (or reuse) the best available embedder for the project configuration.
///
/// With `--features onnx`, EmbeddingGemma 2 is loaded from an existing local/HF-cache copy
/// first and only downloaded when missing and within the size budget. Otherwise, or on any
/// load failure, the deterministic hash + FTS5 fallback is returned.
pub fn build_embedder(mode: IndexerMode, dim: usize) -> Arc<dyn Embedder> {
    let cache = EMBEDDER_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cache.lock() {
        if let Some((cached_mode, cached_dim, embedder)) = guard.as_ref() {
            if *cached_mode == mode && *cached_dim == dim {
                return Arc::clone(embedder);
            }
        }
        let embedder: Arc<dyn Embedder> = {
            #[cfg(feature = "onnx")]
            {
                if mode != IndexerMode::Disabled {
                    match EmbeddingGemma2Onnx::load(mode, dim) {
                        Ok(engine) => Arc::new(engine),
                        Err(err) => {
                            eprintln!(
                                "forgeflow: EmbeddingGemma 2 unavailable ({err:#}); using local hash+FTS5 embedder"
                            );
                            Arc::new(LightweightHashEmbedder::new(dim))
                        }
                    }
                } else {
                    Arc::new(LightweightHashEmbedder::new(dim))
                }
            }
            #[cfg(not(feature = "onnx"))]
            {
                let _ = mode;
                Arc::new(LightweightHashEmbedder::new(dim))
            }
        };
        *guard = Some((mode, dim, Arc::clone(&embedder)));
        embedder
    } else {
        Arc::new(LightweightHashEmbedder::new(dim))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_plan_defaults_to_q8_within_one_gigabyte() {
        let text = EmbeddingModelPlan::resolve(true, false, None, DEFAULT_MAX_DOWNLOAD_MB, None);
        assert_eq!(text.precision, EmbeddingPrecision::Q8);
        assert!(text.fits_budget());
        assert_eq!(text.download_mb(), 347);
        assert!(!text.files.iter().any(|f| f.contains("vision")));

        let multi = EmbeddingModelPlan::resolve(true, true, None, DEFAULT_MAX_DOWNLOAD_MB, None);
        assert_eq!(multi.precision, EmbeddingPrecision::Q8);
        assert!(multi.fits_budget());
        assert_eq!(multi.download_mb(), 542);
        assert!(multi
            .files
            .contains(&"onnx/vision_encoder_quantized.onnx".to_string()));
        assert!(multi
            .files
            .contains(&"onnx/model_quantized.onnx_data".to_string()));
    }

    #[test]
    fn model_plan_respects_precision_override_and_budget() {
        let fp16 = EmbeddingModelPlan::resolve(
            true,
            true,
            Some(EmbeddingPrecision::Fp16),
            DEFAULT_MAX_DOWNLOAD_MB,
            None,
        );
        assert_eq!(fp16.precision, EmbeddingPrecision::Fp16);
        assert!(fp16.fits_budget());
        assert_eq!(fp16.download_mb(), 911);
        assert!(fp16.download_bytes <= 1024 * 1_000_000);

        let fp32_capped = EmbeddingModelPlan::resolve(
            true,
            true,
            Some(EmbeddingPrecision::Fp32),
            DEFAULT_MAX_DOWNLOAD_MB,
            None,
        );
        assert_eq!(fp32_capped.precision, EmbeddingPrecision::Fp16);
        assert!(fp32_capped.downgraded);
        assert!(fp32_capped.note.is_some());

        let fp32_opt_in =
            EmbeddingModelPlan::resolve(true, true, Some(EmbeddingPrecision::Fp32), 3000, None);
        assert_eq!(fp32_opt_in.precision, EmbeddingPrecision::Fp32);
        assert!(fp32_opt_in.fits_budget());
        assert_eq!(fp32_opt_in.download_mb(), 1788);
        assert!(fp32_opt_in.download_mb() < HARD_MAX_DOWNLOAD_MB);

        let q4_small = EmbeddingModelPlan::resolve(true, false, None, 250, None);
        assert_eq!(q4_small.precision, EmbeddingPrecision::Q4);
        assert!(q4_small.fits_budget());

        let impossible = EmbeddingModelPlan::resolve(true, true, None, 100, None);
        assert!(!impossible.fits_budget());
        assert!(impossible.note.is_some());
    }

    #[test]
    fn model_plan_ignores_disabled_and_clamps_budget() {
        let disabled = EmbeddingModelPlan::resolve(false, false, None, 99999, None);
        assert!(disabled.files.is_empty());
        assert_eq!(disabled.download_bytes, 0);
        assert_eq!(disabled.max_download_mb, HARD_MAX_DOWNLOAD_MB);
    }

    #[test]
    fn precision_parser_accepts_documented_aliases() {
        assert_eq!(
            EmbeddingPrecision::parse("Q8"),
            Some(EmbeddingPrecision::Q8)
        );
        assert_eq!(
            EmbeddingPrecision::parse("quantized"),
            Some(EmbeddingPrecision::Q8)
        );
        assert_eq!(
            EmbeddingPrecision::parse("int4"),
            Some(EmbeddingPrecision::Q4)
        );
        assert_eq!(
            EmbeddingPrecision::parse("f16"),
            Some(EmbeddingPrecision::Fp16)
        );
        assert_eq!(
            EmbeddingPrecision::parse("full"),
            Some(EmbeddingPrecision::Fp32)
        );
        assert_eq!(EmbeddingPrecision::parse("bogus"), None);
    }

    #[test]
    fn cached_model_lookup_accepts_flat_and_hf_layouts() {
        let flat = tempfile::tempdir().unwrap();
        let text_plan =
            EmbeddingModelPlan::resolve(true, false, None, DEFAULT_MAX_DOWNLOAD_MB, None);
        for name in ["tokenizer.json", "model_quantized.onnx"] {
            fs::write(flat.path().join(name), b"x").unwrap();
        }
        // Without the external weights file the copy is incomplete.
        assert!(complete_model_in(flat.path(), &text_plan).is_none());
        fs::write(flat.path().join("model_quantized.onnx_data"), b"x").unwrap();
        let found = complete_model_in(flat.path(), &text_plan).expect("flat layout should resolve");
        assert_eq!(found.text_model, flat.path().join("model_quantized.onnx"));

        let hf = tempfile::tempdir().unwrap();
        fs::create_dir_all(hf.path().join("onnx")).unwrap();
        let multi_plan =
            EmbeddingModelPlan::resolve(true, true, None, DEFAULT_MAX_DOWNLOAD_MB, None);
        fs::write(hf.path().join("tokenizer.json"), b"x").unwrap();
        for name in [
            "onnx/model_quantized.onnx",
            "onnx/model_quantized.onnx_data",
            "onnx/vision_encoder_quantized.onnx",
        ] {
            fs::write(hf.path().join(name), b"x").unwrap();
        }
        assert!(complete_model_in(hf.path(), &multi_plan).is_none());
        fs::write(
            hf.path().join("onnx/vision_encoder_quantized.onnx_data"),
            b"x",
        )
        .unwrap();
        let found = complete_model_in(hf.path(), &multi_plan).expect("HF layout should resolve");
        assert_eq!(
            found.vision_model.unwrap(),
            hf.path().join("onnx/vision_encoder_quantized.onnx")
        );
        // A text-only plan ignores the vision files and still resolves the same directory.
        let nested_text = complete_model_in(
            hf.path(),
            &EmbeddingModelPlan::resolve(true, false, None, DEFAULT_MAX_DOWNLOAD_MB, None),
        )
        .unwrap();
        assert!(nested_text.vision_model.is_none());
    }

    #[test]
    fn status_reports_disabled_without_a_download() {
        let status = embedding_model_status(IndexerMode::Disabled);
        assert_eq!(status.mode, "disabled");
        assert_eq!(status.download_mb, 0);
        assert!(!status.cached);
        assert!(status.fits_budget());
    }

    #[cfg(feature = "onnx")]
    #[test]
    fn vision_preprocessing_produces_expected_patch_grid() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.png");
        let img = image::RgbImage::from_fn(960, 624, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        img.save(&path).unwrap();
        let (pixels, positions, soft) = prepare_vision_inputs(&path).unwrap();
        // 960x624 already matches the 48px grid: 39x60 patches -> 260 soft tokens.
        assert_eq!(soft, 260);
        assert_eq!(pixels.len(), VISION_MAX_SOFT_TOKENS * 9 * 768);
        assert_eq!(positions.len(), VISION_MAX_SOFT_TOKENS * 9 * 2);
        assert_eq!(&positions[..4], &[0, 0, 1, 0]);
        // First pixel of the first patch is (0,0,128) rescaled by 1/255.
        let expected = [0.0, 0.0, 128.0 / 255.0];
        assert!((pixels[0] - expected[0]).abs() < 1e-6);
        assert!((pixels[1] - expected[1]).abs() < 1e-6);
        assert!((pixels[2] - expected[2]).abs() < 1e-6);
        // Padding positions stay -1 beyond the visible patch grid.
        let visible = 39 * 60;
        assert_eq!(positions[visible * 2], -1);
        assert_eq!(positions[visible * 2 + 1], -1);
    }
}
