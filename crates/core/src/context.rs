//! Locally discoverable project context files shared by the Notice Board web UI,
//! the native desktop Mission Control, the CLI, and MCP agents.
//!
//! Discovery is intentionally bounded and safe: only known workflow files,
//! `AGENTS.md`, docs, plan files, and tracker spec paths inside the repository are
//! exposed. Arbitrary paths and directory traversal are refused.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

/// Maximum number of context files returned by discovery.
pub const CONTEXT_FILE_LIMIT: usize = 96;
/// Maximum headings scanned per context file for TOC / section navigation.
pub const CONTEXT_HEADINGS_LIMIT: usize = 200;
/// Maximum bytes read from a single context file (files are truncated beyond this).
pub const CONTEXT_FILE_MAX_BYTES: usize = 64 * 1024;
/// Maximum bytes stored for a highlighted quote attached to an agent comment.
pub const CONTEXT_QUOTE_MAX_CHARS: usize = 4000;

const TEXT_EXTENSIONS: &[&str] = &["md", "markdown", "txt"];
const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    "licenses",
    "__pycache__",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HeadingAnchor {
    pub level: usize,
    pub title: String,
    pub line: usize,
    pub byte_offset: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextFileInfo {
    /// Repository-relative path using forward slashes (e.g. `docs/ARCHITECTURE.md`).
    pub path: String,
    /// Display title (usually the file name).
    pub title: String,
    /// `active`, `agents`, `build-plan`, `roadmap`, `design`, `scope`, `rules`, `readme`, `handoff`, `plan`, `doc`, or `spec`.
    pub kind: String,
    /// Actual on-disk size in bytes.
    pub bytes: u64,
    /// Number of lines in the loaded content.
    pub lines: usize,
    /// Whether the loaded content was truncated at [`CONTEXT_FILE_MAX_BYTES`].
    pub truncated: bool,
    /// Markdown heading table of contents (scanned across the full file, capped at [`CONTEXT_HEADINGS_LIMIT`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<HeadingAnchor>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextFile {
    #[serde(flatten)]
    pub info: ContextFileInfo,
    pub content: String,
}

impl ContextFile {
    /// Content with no trailing truncation marker, for markdown rendering.
    pub fn markdown(&self) -> &str {
        &self.content
    }
}

fn classify_context_kind<'a>(rel: &str, default_kind: &'a str) -> &'a str {
    let lower_rel = rel.to_ascii_lowercase();
    let name = Path::new(&lower_rel)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&lower_rel);
    if name == "build-plan.md" {
        "build-plan"
    } else if name == "progress-tracker.md" {
        "roadmap"
    } else if name == "ai-workflow-rules.md" || name == "code-standards.md" {
        "rules"
    } else if name.starts_with("ui-")
        || name.starts_with("branding-")
        || name.contains("design-system")
        || name == "design.md"
    {
        "design"
    } else if name == "project-overview.md" || name == "scope.md" {
        "scope"
    } else if name.ends_with("-plan.md") || lower_rel.starts_with(".workflow/plans/") {
        "plan"
    } else {
        default_kind
    }
}

fn parse_markdown_heading(line: &str) -> Option<(usize, &str)> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=3).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let title = rest.trim().trim_end_matches('#').trim();
    if title.is_empty() {
        return None;
    }
    Some((hashes, title))
}

fn scan_headings(path: &Path) -> Vec<HeadingAnchor> {
    if !has_text_extension(path) {
        return Vec::new();
    }
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let mut reader = BufReader::new(file);
    let mut line_buf = Vec::new();
    let mut headings = Vec::new();
    let mut line_num = 0usize;
    let mut byte_offset = 0usize;
    let mut in_fence = false;

    loop {
        line_buf.clear();
        let Ok(read) = reader.read_until(b'\n', &mut line_buf) else {
            break;
        };
        if read == 0 {
            break;
        }
        line_num += 1;
        let line = String::from_utf8_lossy(&line_buf);
        let trimmed_start = line.trim_start();
        if trimmed_start.starts_with("```") || trimmed_start.starts_with("~~~") {
            in_fence = !in_fence;
        } else if !in_fence {
            if let Some((level, title)) = parse_markdown_heading(&line) {
                headings.push(HeadingAnchor {
                    level,
                    title: title.to_string(),
                    line: line_num,
                    byte_offset,
                });
                if headings.len() >= CONTEXT_HEADINGS_LIMIT {
                    break;
                }
            }
        }
        byte_offset += read;
    }
    headings
}

