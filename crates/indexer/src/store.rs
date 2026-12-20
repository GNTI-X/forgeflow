use crate::chunker::{chunk_image_file, chunk_text_file, is_image_path, is_indexable_text};
use crate::embedder::{cosine_similarity, Embedder};
use anyhow::Result;
use chrono::Utc;
use forgeflow_core::config::IndexerMode;
use ignore::WalkBuilder;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct IndexStats {
    pub backend: String,
    pub files_scanned: usize,
    pub files_reindexed: usize,
    pub files_skipped_unchanged: usize,
    pub files_deleted: usize,
    pub chunks_written: usize,
    pub elapsed_ms: u128,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub path: String,
    pub heading: String,
    pub modality: String,
    pub score: f32,
    pub snippet: String,
}

pub struct ContextIndex {
    conn: Connection,
}

impl ContextIndex {
    pub fn db_path(root: &Path) -> PathBuf {
        root.join(".workflow").join("index.db")
    }

    pub fn open(root: &Path) -> Result<Self> {
        let path = Self::db_path(root);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS indexed_files (
                path TEXT PRIMARY KEY,
                blake3_hash TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS chunks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                heading TEXT NOT NULL,
                modality TEXT NOT NULL,
                content TEXT NOT NULL,
                vector BLOB NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_chunks_path ON chunks(path);

            CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
                path,
                heading,
                content,
                tokenize='porter unicode61'
            );
            ",
        )?;
        Ok(Self { conn })
    }

    /// Incrementally index context files (.workflow/, AGENTS.md, docs/, and optional images).
    /// Only files whose BLAKE3 content hash changed are re-chunked and re-embedded.
    pub fn reindex_incremental(
        &mut self,
        root: &Path,
        mode: IndexerMode,
        embedder: &dyn Embedder,
    ) -> Result<IndexStats> {
        let started = Instant::now();
        let existing_hashes = self.load_file_hashes()?;
        let mut seen_paths = HashSet::new();

        let mut files_scanned = 0;
        let mut files_reindexed = 0;
        let mut files_skipped_unchanged = 0;
        let mut chunks_written = 0;

        let mut candidate_roots = vec![
            root.join(".workflow"),
            root.join("context"),
            root.join("docs"),
            root.join("AGENTS.md"),
            root.join("design.md"),
        ];
        if let Ok(cfg) = forgeflow_core::config::ProjectConfig::load(root) {
            if let Some(dir) = cfg.context_dir {
                let custom = root.join(dir);
                if !candidate_roots.contains(&custom) {
                    candidate_roots.push(custom);
                }
            }
        }

        for target in candidate_roots {
            if !target.exists() {
                continue;
            }
            let walker = WalkBuilder::new(&target)
                .hidden(false)
                .git_ignore(true)
                .build();

            for entry in walker.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                // Skip generated index/board files
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    if name.starts_with("index.db")
                        || name == "board.html"
                        || name == "board-data.js"
                    {
                        continue;
                    }
                }

                let is_img = is_image_path(path);
                let is_txt = is_indexable_text(path);
                if !is_txt && !(is_img && mode == IndexerMode::Multimodal) {
                    continue;
                }

                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(path)
                    .to_string_lossy()
                    .replace('\\', "/");

                seen_paths.insert(rel.clone());
                files_scanned += 1;

                let bytes = fs::read(path)?;
                let hash = blake3::hash(&bytes).to_hex().to_string();

                if existing_hashes
                    .get(&rel)
                    .map(|h| h == &hash)
                    .unwrap_or(false)
                {
                    files_skipped_unchanged += 1;
                    continue;
                }

                // File is new or modified -> re-embed only this file
                let chunks = if is_img {
                    vec![chunk_image_file(&rel, &bytes)]
                } else {
                    let text = String::from_utf8_lossy(&bytes);
                    chunk_text_file(&rel, &text, 900)
                };

                let tx = self.conn.transaction()?;
                tx.execute("DELETE FROM chunks WHERE path = ?1", params![&rel])?;
                tx.execute("DELETE FROM chunks_fts WHERE path = ?1", params![&rel])?;

                for chunk in &chunks {
                    let vec = if chunk.modality == "image" {
                        embedder.embed_image(path)?
                    } else {
                        embedder.embed_document(&chunk.title, &chunk.content)?
                    };
                    let blob = f32_slice_to_bytes(&vec);
                    tx.execute(
                        "INSERT INTO chunks (path, chunk_index, heading, modality, content, vector)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            &rel,
                            chunk.chunk_index as i64,
                            &chunk.heading,
                            &chunk.modality,
                            &chunk.content,
                            blob
                        ],
                    )?;
                    tx.execute(
                        "INSERT INTO chunks_fts (path, heading, content) VALUES (?1, ?2, ?3)",
                        params![&rel, &chunk.heading, &chunk.content],
                    )?;
                    chunks_written += 1;
                }

                tx.execute(
                    "INSERT OR REPLACE INTO indexed_files (path, blake3_hash, updated_at)
                     VALUES (?1, ?2, ?3)",
                    params![&rel, &hash, Utc::now().to_rfc3339()],
                )?;
                tx.commit()?;
                files_reindexed += 1;
            }
        }

        // Prune deleted files
        let mut files_deleted = 0;
        for old_path in existing_hashes.keys() {
            if !seen_paths.contains(old_path) {
                let tx = self.conn.transaction()?;
                tx.execute("DELETE FROM chunks WHERE path = ?1", params![old_path])?;
                tx.execute("DELETE FROM chunks_fts WHERE path = ?1", params![old_path])?;
                tx.execute(
                    "DELETE FROM indexed_files WHERE path = ?1",
                    params![old_path],
                )?;
                tx.commit()?;
                files_deleted += 1;
            }
        }

        Ok(IndexStats {
            backend: embedder.backend_name().to_string(),
            files_scanned,
            files_reindexed,
            files_skipped_unchanged,
            files_deleted,
            chunks_written,
            elapsed_ms: started.elapsed().as_millis(),
        })
    }

    /// Hybrid vector cosine + SQLite FTS5 keyword search (sub-second on local repos).
    pub fn search(
        &self,
        query: &str,
        limit: usize,
        code_mode: bool,
        embedder: &dyn Embedder,
    ) -> Result<Vec<SearchHit>> {
        let q_vec = embedder.embed_query(query, code_mode)?;

        // Gather FTS5 lexical boosts if query has valid tokens
        let mut fts_boost: HashMap<(String, String), f32> = HashMap::new();
        let fts_terms: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 2)
            .map(|w| format!("\"{w}\""))
            .collect();

        if !fts_terms.is_empty() {
            let fts_query = fts_terms.join(" OR ");
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT path, heading, bm25(chunks_fts) as rank
                 FROM chunks_fts
                 WHERE chunks_fts MATCH ?1
                 ORDER BY rank LIMIT 30",
            ) {
                if let Ok(rows) = stmt.query_map(params![fts_query], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, f64>(2)?,
                    ))
                }) {
                    for row in rows.flatten() {
                        let boost = 1.0 / (1.0 + row.2.abs() as f32);
                        fts_boost.insert((row.0, row.1), boost);
                    }
                }
            }
        }

        let mut stmt = self
            .conn
            .prepare("SELECT path, heading, modality, content, vector FROM chunks")?;

        let mut scored: Vec<SearchHit> = Vec::new();
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Vec<u8>>(4)?,
            ))
        })?;

        for row in rows.flatten() {
            let (path, heading, modality, content, blob) = row;
            let vec = bytes_to_f32_vec(&blob);
            let vec_score = cosine_similarity(&q_vec, &vec);
            let lex_score = fts_boost
                .get(&(path.clone(), heading.clone()))
                .copied()
                .unwrap_or(0.0);
            let combined = (vec_score * 0.7) + (lex_score * 0.3);

            if combined > 0.01 {
                let snippet = content.chars().take(240).collect::<String>();
                scored.push(SearchHit {
                    path,
                    heading,
                    modality,
                    score: combined,
                    snippet,
                });
            }
        }

        scored.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        scored.truncate(limit.max(1));
        Ok(scored)
    }

    fn load_file_hashes(&self) -> Result<HashMap<String, String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, blake3_hash FROM indexed_files")?;
        let mut map = HashMap::new();
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows.flatten() {
            map.insert(row.0, row.1);
        }
        Ok(map)
    }
}

