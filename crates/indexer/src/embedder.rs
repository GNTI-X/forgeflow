use anyhow::Result;
use forgeflow_core::config::IndexerMode;
use std::path::Path;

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

/// In-process EmbeddingGemma 2 ONNX runtime (zero Ollama, zero Python).
/// Automatically downloads `onnx-community/embeddinggemma-2-ONNX` (q4 ~175MB text-only
/// or multimodal text+image) via `hf-hub` and caches it locally.
#[cfg(feature = "onnx")]
pub struct EmbeddingGemma2Onnx {
    dim: usize,
    mode: IndexerMode,
    session: ort::session::Session,
    tokenizer: tokenizers::Tokenizer,
}

#[cfg(feature = "onnx")]
impl EmbeddingGemma2Onnx {
    pub const HF_REPO: &'static str = "onnx-community/embeddinggemma-2-ONNX";

    pub fn load(mode: IndexerMode, dim: usize) -> Result<Self> {
        let api = hf_hub::api::sync::Api::new()?;
        let repo = api.model(Self::HF_REPO.to_string());
        let tokenizer_path = repo.get("tokenizer.json")?;
        let model_file = match mode {
            IndexerMode::Multimodal => "onnx/model_q4.onnx",
            _ => "onnx/text_model_q4.onnx",
        };
        let model_path = repo
            .get(model_file)
            .or_else(|_| repo.get("onnx/model_q4.onnx"))?;

        let tokenizer = tokenizers::Tokenizer::from_file(tokenizer_path)
            .map_err(|e| anyhow::anyhow!("Failed to load tokenizer: {e}"))?;
        let session = ort::session::Session::builder()?
            .with_intra_threads(4)?
            .commit_from_file(model_path)?;

        Ok(Self {
            dim: dim.clamp(128, 768),
            mode,
            session,
            tokenizer,
        })
    }

    fn run_text(&self, prompt: &str) -> Result<Vec<f32>> {
        let encoding = self
            .tokenizer
            .encode(prompt, true)
            .map_err(|e| anyhow::anyhow!("Tokenization failed: {e}"))?;
        let ids: Vec<i64> = encoding.get_ids().iter().map(|&x| x as i64).collect();
        let mask: Vec<i64> = encoding
            .get_attention_mask()
            .iter()
            .map(|&x| x as i64)
            .collect();
        let seq_len = ids.len();

        let input_ids = ndarray::Array2::from_shape_vec((1, seq_len), ids)?;
        let attention_mask = ndarray::Array2::from_shape_vec((1, seq_len), mask)?;

        let outputs = self.session.run(ort::inputs![
            "input_ids" => input_ids,
            "attention_mask" => attention_mask
        ]?)?;

        let tensor = outputs[0].try_extract_tensor::<f32>()?;
        let mut out: Vec<f32> = tensor.iter().take(self.dim).copied().collect();
        l2_normalize(&mut out);
        Ok(out)
    }
}

#[cfg(feature = "onnx")]
impl Embedder for EmbeddingGemma2Onnx {
    fn dim(&self) -> usize {
        self.dim
    }

    fn backend_name(&self) -> &'static str {
        match self.mode {
            IndexerMode::Multimodal => "embeddinggemma-2-onnx-multimodal-q4",
            _ => "embeddinggemma-2-onnx-270m-q4",
        }
    }

    fn embed_query(&self, query: &str, code_mode: bool) -> Result<Vec<f32>> {
        self.run_text(&format_query_prompt(query, code_mode))
    }

    fn embed_document(&self, title: &str, content: &str) -> Result<Vec<f32>> {
        self.run_text(&format_document_prompt(title, content))
    }

    fn embed_image(&self, path: &Path) -> Result<Vec<f32>> {
        // Vision encoder input: resize to 224x224 RGB normalized; falls back to filename semantics if text-only
        if self.mode != IndexerMode::Multimodal {
            return self.embed_document("image", &path.to_string_lossy());
        }
        let img = image::open(path)?
            .resize_exact(224, 224, image::imageops::FilterType::Triangle)
            .to_rgb8();
        let mut pixels = Vec::with_capacity(3 * 224 * 224);
        for c in 0..3 {
            for y in 0..224 {
                for x in 0..224 {
                    let v = img.get_pixel(x, y)[c] as f32 / 255.0;
                    pixels.push((v - 0.5) / 0.5);
                }
            }
        }
        let pixel_values = ndarray::Array4::from_shape_vec((1, 3, 224, 224), pixels)?;
        let outputs = self
            .session
            .run(ort::inputs!["pixel_values" => pixel_values]?)?;
        let tensor = outputs[0].try_extract_tensor::<f32>()?;
        let mut out: Vec<f32> = tensor.iter().take(self.dim).copied().collect();
        l2_normalize(&mut out);
        Ok(out)
    }
}

/// Construct the best available embedder for the project configuration.
pub fn build_embedder(mode: IndexerMode, dim: usize) -> Box<dyn Embedder> {
    #[cfg(feature = "onnx")]
    {
        if mode != IndexerMode::Disabled {
            if let Ok(engine) = EmbeddingGemma2Onnx::load(mode, dim) {
                return Box::new(engine);
            }
        }
    }
    let _ = mode;
    Box::new(LightweightHashEmbedder::new(dim))
}
