use std::path::Path;

#[derive(Debug, Clone)]
pub struct ContextChunk {
    pub chunk_index: usize,
    pub title: String,
    pub heading: String,
    pub modality: String, // "text" | "image"
    pub content: String,
    pub content_hash: String,
}

pub fn is_image_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp")
    )
}

pub fn is_indexable_text(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .as_deref(),
        Some("md" | "txt" | "jsonl" | "json" | "toml" | "yaml" | "yml")
    )
}

/// Heading-aware chunker for Markdown/context files. Splits on `#`/`##`/`###` headings
/// while keeping chunks compact (~900 chars) for crisp sub-second semantic recall.
pub fn chunk_text_file(rel_path: &str, content: &str, max_chars: usize) -> Vec<ContextChunk> {
    let title = Path::new(rel_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(rel_path)
        .to_string();

    let mut chunks = Vec::new();
    let mut current_heading = title.clone();
    let mut buf = String::new();

    let flush = |chunks: &mut Vec<ContextChunk>, heading: &str, buf: &mut String| {
        let trimmed = buf.trim();
        if trimmed.is_empty() {
            return;
        }
        let hash = blake3::hash(trimmed.as_bytes()).to_hex().to_string();
        let idx = chunks.len();
        chunks.push(ContextChunk {
            chunk_index: idx,
            title: title.clone(),
            heading: heading.to_string(),
            modality: "text".to_string(),
            content: trimmed.to_string(),
            content_hash: hash,
        });
        buf.clear();
    };

    for line in content.lines() {
        let is_heading =
            line.starts_with("# ") || line.starts_with("## ") || line.starts_with("### ");
        if is_heading && !buf.trim().is_empty() {
            flush(&mut chunks, &current_heading, &mut buf);
            current_heading = line.trim_start_matches('#').trim().to_string();
        } else if is_heading {
            current_heading = line.trim_start_matches('#').trim().to_string();
        }

        if buf.len() + line.len() + 1 > max_chars && !buf.trim().is_empty() {
            flush(&mut chunks, &current_heading, &mut buf);
        }
        buf.push_str(line);
        buf.push('\n');
    }

    flush(&mut chunks, &current_heading, &mut buf);
    chunks
}

/// Represent an image asset (UI mockup, architecture diagram, screenshot) as a multimodal chunk.
pub fn chunk_image_file(rel_path: &str, bytes: &[u8]) -> ContextChunk {
    let title = Path::new(rel_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(rel_path)
        .to_string();
    let hash = blake3::hash(bytes).to_hex().to_string();
    ContextChunk {
        chunk_index: 0,
        title: title.clone(),
        heading: "Visual Asset".to_string(),
        modality: "image".to_string(),
        content: format!("Image asset: {rel_path}"),
        content_hash: hash,
    }
}
