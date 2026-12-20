//! Deterministic onboarding readiness checks and evidence-first repository recon.
//!
//! The `/onboard` skill uses this module (through `forgeflow onboard` and MCP
//! `onboarding_report` / `project_status`) to detect starter/template placeholders,
//! verify the required context files, and gather grounded repository facts before
//! writing project documentation. Scanning is bounded, read-only, skips build
//! directories and symlinks, and never reads secret values (only env key names).

use crate::agents_md::{managed_block_range, DEFAULT_LINE_BUDGET};
use crate::config::ProjectConfig;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Context files that must exist and be populated before onboarding is complete.
pub const ONBOARDING_FILES: &[&str] = &[
    "AGENTS.md",
    ".workflow/design.md",
    ".workflow/scope/scope.md",
    "docs/ARCHITECTURE.md",
    "README.md",
];

const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    "licenses",
    "__pycache__",
    ".venv",
    "venv",
    "coverage",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".cache",
    "out",
    "Pods",
    "DerivedData",
    "tmp",
];

const MAX_SCAN_FILES: usize = 4000;
const MAX_SCAN_DEPTH: usize = 8;
const MAX_LINES_PER_FILE_BYTES: u64 = 1_000_000;
const MAX_LIST: usize = 40;
const MAX_CONFIG_FILES: usize = 80;
const MAX_ENV_KEYS: usize = 120;

struct FileRule {
    path: &'static str,
    alt_paths: &'static [&'static str],
    min_nonempty: usize,
    min_headings: usize,
    is_agents: bool,
}