fn title_for(rel: &str) -> String {
    Path::new(rel)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(rel)
        .to_string()
}

fn has_text_extension(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some(ext) if TEXT_EXTENSIONS.contains(&ext)
    )
}

fn is_inside_skipped_dir(rel: &str) -> bool {
    rel.split('/')
        .any(|part| SKIP_DIRS.iter().any(|skip| skip.eq_ignore_ascii_case(part)))
}

/// Normalize a user-provided repository-relative path and refuse traversal.
pub fn normalize_rel_path(input: &str) -> Result<String> {
    let raw = input.trim().replace('\\', "/");
    if raw.is_empty() {
        bail!("Context file path is required");
    }
    if raw.contains('\0') {
        bail!("Context file path contains a NUL byte");
    }
    let is_absolute = raw.starts_with('/')
        || (raw.len() >= 2 && raw.as_bytes()[1] == b':')
        || raw.starts_with("//");
    if is_absolute {
        bail!("Context file path must be relative to the project root: {input}");
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in raw.split('/') {
        match part {
            "" | "." => continue,
            ".." => bail!("Context file path may not contain '..': {input}"),
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        bail!("Context file path is empty");
    }
    Ok(parts.join("/"))
}

struct Discovery {
    files: Vec<ContextFileInfo>,
    seen: HashSet<String>,
}

impl Discovery {
    fn new() -> Self {
        Self {
            files: Vec::new(),
            seen: HashSet::new(),
        }
    }

    fn push_path(&mut self, root: &Path, rel: &str, kind: &str) {
        if self.files.len() >= CONTEXT_FILE_LIMIT {
            return;
        }
        let rel = rel.trim_start_matches("./").replace('\\', "/");
        if rel.is_empty() || self.seen.contains(&rel) || is_inside_skipped_dir(&rel) {
            return;
        }
        let full = root.join(&rel);
        // Refuse symlinks in any path component (including named files like
        // AGENTS.md and `.workflow` children) and any canonical path that
        // escapes the project root.
        let parts: Vec<&str> = rel.split('/').collect();
        let mut cursor = root.to_path_buf();
        for (idx, part) in parts.iter().enumerate() {
            cursor.push(part);
            let Ok(meta) = fs::symlink_metadata(&cursor) else {
                return;
            };
            if meta.file_type().is_symlink() {
                return;
            }
            let is_last = idx + 1 == parts.len();
            if (is_last && !meta.is_file()) || (!is_last && !meta.is_dir()) {
                return;
            }
        }
        let Ok(link_meta) = fs::symlink_metadata(&full) else {
            return;
        };
        if link_meta.file_type().is_symlink() || !link_meta.is_file() {
            return;
        }
        let (Ok(root_canon), Ok(full_canon)) = (fs::canonicalize(root), fs::canonicalize(&full))
        else {
            return;
        };
        if !full_canon.starts_with(&root_canon) {
            return;
        }
        let Ok(meta) = fs::metadata(&full) else {
            return;
        };
        if !meta.is_file() {
            return;
        }
        let truncated = meta.len() > CONTEXT_FILE_MAX_BYTES as u64;
        let lines = count_lines_capped(&full).unwrap_or(0);
        let headings = scan_headings(&full);
        self.seen.insert(rel.clone());
        self.files.push(ContextFileInfo {
            path: rel.clone(),
            title: title_for(&rel),
            kind: kind.to_string(),
            bytes: meta.len(),
            lines,
            truncated,
            headings,
        });
    }

    fn walk_dir(&mut self, root: &Path, rel_dir: &str, kind: &str, depth: usize) {
        if depth > 5 || self.files.len() >= CONTEXT_FILE_LIMIT {
            return;
        }
        let dir = root.join(rel_dir);
        let Ok(read) = fs::read_dir(&dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            if self.files.len() >= CONTEXT_FILE_LIMIT {
                break;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_dir() && !meta.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if meta.is_dir() {
                if SKIP_DIRS.iter().any(|skip| skip.eq_ignore_ascii_case(name))
                    || name.starts_with('.')
                {
                    continue;
                }
                let child_rel = format!("{rel_dir}/{name}");
                self.walk_dir(root, &child_rel, kind, depth + 1);
                continue;
            }
            if !has_text_extension(&path) {
                continue;
            }
            if rel_dir == ".workflow/plans" && name.eq_ignore_ascii_case("template.md") {
                continue;
            }
            let rel = format!("{rel_dir}/{name}");
            let classified = if kind == "doc" || kind == "context" {
                classify_context_kind(&rel, kind)
            } else {
                kind
            };
            self.push_path(root, &rel, classified);
        }
    }
}

fn count_lines_capped(path: &Path) -> Result<usize> {
    let mut file = File::open(path)?;
    let mut buf = Vec::new();
    file.by_ref()
        .take(CONTEXT_FILE_MAX_BYTES as u64)
        .read_to_end(&mut buf)?;
    let text = String::from_utf8_lossy(&buf);
    let text = text.trim_end_matches(['\r', '\n']);
    if text.is_empty() {
        Ok(0)
    } else {
        Ok(text.lines().count())
    }
}

fn read_loaded(root: &Path, info: ContextFileInfo) -> Result<ContextFile> {
    let full = root.join(&info.path);
    let mut file =
        File::open(&full).with_context(|| format!("Failed to open context file {}", info.path))?;
    let mut buf = Vec::new();
    file.by_ref()
        .take(CONTEXT_FILE_MAX_BYTES as u64 + 1)
        .read_to_end(&mut buf)?;
    let truncated = buf.len() > CONTEXT_FILE_MAX_BYTES;
    if truncated {
        buf.truncate(CONTEXT_FILE_MAX_BYTES);
    }
    let content = String::from_utf8_lossy(&buf).into_owned();
    let lines = if content.trim_end_matches(['\r', '\n']).is_empty() {
        0
    } else {
        content.trim_end_matches(['\r', '\n']).lines().count()
    };
    Ok(ContextFile {
        info: ContextFileInfo {
            lines,
            truncated: info.truncated || truncated,
            ..info
        },
        content,
    })
}

fn discover_info(root: &Path) -> Result<Vec<ContextFileInfo>> {
    let mut d = Discovery::new();

    // Core workflow context, in reading order.
    d.push_path(root, ".workflow/ACTIVE.md", "active");
    d.push_path(root, "AGENTS.md", "agents");
    d.push_path(root, ".workflow/build-plan.md", "build-plan");
    d.push_path(root, "context/build-plan.md", "build-plan");
    d.push_path(root, ".workflow/progress-tracker.md", "roadmap");
    d.push_path(root, "context/progress-tracker.md", "roadmap");
    d.push_path(root, ".workflow/design.md", "design");
    d.push_path(root, ".workflow/scope/scope.md", "scope");
    d.push_path(root, "README.md", "readme");
    d.push_path(root, "design.md", "design");
    d.push_path(root, ".workflow/HANDOFF.md", "handoff");

    // Plans, context/, and docs, sorted deterministically.
    d.walk_dir(root, ".workflow/plans", "plan", 0);
    d.walk_dir(root, "context", "doc", 0);
    if let Ok(cfg) = crate::config::ProjectConfig::load(root) {
        if let Some(custom_dir) = cfg.context_dir.as_deref() {
            if let Ok(norm) = normalize_rel_path(custom_dir) {
                if norm != "context" && norm != "docs" && !norm.starts_with(".workflow") {
                    d.walk_dir(root, &norm, "doc", 0);
                }
            }
        }
    }
    d.walk_dir(root, "docs", "doc", 0);

    // Tracker spec plans (only repository-relative paths inside the root).
    if let Ok(items) = crate::tracker::load_projected_items(root) {
        for item in items {
            if d.files.len() >= CONTEXT_FILE_LIMIT {
                break;
            }
            let Some(spec) = item.spec_path.as_deref() else {
                continue;
            };
            let Ok(rel) = normalize_rel_path(spec) else {
                continue;
            };
            if !has_text_extension(Path::new(&rel)) {
                continue;
            }
            d.push_path(root, &rel, "spec");
        }
    }

    Ok(d.files)
}

/// List all discoverable context files with metadata only.
pub fn discover_context_files(root: &Path) -> Result<Vec<ContextFileInfo>> {
    discover_info(root)
}

/// Discover and load every context file (content capped per file).
pub fn load_context_files(root: &Path) -> Result<Vec<ContextFile>> {
    let mut out = Vec::new();
    for info in discover_info(root)? {
        let info_still_valid = root.join(&info.path).is_file();
        if !info_still_valid {
            continue;
        }
        match read_loaded(root, info) {
            Ok(file) => out.push(file),
            Err(_) => continue,
        }
    }
    Ok(out)
}

/// Read a single markdown section (matching `heading` case-insensitively) from
/// a discovered context file, stopping at the next heading of equal or higher level.
/// Useful for large files (> 64 KiB) such as a multi-year `progress-tracker.md`.
pub fn read_context_section(root: &Path, path: &str, heading: &str) -> Result<ContextFile> {
    let rel = normalize_rel_path(path)?;
    let target_heading = heading.trim().trim_start_matches('#').trim();
    if target_heading.is_empty() {
        bail!("Heading is required");
    }
    let info = discover_info(root)?
        .into_iter()
        .find(|f| f.path == rel)
        .with_context(|| {
            format!(
                "Unknown context file: {rel}. Use context_files (or `forgeflow context list`) to list available files."
            )
        })?;
    let full = root.join(&info.path);
    let file =
        File::open(&full).with_context(|| format!("Failed to open context file {}", info.path))?;
    let mut reader = BufReader::new(file);
    let mut line_buf = Vec::new();
    let mut in_fence = false;
    let mut capturing_level: Option<usize> = None;
    let mut out = String::new();
    let mut truncated = false;

    loop {
        line_buf.clear();
        let read = reader.read_until(b'\n', &mut line_buf)?;
        if read == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&line_buf);
        let trimmed_start = line.trim_start();
        if trimmed_start.starts_with("```") || trimmed_start.starts_with("~~~") {
            in_fence = !in_fence;
        } else if !in_fence {
            if let Some((level, title)) = parse_markdown_heading(&line) {
                if let Some(cap_level) = capturing_level {
                    if level <= cap_level {
                        break;
                    }
                } else if title.eq_ignore_ascii_case(target_heading) {
                    capturing_level = Some(level);
                }
            }
        }
        if capturing_level.is_some() {
            if out.len() + line.len() > CONTEXT_FILE_MAX_BYTES {
                let remaining = CONTEXT_FILE_MAX_BYTES.saturating_sub(out.len());
                if remaining > 0 {
                    let mut end = remaining;
                    while !line.is_char_boundary(end) && end > 0 {
                        end -= 1;
                    }
                    out.push_str(&line[..end]);
                }
                truncated = true;
                break;
            }
            out.push_str(&line);
        }
    }

    if capturing_level.is_none() {
        bail!("Heading not found in {rel}: {target_heading}");
    }
    let lines = if out.trim_end_matches(['\r', '\n']).is_empty() {
        0
    } else {
        out.trim_end_matches(['\r', '\n']).lines().count()
    };
    Ok(ContextFile {
        info: ContextFileInfo {
            lines,
            truncated,
            ..info
        },
        content: out,
    })
}

/// Read one discovered context file by repository-relative path.
///
/// Only paths returned by [`discover_context_files`] are readable; arbitrary
/// files outside the context set are rejected.
pub fn read_context_file(root: &Path, path: &str) -> Result<ContextFile> {
    let rel = normalize_rel_path(path)?;
    let info = discover_info(root)?
        .into_iter()
        .find(|f| f.path == rel)
        .with_context(|| {
            format!(
                "Unknown context file: {rel}. Use context_files (or `forgeflow context list`) to list available files."
            )
        })?;
    read_loaded(root, info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn normalizes_paths_and_rejects_traversal() {
        assert_eq!(
            normalize_rel_path("./docs//guide.md").unwrap(),
            "docs/guide.md"
        );
        assert_eq!(
            normalize_rel_path("docs\\guide.md").unwrap(),
            "docs/guide.md"
        );
        assert!(normalize_rel_path("../secrets.env").is_err());
        assert!(normalize_rel_path("docs/../../secrets.env").is_err());
        assert!(normalize_rel_path("/etc/passwd").is_err());
        assert!(normalize_rel_path("C:\\Windows\\win.ini").is_err());
        assert!(normalize_rel_path("  ").is_err());
    }

    #[test]
    fn discovers_core_files_docs_plans_and_specs_in_order() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".workflow/plans")).unwrap();
        fs::create_dir_all(root.join(".workflow/scope")).unwrap();
        fs::create_dir_all(root.join("docs/nested")).unwrap();
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::write(root.join(".workflow/ACTIVE.md"), "# Active\n- F-001\n").unwrap();
        fs::write(root.join("AGENTS.md"), "# Agents\n").unwrap();
        fs::write(root.join("README.md"), "# Readme\n").unwrap();
        fs::write(root.join(".workflow/scope/scope.md"), "# Scope\n").unwrap();
        fs::write(root.join(".workflow/plans/F-001.md"), "# Plan\n").unwrap();
        fs::write(root.join(".workflow/plans/template.md"), "# Template\n").unwrap();
        fs::write(root.join(".workflow/plans/archive.txt"), "old\n").unwrap();
        fs::write(root.join("docs/ARCHITECTURE.md"), "# Arch\n").unwrap();
        fs::write(root.join("docs/nested/guide.md"), "# Guide\n").unwrap();
        fs::write(root.join("docs/nested/skip.json"), "{}\n").unwrap();
        fs::write(root.join("node_modules/pkg/README.md"), "ignored\n").unwrap();

        let files = discover_context_files(root).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                ".workflow/ACTIVE.md",
                "AGENTS.md",
                ".workflow/scope/scope.md",
                "README.md",
                ".workflow/plans/F-001.md",
                ".workflow/plans/archive.txt",
                "docs/ARCHITECTURE.md",
                "docs/nested/guide.md",
            ]
        );
        assert_eq!(files[0].kind, "active");
        assert_eq!(files[1].kind, "agents");
        assert_eq!(files[2].kind, "scope");
        assert_eq!(files[3].kind, "readme");
        assert_eq!(files[4].kind, "plan");

        let loaded = load_context_files(root).unwrap();
        let active = loaded
            .iter()
            .find(|f| f.info.path == ".workflow/ACTIVE.md")
            .unwrap();
        assert_eq!(active.content, "# Active\n- F-001\n");
        assert_eq!(active.info.lines, 2);
        assert!(!active.info.truncated);

        let one = read_context_file(root, "docs/ARCHITECTURE.md").unwrap();
        assert_eq!(one.content, "# Arch\n");
        assert_eq!(one.info.kind, "doc");

        assert!(read_context_file(root, "node_modules/pkg/README.md").is_err());
        assert!(read_context_file(root, "Cargo.toml").is_err());
        assert!(read_context_file(root, "docs/../AGENTS.md").is_err());
    }

    #[test]
    fn truncates_large_context_files() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("docs")).unwrap();
        let big = "x".repeat(CONTEXT_FILE_MAX_BYTES + 500);
        fs::write(root.join("docs/big.md"), &big).unwrap();

        let file = read_context_file(root, "docs/big.md").unwrap();
        assert!(file.info.truncated);
        assert_eq!(file.content.len(), CONTEXT_FILE_MAX_BYTES);
        assert_eq!(file.info.bytes, big.len() as u64);
    }

    #[test]
    fn includes_tracker_spec_paths_inside_root() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        crate::tracker::init_workflow_dirs(root).unwrap();
        fs::create_dir_all(root.join(".workflow/scope")).unwrap();
        fs::write(root.join(".workflow/scope/F-001.md"), "# Spec\n").unwrap();
        crate::tracker::append_event(
            root,
            &crate::tracker::TrackerEvent {
                id: "F-001".to_string(),
                title: "Spec task".to_string(),
                phase: "scope".to_string(),
                status: "open".to_string(),
                agent: "opencode".to_string(),
                spec_path: Some(".workflow/scope/F-001.md".to_string()),
                milestone: None,
                notes: None,
                updated_at: chrono::Utc::now(),
            },
        )
        .unwrap();
        let files = discover_context_files(root).unwrap();
        let spec = files
            .iter()
            .find(|f| f.path == ".workflow/scope/F-001.md")
            .expect("spec file discovered");
        assert_eq!(spec.kind, "spec");
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinked_files_parents_and_outside_targets() {
        use std::os::unix::fs::symlink;

        let dir = tempdir().unwrap();
        let root = dir.path();
        let outside = tempdir().unwrap();
        crate::tracker::init_workflow_dirs(root).unwrap();
        fs::create_dir_all(root.join("real-docs")).unwrap();
        fs::write(root.join("real-docs/ARCH.md"), "# Real\n").unwrap();
        fs::write(outside.path().join("SECRET.md"), "# Secret\n").unwrap();

        // 1. Named context file that is a symlink (even to a file inside the root).
        symlink(root.join("real-docs/ARCH.md"), root.join("AGENTS.md")).unwrap();
        // 2. Docs directory symlinked to an outside directory.
        symlink(outside.path(), root.join("docs")).unwrap();
        // 3. Rolling context file symlinked outside the root.
        symlink(
            outside.path().join("SECRET.md"),
            root.join(".workflow/ACTIVE.md"),
        )
        .unwrap();
        // 4. Tracker spec path whose parent directory is a symlink inside the root.
        symlink(root.join("real-docs"), root.join("docs-link")).unwrap();
        crate::tracker::append_event(
            root,
            &crate::tracker::TrackerEvent {
                id: "F-001".to_string(),
                title: "Symlinked parent spec".to_string(),
                phase: "scope".to_string(),
                status: "open".to_string(),
                agent: "opencode".to_string(),
                spec_path: Some("docs-link/ARCH.md".to_string()),
                milestone: None,
                notes: None,
                updated_at: chrono::Utc::now(),
            },
        )
        .unwrap();

        let paths: Vec<String> = discover_context_files(root)
            .unwrap()
            .into_iter()
            .map(|f| f.path)
            .collect();
        assert!(
            !paths.iter().any(|p| p == "AGENTS.md"),
            "symlinked AGENTS.md leaked: {paths:?}"
        );
        assert!(
            !paths.iter().any(|p| p.starts_with("docs/")),
            "symlinked docs dir leaked: {paths:?}"
        );
        assert!(
            !paths.iter().any(|p| p == ".workflow/ACTIVE.md"),
            "symlinked ACTIVE.md leaked: {paths:?}"
        );
        assert!(
            !paths.iter().any(|p| p == "docs-link/ARCH.md"),
            "symlinked parent spec leaked: {paths:?}"
        );

        assert!(read_context_file(root, "AGENTS.md").is_err());
        assert!(read_context_file(root, "docs/SECRET.md").is_err());
        assert!(read_context_file(root, "docs-link/ARCH.md").is_err());
        assert!(load_context_files(root).unwrap().iter().all(|f| {
            f.info.path != "AGENTS.md"
                && f.info.path != ".workflow/ACTIVE.md"
                && f.info.path != "docs-link/ARCH.md"
                && !f.info.path.starts_with("docs/")
        }));
    }

    #[test]
    fn discovers_context_dir_with_smart_kinds_and_reads_sections() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("context")).unwrap();
        fs::write(
            root.join("context/build-plan.md"),
            "# Build Plan\n\n## Current Objective\nShip v0.2\n",
        )
        .unwrap();
        fs::write(
            root.join("context/progress-tracker.md"),
            "# Progress Tracker\n\n## Phase 1 — Core\nDone item.\n\n### Details\nSub-detail.\n\n## Phase 2 — UI\nNext item.\n",
        )
        .unwrap();
        fs::write(
            root.join("context/ui-tokens.md"),
            "# Tokens\nColor palette.\n",
        )
        .unwrap();
        fs::write(
            root.join("context/ai-workflow-rules.md"),
            "# Rules\nInvariants.\n",
        )
        .unwrap();
        fs::write(
            root.join("context/pwa-plan.md"),
            "# PWA Plan\nOffline support.\n",
        )
        .unwrap();
        fs::write(
            root.join("context/project-overview.md"),
            "# Overview\nProduct summary.\n",
        )
        .unwrap();

        let files = discover_context_files(root).unwrap();
        let kind_of = |p: &str| {
            files
                .iter()
                .find(|f| f.path == p)
                .map(|f| f.kind.as_str())
                .unwrap_or("")
        };
        assert_eq!(kind_of("context/build-plan.md"), "build-plan");
        assert_eq!(kind_of("context/progress-tracker.md"), "roadmap");
        assert_eq!(kind_of("context/ui-tokens.md"), "design");
        assert_eq!(kind_of("context/ai-workflow-rules.md"), "rules");
        assert_eq!(kind_of("context/pwa-plan.md"), "plan");
        assert_eq!(kind_of("context/project-overview.md"), "scope");

        let pt = files
            .iter()
            .find(|f| f.path == "context/progress-tracker.md")
            .unwrap();
        assert!(pt.headings.iter().any(|h| h.title == "Phase 1 — Core"));
        assert!(pt.headings.iter().any(|h| h.title == "Phase 2 — UI"));

        let sec =
            read_context_section(root, "context/progress-tracker.md", "phase 1 — core").unwrap();
        assert!(sec.content.contains("Done item."));
        assert!(sec.content.contains("Sub-detail."));
        assert!(!sec.content.contains("Next item."));

        assert!(read_context_section(root, "context/progress-tracker.md", "Missing").is_err());
    }
}