fn f32_slice_to_bytes(slice: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(slice.len() * 4);
    for &v in slice {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn bytes_to_f32_vec(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedder::LightweightHashEmbedder;
    use tempfile::tempdir;

    #[test]
    fn incremental_reindex_skips_unchanged_and_finds_context() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".workflow/plans")).unwrap();
        fs::write(
            dir.path().join("AGENTS.md"),
            "# Invariants\n- Idempotency keys prevent double charging credits on retries.\n",
        )
        .unwrap();
        fs::write(
            dir.path().join(".workflow/plans/f-001-billing.md"),
            "# F-001 Billing\n## Invariants\nCredits deduct atomically inside a Postgres transaction.\n",
        )
        .unwrap();

        let embedder = LightweightHashEmbedder::new(256);
        let mut idx = ContextIndex::open(dir.path()).unwrap();

        let first = idx
            .reindex_incremental(dir.path(), IndexerMode::TextOnly, &embedder)
            .unwrap();
        assert_eq!(first.files_reindexed, 2);
        assert_eq!(first.files_skipped_unchanged, 0);

        // Second run with no changes must skip both files
        let second = idx
            .reindex_incremental(dir.path(), IndexerMode::TextOnly, &embedder)
            .unwrap();
        assert_eq!(second.files_reindexed, 0);
        assert_eq!(second.files_skipped_unchanged, 2);

        // Search must locate the billing invariant
        let hits = idx
            .search("idempotency double charging credits", 5, false, &embedder)
            .unwrap();
        assert!(!hits.is_empty());
        assert!(hits
            .iter()
            .any(|h| h.path.contains("AGENTS.md") || h.path.contains("f-001-billing.md")));
    }

    #[test]
    fn incremental_reindex_includes_context_dir() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("context")).unwrap();
        fs::write(
            dir.path().join("context/build-plan.md"),
            "# Build Plan\n\n## Current Objective\nDeploy hybrid roadmap orchestration.\n",
        )
        .unwrap();

        let embedder = crate::embedder::LightweightHashEmbedder::new(128);
        let mut idx = ContextIndex::open(dir.path()).unwrap();
        let stats = idx
            .reindex_incremental(dir.path(), IndexerMode::TextOnly, &embedder)
            .unwrap();
        assert_eq!(stats.files_reindexed, 1);

        let hits = idx
            .search("hybrid roadmap orchestration", 5, false, &embedder)
            .unwrap();
        assert!(hits
            .iter()
            .any(|h| h.path.contains("context/build-plan.md")));
    }
}