const RULES: &[FileRule] = &[
    FileRule {
        path: "AGENTS.md",
        alt_paths: &[],
        min_nonempty: 8,
        min_headings: 2,
        is_agents: true,
    },
    FileRule {
        path: ".workflow/design.md",
        alt_paths: &["context/ui-context.md", "context/ui-tokens.md", "design.md"],
        min_nonempty: 8,
        min_headings: 2,
        is_agents: false,
    },
    FileRule {
        path: ".workflow/scope/scope.md",
        alt_paths: &["context/project-overview.md", "context/progress-tracker.md"],
        min_nonempty: 8,
        min_headings: 2,
        is_agents: false,
    },
    FileRule {
        path: "docs/ARCHITECTURE.md",
        alt_paths: &["context/architecture.md", "ARCHITECTURE.md"],
        min_nonempty: 12,
        min_headings: 3,
        is_agents: false,
    },
    FileRule {
        path: "README.md",
        alt_paths: &[],
        min_nonempty: 6,
        min_headings: 1,
        is_agents: false,
    },
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OnboardingFileStatus {
    pub path: String,
    pub exists: bool,
    pub lines: usize,
    pub placeholder: bool,
    pub ready: bool,
    pub issue: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OnboardingStatus {
    pub complete: bool,
    pub ready: usize,
    pub total: usize,
    pub files: Vec<OnboardingFileStatus>,
    pub issues: Vec<String>,
    pub next_step: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LanguageCount {
    pub language: String,
    pub files: usize,
    pub lines: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DirCount {
    pub path: String,
    pub files: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackageJsonInfo {
    pub path: String,
    pub name: Option<String>,
    pub version: Option<String>,
    pub package_manager: Option<String>,
    pub scripts: BTreeMap<String, String>,
    pub dependencies: BTreeMap<String, String>,
    pub dependencies_truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitSummary {
    pub branch: String,
    pub head: String,
    pub dirty: bool,
    pub recent_commits: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OnboardingRecon {
    pub project: String,
    pub onboarding: OnboardingStatus,
    pub manifests: Vec<String>,
    pub package_manager: Option<String>,
    pub package_json: Option<PackageJsonInfo>,
    pub task_targets: Vec<String>,
    pub languages: Vec<LanguageCount>,
    pub source_files: usize,
    pub test_files: usize,
    pub top_level: Vec<DirCount>,
    pub config_files: Vec<String>,
    pub ci_workflows: Vec<String>,
    pub env_files: Vec<String>,
    pub env_keys: Vec<String>,
    pub docs: Vec<String>,
    pub git: Option<GitSummary>,
    pub scan_truncated: bool,
}

fn contains_tbd_token(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| token.eq_ignore_ascii_case("tbd"))
}

/// Detect leftover `TBD` placeholders without flagging explanatory prose such
/// as "never leave `TBD` tokens" or code examples. A standalone or field-value
/// inline-code `TBD` (for example ``- **Build**: `TBD` ``) still counts.
fn has_tbd_placeholder(content: &str) -> bool {
    let mut in_fence = false;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || !contains_tbd_token(line) {
            continue;
        }
        // Splitting on single backticks alternates prose (even) and inline
        // code spans (odd).
        let parts: Vec<&str> = line.split('`').collect();
        for (index, part) in parts.iter().enumerate() {
            if !contains_tbd_token(part) {
                continue;
            }
            if index % 2 == 0 {
                return true;
            }
            if part.trim().eq_ignore_ascii_case("tbd") {
                let before = parts[..index].join("");
                let before = before.trim_end();
                if before.is_empty()
                    || before.ends_with(':')
                    || before.ends_with('=')
                    || before.ends_with('|')
                    || matches!(before.trim_end_matches('-').trim(), "" | "*")
                {
                    return true;
                }
            }
        }
    }
    false
}

/// True when context text still contains starter/template markers or `TBD`
/// placeholders. Legitimate references to `/onboard` and explanatory prose
/// about the placeholder rule are not flagged.
pub fn has_placeholder_markers(content: &str) -> bool {
    const MARKERS: &[&str] = &[
        "forgeflow:onboarding-starter",
        "forgeflow:design-template",
        "forgeflow:template",
        "None recorded yet.",
        "Clean, high-contrast, minimal",
    ];
    MARKERS.iter().any(|marker| content.contains(marker)) || has_tbd_placeholder(content)
}

fn strip_managed_block(content: &str) -> (String, bool) {
    let Some((start, end)) = managed_block_range(content) else {
        return (content.to_string(), false);
    };
    let mut body = String::with_capacity(content.len());
    body.push_str(&content[..start]);
    body.push_str(&content[end..]);
    (body, true)
}

fn evaluate_onboarding_file(
    root: &Path,
    path: &str,
    rule: &FileRule,
    budget: usize,
) -> OnboardingFileStatus {
    let full = root.join(path);
    let raw = fs::read(&full)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let lines = raw.lines().count();
    let placeholder = has_placeholder_markers(&raw);
    let mut issue = None;

    if placeholder {
        issue = Some(format!(
            "{path} still contains template/starter placeholders — run /onboard"
        ));
    }

    let mut body = raw.clone();
    if rule.is_agents {
        let (stripped, has_block) = strip_managed_block(&raw);
        body = stripped;
        if !has_block && issue.is_none() {
            issue = Some(
                "AGENTS.md is missing the ForgeFlow managed block — run `forgeflow upgrade`"
                    .to_string(),
            );
        }
        if lines > budget && issue.is_none() {
            issue = Some(format!(
                "AGENTS.md is over budget ({lines}/{budget} lines) — prune via /sync"
            ));
        }
    }

    let nonempty = body.lines().filter(|l| !l.trim().is_empty()).count();
    let headings = body
        .lines()
        .filter(|l| l.trim_start().starts_with('#'))
        .count();
    if issue.is_none() && (nonempty < rule.min_nonempty || headings < rule.min_headings) {
        issue = Some(format!(
            "{path} is too brief for onboarding ({nonempty} content lines, {headings} headings) — populate real project detail via /onboard"
        ));
    }

    let ready = issue.is_none();
    OnboardingFileStatus {
        path: path.to_string(),
        exists: true,
        lines,
        placeholder,
        ready,
        issue,
    }
}

/// Inspect the five required onboarding context files and report readiness.
pub fn onboarding_status(root: &Path) -> OnboardingStatus {
    let budget = ProjectConfig::load(root)
        .map(|cfg| cfg.agents_md_budget)
        .unwrap_or(DEFAULT_LINE_BUDGET);
    let mut files = Vec::new();
    let mut issues = Vec::new();

    for rule in RULES {
        let primary_exists = is_regular_file(root, rule.path);
        let mut status = if primary_exists {
            Some(evaluate_onboarding_file(root, rule.path, rule, budget))
        } else {
            None
        };

        if !matches!(&status, Some(s) if s.ready) {
            for alt in rule.alt_paths {
                if is_regular_file(root, alt) {
                    let alt_status = evaluate_onboarding_file(root, alt, rule, budget);
                    if alt_status.ready {
                        status = Some(alt_status);
                        break;
                    }
                    if status.is_none() {
                        status = Some(alt_status);
                    }
                }
            }
        }

        let resolved = status.unwrap_or_else(|| OnboardingFileStatus {
            path: rule.path.to_string(),
            exists: false,
            lines: 0,
            placeholder: false,
            ready: false,
            issue: Some(format!("{} is missing — run /onboard", rule.path)),
        });

        if let Some(issue) = &resolved.issue {
            issues.push(issue.clone());
        }
        files.push(resolved);
    }

    let ready = files.iter().filter(|f| f.ready).count();
    let total = files.len();
    let complete = issues.is_empty();
    let next_step = if complete {
        "Context files are populated — use /scope to plan the next slice and /sync to keep docs current."
            .to_string()
    } else {
        "Run /onboard in your coding agent: infer from repo evidence, ask only what code cannot answer, and populate all five context files with detailed project-specific content."
            .to_string()
    };
    OnboardingStatus {
        complete,
        ready,
        total,
        files,
        issues,
        next_step,
    }
}

fn is_regular_file(root: &Path, rel: &str) -> bool {
    let path = root.join(rel);
    matches!(
        fs::symlink_metadata(&path),
        Ok(meta) if meta.is_file() && !meta.file_type().is_symlink()
    )
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max).collect();
    out.push('…');
    out
}

fn is_manifest_name(name: &str) -> bool {
    matches!(
        name,
        "package.json"
            | "cargo.toml"
            | "go.mod"
            | "pyproject.toml"
            | "requirements.txt"
            | "pipfile"
            | "gemfile"
            | "composer.json"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "mix.exs"
            | "pubspec.yaml"
            | "package.swift"
            | "setup.py"
    ) || name.ends_with(".csproj")
        || name.ends_with(".fsproj")
        || name.ends_with(".sln")
}

fn is_config_file(rel: &str, name: &str) -> bool {
    const EXACT: &[&str] = &[
        "dockerfile",
        "makefile",
        "gnumakefile",
        "justfile",
        "taskfile.yml",
        "taskfile.yaml",
        "flake.nix",
        "turbo.json",
        "nx.json",
        "pnpm-workspace.yaml",
        "tsconfig.json",
        "jsconfig.json",
        "biome.json",
        "biome.jsonc",
        "rustfmt.toml",
        "rust-toolchain",
        "rust-toolchain.toml",
        "clippy.toml",
        "pytest.ini",
        "tox.ini",
        "ruff.toml",
        "mypy.ini",
        "setup.cfg",
        "vercel.json",
        "netlify.toml",
        "render.yaml",
        "railway.json",
        "codeowners",
        "schema.prisma",
        "openapi.yaml",
        "openapi.yml",
        "openapi.json",
        "swagger.yaml",
        "swagger.yml",
        "swagger.json",
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yml",
        "compose.yaml",
    ];
    if EXACT.contains(&name) {
        return true;
    }
    if name.starts_with("dockerfile.")
        || name.starts_with("docker-compose.")
        || name.starts_with("compose.")
        || name.starts_with(".eslintrc")
        || name.starts_with(".prettierrc")
        || name.starts_with("tsconfig.")
        || name.starts_with("tailwind.config.")
        || name.starts_with("postcss.config.")
        || name.starts_with("next.config.")
        || name.starts_with("vite.config.")
        || name.starts_with("nuxt.config.")
        || name.starts_with("svelte.config.")
        || name.starts_with("astro.config.")
        || name.starts_with("webpack.config.")
        || name.starts_with("rollup.config.")
        || name.starts_with("playwright.config.")
        || name.starts_with("cypress.config.")
        || name.starts_with("vitest.config.")
        || name.starts_with("jest.config.")
        || name.starts_with("prettier.config.")
        || name.starts_with("eslint.config.")
    {
        return true;
    }
    rel.ends_with(".tf")
}

fn language_for_ext(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "rs" => "Rust",
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "rb" => "Ruby",
        "php" => "PHP",
        "cs" => "C#",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => "C++",
        "swift" => "Swift",
        "m" | "mm" => "Objective-C",
        "scala" => "Scala",
        "dart" => "Dart",
        "ex" | "exs" => "Elixir",
        "erl" | "hrl" => "Erlang",
        "lua" => "Lua",
        "sh" | "bash" | "zsh" => "Shell",
        "ps1" => "PowerShell",
        "sql" => "SQL",
        "html" | "htm" => "HTML",
        "css" | "scss" | "sass" | "less" => "CSS",
        "vue" => "Vue",
        "svelte" => "Svelte",
        "astro" => "Astro",
        "zig" => "Zig",
        "r" => "R",
        "clj" | "cljs" => "Clojure",
        "hs" => "Haskell",
        "ml" | "mli" => "OCaml",
        "fs" | "fsx" => "F#",
        "groovy" => "Groovy",
        "pl" | "pm" => "Perl",
        _ => return None,
    })
}

fn is_test_file(rel: &str, name: &str, ext: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    let in_test_dir = parts[..parts.len().saturating_sub(1)].iter().any(|part| {
        matches!(
            part.to_ascii_lowercase().as_str(),
            "test" | "tests" | "__tests__" | "spec" | "specs" | "e2e" | "integration"
        )
    });
    in_test_dir
        || name.contains(".test.")
        || name.contains(".spec.")
        || (name.starts_with("test_") && ext == "py")
        || name.ends_with("_test.go")
        || name.ends_with("_test.rs")
        || name.ends_with("test.java")
        || name.ends_with("tests.java")
        || name.ends_with("test.cs")
        || name.ends_with("tests.cs")
}

#[derive(Default)]
struct ReconScan {
    source_files: usize,
    test_files: usize,
    visited: usize,
    truncated: bool,
    languages: BTreeMap<&'static str, (usize, usize)>,
    top_level: BTreeMap<String, usize>,
    manifests: BTreeSet<String>,
    config_files: BTreeSet<String>,
    docs: BTreeSet<String>,
}

impl ReconScan {
    fn walk(&mut self, dir: &Path, rel_dir: &str, depth: usize) {
        if self.truncated || depth > MAX_SCAN_DEPTH {
            return;
        }
        let Ok(read) = fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            if self.truncated {
                break;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let rel = if rel_dir.is_empty() {
                name.to_string()
            } else {
                format!("{rel_dir}/{name}")
            };
            if meta.is_dir() {
                if name.starts_with('.') || SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(name)) {
                    continue;
                }
                self.walk(&path, &rel, depth + 1);
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            self.visited += 1;
            if self.visited > MAX_SCAN_FILES {
                self.truncated = true;
                self.visited = MAX_SCAN_FILES;
                break;
            }
            if let Some((top, _)) = rel.split_once('/') {
                *self.top_level.entry(top.to_string()).or_insert(0) += 1;
            }
            let lower_name = name.to_ascii_lowercase();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if is_manifest_name(&lower_name) && self.manifests.len() < MAX_LIST {
                self.manifests.insert(rel.clone());
            }
            if is_config_file(&rel, &lower_name) && self.config_files.len() < MAX_CONFIG_FILES {
                self.config_files.insert(rel.clone());
            }
            if matches!(ext.as_str(), "md" | "mdx" | "markdown") && self.docs.len() < MAX_LIST {
                self.docs.insert(rel.clone());
            }
            if let Some(lang) = language_for_ext(&ext) {
                let lines = if meta.len() <= MAX_LINES_PER_FILE_BYTES {
                    fs::read(&path)
                        .map(|bytes| String::from_utf8_lossy(&bytes).lines().count())
                        .unwrap_or(0)
                } else {
                    0
                };
                let entry = self.languages.entry(lang).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += lines;
                self.source_files += 1;
                if is_test_file(&rel, &lower_name, &ext) {
                    self.test_files += 1;
                }
            }
        }
    }
}

fn read_package_json(root: &Path) -> Option<PackageJsonInfo> {
    if !is_regular_file(root, "package.json") {
        return None;
    }
    let raw = fs::read_to_string(root.join("package.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let string_field = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let mut scripts = BTreeMap::new();
    if let Some(obj) = value.get("scripts").and_then(|v| v.as_object()) {
        for (key, val) in obj {
            if scripts.len() >= 60 {
                break;
            }
            if let Some(script) = val.as_str() {
                scripts.insert(key.clone(), truncate_chars(script, 240));
            }
        }
    }
    let mut dependencies = BTreeMap::new();
    let mut dependencies_truncated = false;
    for section in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        let Some(obj) = value.get(section).and_then(|v| v.as_object()) else {
            continue;
        };
        for (key, val) in obj {
            if dependencies.len() >= 120 {
                dependencies_truncated = true;
                break;
            }
            if let Some(version) = val.as_str() {
                dependencies.insert(key.clone(), version.to_string());
            }
        }
    }
    Some(PackageJsonInfo {
        path: "package.json".to_string(),
        name: string_field("name"),
        version: string_field("version"),
        package_manager: string_field("packageManager"),
        scripts,
        dependencies,
        dependencies_truncated,
    })
}

fn detect_package_manager(root: &Path, package_json: Option<&PackageJsonInfo>) -> Option<String> {
    if let Some(pm) = package_json.and_then(|p| p.package_manager.as_deref()) {
        let name = pm.split('@').next().unwrap_or(pm).trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    for (file, manager) in [
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("package-lock.json", "npm"),
        ("bun.lockb", "bun"),
        ("bun.lock", "bun"),
        ("uv.lock", "uv"),
        ("poetry.lock", "poetry"),
        ("Pipfile.lock", "pipenv"),
        ("Cargo.lock", "cargo"),
        ("go.sum", "go modules"),
        ("Gemfile.lock", "bundler"),
        ("composer.lock", "composer"),
        ("pubspec.lock", "pub"),
    ] {
        if is_regular_file(root, file) {
            return Some(manager.to_string());
        }
    }
    None
}

fn collect_env(root: &Path) -> (Vec<String>, Vec<String>) {
    const ENV_FILES: &[&str] = &[
        ".env.example",
        ".env.sample",
        ".env.template",
        ".env.dist",
        "example.env",
    ];
    let mut files = Vec::new();
    let mut keys = BTreeSet::new();
    for name in ENV_FILES {
        if !is_regular_file(root, name) {
            continue;
        }
        files.push((*name).to_string());
        let bytes = fs::read(root.join(name)).unwrap_or_default();
        let capped = &bytes[..bytes.len().min(64 * 1024)];
        let text = String::from_utf8_lossy(capped);
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = line.strip_prefix("export ").unwrap_or(line);
            let Some((key, _)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if !key.is_empty()
                && key.len() <= 80
                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && keys.len() < MAX_ENV_KEYS
            {
                keys.insert(key.to_string());
            }
        }
    }
    (files, keys.into_iter().collect())
}

fn collect_ci(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let dir = root.join(".github/workflows");
    if let Ok(read) = fs::read_dir(&dir) {
        let mut paths: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.file_type().is_symlink() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".yml") || lower.ends_with(".yaml") {
                if let Ok(rel) = path.strip_prefix(root) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    for name in [
        ".gitlab-ci.yml",
        ".circleci/config.yml",
        "azure-pipelines.yml",
        "Jenkinsfile",
        ".buildkite/pipeline.yml",
        "bitbucket-pipelines.yml",
    ] {
        if is_regular_file(root, name) {
            out.push(name.to_string());
        }
    }
    out.sort();
    out
}

fn collect_task_targets(root: &Path) -> Vec<String> {
    let mut targets = BTreeSet::new();
    for file in [
        "Makefile",
        "makefile",
        "GNUmakefile",
        "justfile",
        "Justfile",
    ] {
        if !is_regular_file(root, file) {
            continue;
        }
        let Ok(raw) = fs::read_to_string(root.join(file)) else {
            continue;
        };
        for line in raw.lines() {
            if line.starts_with(char::is_whitespace) || line.trim_start().starts_with('#') {
                continue;
            }
            let Some((lhs, _)) = line.split_once(':') else {
                continue;
            };
            if lhs.contains('=') {
                continue;
            }
            for target in lhs.split_whitespace() {
                if targets.len() >= 80 {
                    break;
                }
                if target.starts_with('.')
                    || target.starts_with('%')
                    || target.contains('$')
                    || target.contains('/')
                {
                    continue;
                }
                if target
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
                {
                    targets.insert(target.to_string());
                }
            }
        }
    }
    targets.into_iter().collect()
}

fn git_output(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "core.fsmonitor=false"])
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn collect_git(root: &Path) -> Option<GitSummary> {
    let branch = git_output(root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let head = git_output(root, &["rev-parse", "--short", "HEAD"])?;
    let dirty = git_output(root, &["status", "--porcelain"])
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let recent_commits = git_output(root, &["log", "-n", "5", "--pretty=format:%h %s"])
        .map(|text| {
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some(GitSummary {
        branch,
        head,
        dirty,
        recent_commits,
    })
}

/// Build a deterministic, read-only onboarding recon report for a repository.
pub fn build_onboarding_recon(root: &Path) -> Result<OnboardingRecon> {
    let onboarding = onboarding_status(root);
    let package_json = read_package_json(root);
    let package_manager = detect_package_manager(root, package_json.as_ref());
    let mut scan = ReconScan::default();
    scan.walk(root, "", 0);
    let (env_files, env_keys) = collect_env(root);
    let ci_workflows = collect_ci(root);
    let task_targets = collect_task_targets(root);
    let git = collect_git(root);
    let project = ProjectConfig::load(root)
        .map(|cfg| cfg.project_name)
        .unwrap_or_else(|_| {
            root.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("project")
                .to_string()
        });

    let mut languages: Vec<LanguageCount> = scan
        .languages
        .into_iter()
        .map(|(language, (files, lines))| LanguageCount {
            language: language.to_string(),
            files,
            lines,
        })
        .collect();
    languages.sort_by(|a, b| {
        b.lines
            .cmp(&a.lines)
            .then_with(|| b.files.cmp(&a.files))
            .then_with(|| a.language.cmp(&b.language))
    });
    languages.truncate(20);

    let mut top_level: Vec<DirCount> = scan
        .top_level
        .into_iter()
        .map(|(path, files)| DirCount { path, files })
        .collect();
    top_level.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.path.cmp(&b.path)));
    top_level.truncate(MAX_LIST);

    Ok(OnboardingRecon {
        project,
        onboarding,
        manifests: scan.manifests.into_iter().collect(),
        package_manager,
        package_json,
        task_targets,
        languages,
        source_files: scan.source_files,
        test_files: scan.test_files,
        top_level,
        config_files: scan.config_files.into_iter().collect(),
        ci_workflows,
        env_files,
        env_keys,
        docs: scan.docs.into_iter().collect(),
        git,
        scan_truncated: scan.truncated,
    })
}

fn preview(items: &[String], max: usize) -> String {
    if items.is_empty() {
        return "none detected".to_string();
    }
    let shown = items
        .iter()
        .take(max)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > max {
        format!("{shown}, … +{} more", items.len() - max)
    } else {
        shown
    }
}

/// Render the crate::onboarding recon as a concise human-readable report.
pub fn render_onboarding_report(recon: &OnboardingRecon) -> String {
    let mut out = String::new();
    let status = &recon.onboarding;
    let _ = writeln!(out, "ForgeFlow onboarding recon — {}", recon.project);
    let _ = writeln!(
        out,
        "Status: {} ({}/{} context files ready)",
        if status.complete {
            "COMPLETE"
        } else {
            "NEEDED — run /onboard"
        },
        status.ready,
        status.total
    );
    out.push_str("Context files:\n");
    for file in &status.files {
        let mark = if file.ready { "✓" } else { "✗" };
        let note = file.issue.as_deref().unwrap_or("ready");
        let _ = writeln!(out, "  {mark} {} — {note}", file.path);
    }

    let _ = writeln!(out, "Manifests: {}", preview(&recon.manifests, 12));
    if let Some(pm) = &recon.package_manager {
        let _ = writeln!(out, "Package manager: {pm}");
    }
    if let Some(pkg) = &recon.package_json {
        let label = match (&pkg.name, &pkg.version) {
            (Some(name), Some(version)) => format!("{name}@{version}"),
            (Some(name), None) => name.clone(),
            _ => "package.json".to_string(),
        };
        let _ = writeln!(out, "Package: {label}");
        if !pkg.scripts.is_empty() {
            let scripts: Vec<String> = pkg
                .scripts
                .iter()
                .map(|(name, cmd)| format!("{name} = {}", truncate_chars(cmd, 100)))
                .collect();
            let _ = writeln!(out, "Package scripts: {}", preview(&scripts, 8));
        }
    }
    if !recon.task_targets.is_empty() {
        let _ = writeln!(
            out,
            "Make/just targets: {}",
            preview(&recon.task_targets, 20)
        );
    }
    if recon.languages.is_empty() {
        let _ = writeln!(out, "Languages: none detected");
    } else {
        let langs: Vec<String> = recon
            .languages
            .iter()
            .map(|l| format!("{} ({} files, {} lines)", l.language, l.files, l.lines))
            .collect();
        let _ = writeln!(out, "Languages: {}", preview(&langs, 8));
    }
    let _ = writeln!(
        out,
        "Source: {} files scanned; tests: {} test files detected",
        recon.source_files, recon.test_files
    );
    let dirs: Vec<String> = recon
        .top_level
        .iter()
        .map(|d| format!("{} ({})", d.path, d.files))
        .collect();
    let _ = writeln!(out, "Top-level dirs: {}", preview(&dirs, 12));
    let _ = writeln!(out, "CI: {}", preview(&recon.ci_workflows, 8));
    let _ = writeln!(out, "Config files: {}", preview(&recon.config_files, 12));
    if recon.env_files.is_empty() {
        let _ = writeln!(out, "Env files: none detected");
    } else {
        let _ = writeln!(
            out,
            "Env files: {} | keys: {}",
            preview(&recon.env_files, 5),
            preview(&recon.env_keys, 20)
        );
    }
    let _ = writeln!(out, "Docs: {}", preview(&recon.docs, 12));
    if let Some(git) = &recon.git {
        let _ = writeln!(
            out,
            "Git: {} @ {} ({}) | recent: {}",
            git.branch,
            git.head,
            if git.dirty { "dirty" } else { "clean" },
            preview(&git.recent_commits, 3)
        );
    } else {
        let _ = writeln!(out, "Git: not a git repository");
    }
    if recon.scan_truncated {
        let _ = writeln!(
            out,
            "Note: scan stopped after {MAX_SCAN_FILES} files; inspect large directories directly."
        );
    }
    let _ = writeln!(out, "Next: {}", status.next_step);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents_md::{MANAGED_END, MANAGED_START};
    use tempfile::tempdir;

    fn write_complete_context(root: &Path) {
        fs::create_dir_all(root.join(".workflow/scope")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(
            root.join("AGENTS.md"),
            concat!(
                "# Demo Agent Context\n\n",
                "## What This Project Is\nDemo billing service for internal teams.\n\n",
                "## Commands\n- Dev: `pnpm dev`\n- Test: `pnpm test`\n\n",
                "## Who Owns What\n- Billing: `src/billing.rs`\n\n",
                "## Invariants\n- Credits mutate in one transaction.\n\n",
                "<!-- forgeflow:start -->\n## ForgeFlow\nmanaged\n<!-- forgeflow:end -->\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join(".workflow/design.md"),
            concat!(
                "# Design System\n\n",
                "## Visual Direction\nWarm charcoal dashboard with amber accents.\n\n",
                "## Tokens\n- Surface: `#191714` (`src/theme.css`)\n",
                "- Accent: `#ff9a3d` (`src/theme.css`)\n\n",
                "## Components\n- Primary button: amber fill, dark ink, 8px radius.\n",
                "- Cards: 12px radius, 1px border.\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join(".workflow/scope/scope.md"),
            concat!(
                "# Product Scope — Demo\n\n",
                "## Goal\nInternal billing dashboard for finance operators.\n\n",
                "## Shipped Capabilities\n- Invoice list with filters (`src/invoices.rs`).\n",
                "- Stripe webhook ingestion (`src/webhook.rs`).\n",
                "- CSV export for monthly reconciliation.\n\n",
                "## Out of Scope\n- Consumer checkout flows.\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join("docs/ARCHITECTURE.md"),
            concat!(
                "# Architecture\n\n",
                "## System Overview\nRust API with SQLite storage and a web dashboard.\n\n",
                "## Components\n- `src/api.rs`: HTTP routes.\n- `src/billing.rs`: ledger service.\n",
                "- `src/store.rs`: SQLite persistence.\n\n",
                "## Data Model\n- `invoices` table keyed by `id`.\n",
                "- `ledger_entries` append-only with idempotency key.\n\n",
                "## Flows\nRequest -> auth -> billing service -> store -> response.\n",
                "- Tests live in `tests/`.\n"
            ),
        )
        .unwrap();
        fs::write(
            root.join("README.md"),
            concat!(
                "# Demo\n\n",
                "Internal billing dashboard for finance operators to review invoices and export monthly reports.\n\n",
                "## Quickstart\nRun `pnpm install` then `pnpm dev`; the API listens on port 3000.\n\n",
                "## Structure\n- `src/` application code\n- `docs/` architecture and design notes\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn fresh_init_is_incomplete_until_all_five_context_files_are_populated() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        crate::tracker::init_workflow_dirs(root).unwrap();
        crate::agents_md::inject_agents_md(root, 170, false).unwrap();

        let status = onboarding_status(root);
        assert!(!status.complete);
        assert_eq!(status.total, 5);
        assert_eq!(status.ready, 0);
        assert_eq!(status.files.len(), 5);
        assert!(status.issues.iter().any(|i| i.contains("AGENTS.md")));
        assert!(status
            .issues
            .iter()
            .any(|i| i.contains(".workflow/design.md")));
        assert!(status
            .files
            .iter()
            .any(|f| f.path == "AGENTS.md" && f.placeholder && !f.ready));
        assert!(status
            .issues
            .iter()
            .any(|i| i.contains(".workflow/scope/scope.md is missing")));

        write_complete_context(root);
        let status = onboarding_status(root);
        assert!(status.complete, "issues: {:?}", status.issues);
        assert_eq!(status.ready, 5);
        assert!(status.files.iter().all(|f| f.ready && f.issue.is_none()));
    }

    #[test]
    fn tbd_detection_ignores_explanatory_prose_and_code_but_catches_fields() {
        assert!(!has_placeholder_markers(
            "Run onboarding so files are free of `TBD` tokens.\nIt flags `TBD` tokens and never leaves `TBD` behind.\n"
        ));
        assert!(!has_placeholder_markers(
            "Example output:\n```text\nStatus: TBD\n```\n"
        ));
        assert!(has_placeholder_markers("- **Build**: TBD — run /onboard\n"));
        assert!(has_placeholder_markers("- **Build**: `TBD`\n"));
        assert!(has_placeholder_markers("`TBD`\n"));
        assert!(has_placeholder_markers("| Owner | `TBD` |\n"));
        assert!(has_placeholder_markers("Owner: tbd\n"));
        assert!(has_placeholder_markers(
            "<!-- forgeflow:design-template -->\n"
        ));
    }

    #[test]
    fn managed_block_detection_requires_markers_on_their_own_lines() {
        let prose =
            "Never touch content outside `<!-- forgeflow:start --> ... <!-- forgeflow:end -->`.\n";
        assert!(!strip_managed_block(prose).1);

        let with_block =
            format!("# Rules\n{MANAGED_START}\n## ForgeFlow\nmanaged\n{MANAGED_END}\n");
        let (body, has_block) = strip_managed_block(&with_block);
        assert!(has_block);
        assert!(body.contains("# Rules"));
        assert!(!body.contains("ForgeFlow"));
    }

    #[test]
    fn flags_tbd_over_budget_missing_block_and_brief_files() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        write_complete_context(root);

        fs::write(
            root.join(".workflow/scope/scope.md"),
            "# Scope\n## Goal\nTBD\nStill deciding what this product is.\n## Users\nUnknown team.\n## Slices\nOne slice.\n## Out\nNothing yet.\n## Notes\nMore notes.\n",
        )
        .unwrap();
        let status = onboarding_status(root);
        assert!(!status.complete);
        assert!(status
            .issues
            .iter()
            .any(|i| i.contains(".workflow/scope/scope.md") && i.contains("placeholders")));

        // Old generic design template is still detected without the new marker.
        fs::write(
            root.join(".workflow/design.md"),
            "# Design System (`design.md`)\n\n## Visual Direction\n- **Aesthetic**: Clean, high-contrast, minimal.\n- **Typography**: Clear hierarchy.\n\n## Token Map\n- Background: `var(--bg-surface)`\n- Ink: `var(--text-primary)`\n\n## Verification Checklist\n- [ ] desktop\n- [ ] mobile\n",
        )
        .unwrap();
        let status = onboarding_status(root);
        assert!(status
            .issues
            .iter()
            .any(|i| i.contains(".workflow/design.md") && i.contains("placeholders")));

        // Missing managed block is reported.
        fs::write(
            root.join("AGENTS.md"),
            "# Agents\n## What\nDemo app.\n## Commands\n- test\n## Ownership\n- core\n## Invariants\n- none\n## Gotchas\n- none\n",
        )
        .unwrap();
        let status = onboarding_status(root);
        assert!(status.issues.iter().any(|i| i.contains("managed block")));

        // Over budget is reported even with a managed block.
        let mut big = String::from(
            "<!-- forgeflow:start -->\n## ForgeFlow\nmanaged\n<!-- forgeflow:end -->\n# Agents\n",
        );
        for i in 0..200 {
            let _ = writeln!(big, "- rule {i}");
        }
        fs::write(root.join("AGENTS.md"), big).unwrap();
        let status = onboarding_status(root);
        assert!(status.issues.iter().any(|i| i.contains("over budget")));

        // A too-brief README is rejected.
        fs::write(root.join("README.md"), "# Demo\nSmall app.\n").unwrap();
        let status = onboarding_status(root);
        assert!(status.issues.iter().any(|i| i.contains("too brief")));
    }

    #[test]
    fn recon_collects_stack_scripts_tests_ci_env_and_never_leaks_values() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        ProjectConfig::new("demo-app", true).save(root).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join(".github/workflows")).unwrap();
        fs::write(
            root.join("package.json"),
            r#"{
              "name": "demo-app",
              "version": "1.2.3",
              "packageManager": "pnpm@9.0.0",
              "scripts": {"dev": "vite", "test": "vitest run", "build": "tsc -b && vite build"},
              "dependencies": {"react": "^18.2.0"},
              "devDependencies": {"vitest": "^2.0.0", "typescript": "^5.5.0"}
            }"#,
        )
        .unwrap();
        fs::write(root.join("pnpm-lock.yaml"), "lockfileVersion: 9\n").unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
        fs::write(
            root.join("src/main.ts"),
            "export const x = 1;\nconsole.log(x);\n",
        )
        .unwrap();
        fs::write(
            root.join("src/app.test.ts"),
            "import { x } from './main';\nconsole.log(x);\n",
        )
        .unwrap();
        fs::write(
            root.join(".github/workflows/ci.yml"),
            "name: CI\non: push\n",
        )
        .unwrap();
        fs::write(
            root.join(".env.example"),
            "# secrets below are examples\nAPI_KEY=super-secret-value\nDATABASE_URL=postgres://user:pass@localhost/db\nexport DEBUG=1\n",
        )
        .unwrap();
        fs::write(
            root.join("Makefile"),
            "build:\n\tcargo build\n.PHONY: build test\n\ncheck:\n\tcargo check\n",
        )
        .unwrap();
        fs::write(root.join("README.md"), "# Demo App\n").unwrap();
        fs::write(root.join("tailwind.config.ts"), "export default {};\n").unwrap();

        let recon = build_onboarding_recon(root).unwrap();
        assert_eq!(recon.project, "demo-app");
        assert!(!recon.onboarding.complete);
        assert!(recon.manifests.contains(&"package.json".to_string()));
        assert!(recon.manifests.contains(&"Cargo.toml".to_string()));
        assert_eq!(recon.package_manager.as_deref(), Some("pnpm"));
        let pkg = recon.package_json.as_ref().unwrap();
        assert_eq!(pkg.name.as_deref(), Some("demo-app"));
        assert_eq!(pkg.version.as_deref(), Some("1.2.3"));
        assert_eq!(
            pkg.scripts.get("test").map(String::as_str),
            Some("vitest run")
        );
        assert!(pkg.dependencies.contains_key("react"));
        assert!(pkg.dependencies.contains_key("vitest"));
        assert_eq!(
            pkg.dependencies.get("react").map(String::as_str),
            Some("^18.2.0")
        );

        let ts = recon
            .languages
            .iter()
            .find(|l| l.language == "TypeScript")
            .unwrap();
        assert_eq!(ts.files, 3);
        assert!(ts.lines >= 5);
        assert_eq!(recon.source_files, 3);
        assert_eq!(recon.test_files, 1);
        assert!(recon
            .ci_workflows
            .contains(&".github/workflows/ci.yml".to_string()));
        assert!(recon
            .config_files
            .contains(&"tailwind.config.ts".to_string()));
        assert_eq!(recon.env_files, vec![".env.example".to_string()]);
        assert_eq!(
            recon.env_keys,
            vec![
                "API_KEY".to_string(),
                "DATABASE_URL".to_string(),
                "DEBUG".to_string()
            ]
        );
        assert!(recon.task_targets.contains(&"build".to_string()));
        assert!(recon.task_targets.contains(&"check".to_string()));

        let json = serde_json::to_string(&recon).unwrap();
        assert!(!json.contains("super-secret-value"));
        assert!(!json.contains("postgres://"));

        let text = render_onboarding_report(&recon);
        assert!(text.contains("ForgeFlow onboarding recon — demo-app"));
        assert!(text.contains("Status: NEEDED"));
        assert!(text.contains("Package manager: pnpm"));
        assert!(text.contains("TypeScript"));
        assert!(text.contains("API_KEY"));
        assert!(!text.contains("super-secret-value"));

        write_complete_context(root);
        let recon = build_onboarding_recon(root).unwrap();
        assert!(recon.onboarding.complete);
        assert!(render_onboarding_report(&recon).contains("Status: COMPLETE"));
    }

    #[cfg(unix)]
    #[test]
    fn recon_skips_symlinked_env_and_does_not_follow_symlink_dirs() {
        use std::os::unix::fs::symlink;
        let dir = tempdir().unwrap();
        let root = dir.path();
        let outside = tempdir().unwrap();
        fs::write(outside.path().join("secret.ts"), "const secret = 1;\n").unwrap();
        fs::write(outside.path().join(".env.example"), "LEAKED=1\n").unwrap();
        symlink(outside.path(), root.join("linked")).unwrap();
        symlink(
            outside.path().join(".env.example"),
            root.join(".env.example"),
        )
        .unwrap();
        fs::write(root.join("main.rs"), "fn main() {}\n").unwrap();

        let recon = build_onboarding_recon(root).unwrap();
        assert!(recon.env_files.is_empty());
        assert!(recon.env_keys.is_empty());
        let json = serde_json::to_string(&recon).unwrap();
        assert!(!json.contains("LEAKED"));
        assert!(!json.contains("secret.ts"));
        assert_eq!(recon.source_files, 1);
    }

    #[test]
    fn accepts_context_dir_equivalents_without_duplication() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("context")).unwrap();

        let agents_body = "# Demo\n\n## What This Project Is\nDemo app.\n\n## Commands\n- test\n\n## Who Owns What\n- core\n\n## Invariants\n- safe\n\n## Gotchas\n- none\n";
        fs::write(root.join("AGENTS.md"), agents_body).unwrap();
        crate::agents_md::inject_agents_md(root, 170, false).unwrap();
        fs::write(
            root.join("README.md"),
            "# Demo\n\nReal readme.\n\n## Usage\nRun it.\n\n## Tests\nRun cargo test.\n",
        )
        .unwrap();
        fs::write(
            root.join("context/architecture.md"),
            "# Architecture\n\n## Overview\nDual server.\nWeb and worker.\n\n## Components\nWeb and worker.\nAPI router.\n\n## Data Model\nTables and edges.\n\n## Flows\nRequest flows.\n\n## Tests\nUnit and integration.\n",
        )
        .unwrap();
        fs::write(
            root.join("context/ui-tokens.md"),
            "# UI Tokens\n\n## Colors\nPrimary: #123456\nSurface: #0b0a0c\n\n## Typography\nBody: Manrope 14px\nDisplay: Space Grotesk\n\n## Spacing\nBase unit: 4px\n",
        )
        .unwrap();
        fs::write(
            root.join("context/project-overview.md"),
            "# Project Overview\n\n## Goal\nBuild demo.\n\n## Users\nEngineers.\n\n## Capabilities\nTracking.\n\n## Constraints\nLocal only.\n",
        )
        .unwrap();

        let status = onboarding_status(root);
        assert!(status.complete, "issues: {:?}", status.issues);
        assert_eq!(status.ready, 5);
        assert!(status
            .files
            .iter()
            .any(|f| f.path == "context/architecture.md"));
        assert!(status
            .files
            .iter()
            .any(|f| f.path == "context/ui-tokens.md"));
        assert!(status
            .files
            .iter()
            .any(|f| f.path == "context/project-overview.md"));
    }
}
