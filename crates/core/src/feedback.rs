use crate::browser::percent_encode_component;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Write as _;
use std::process::{Command, Stdio};

pub const UPSTREAM_REPO: &str = "GNTI-X/forgeflow";
pub const SECURITY_ADVISORY_URL: &str =
    "https://github.com/GNTI-X/forgeflow/security/advisories/new";
/// GitHub rejects oversized URLs; keep prefilled form links under this bound.
pub const MAX_FORM_URL_LEN: usize = 8000;

pub const FEATURE_AREAS: &[&str] = &[
    "CLI / commands",
    "Agent integrations (MCP configs, skills, hooks)",
    "OpenCode (first-class)",
    "Tracker / ACTIVE.md / workflow",
    "Context indexer / search / ONNX",
    "Notice Board / desktop dashboard",
    "Installers / releases / packaging",
    "Documentation",
    "Other",
];

pub const BUG_INSTALL_METHODS: &[&str] = &[
    "install.sh",
    "install.ps1",
    "npx @gnti-x/forgeflow",
    "cargo install / built from source",
    "GitHub Release download",
    "Other",
];

pub const BUG_AGENT_CHOICES: &[&str] = &[
    "OpenCode",
    "Claude Code",
    "Cursor",
    "Codex",
    "Gemini CLI",
    "Antigravity",
    "Windsurf / Devin Desktop",
    "Cline",
    "Other / not agent-specific",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedbackKind {
    Feature,
    Bug,
}

impl FeedbackKind {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "feature" | "improvement" | "idea" => Ok(Self::Feature),
            "bug" | "bug-report" | "issue" => Ok(Self::Bug),
            other => bail!("Unknown feedback kind `{other}`; expected `feature` or `bug`."),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Feature => "feature",
            Self::Bug => "bug",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Feature => "feat",
            Self::Bug => "bug",
        }
    }

    fn template(self) -> &'static str {
        match self {
            Self::Feature => "feature_request.yml",
            Self::Bug => "bug_report.yml",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Feature => "enhancement",
            Self::Bug => "bug",
        }
    }

    fn fields(self) -> &'static [FieldSpec] {
        match self {
            Self::Feature => FEATURE_FIELDS,
            Self::Bug => BUG_FIELDS,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FieldSpec {
    id: &'static str,
    label: &'static str,
    required: bool,
}

const FEATURE_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        id: "problem",
        label: "Problem / use case",
        required: true,
    },
    FieldSpec {
        id: "proposal",
        label: "Proposed solution",
        required: true,
    },
    FieldSpec {
        id: "alternatives",
        label: "Alternatives considered",
        required: false,
    },
    FieldSpec {
        id: "area",
        label: "Area",
        required: true,
    },
    FieldSpec {
        id: "context",
        label: "Additional context",
        required: false,
    },
];

const BUG_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        id: "what-happened",
        label: "What happened?",
        required: true,
    },
    FieldSpec {
        id: "reproduce",
        label: "Steps to reproduce",
        required: true,
    },
    FieldSpec {
        id: "version",
        label: "ForgeFlow version",
        required: true,
    },
    FieldSpec {
        id: "install",
        label: "How did you install ForgeFlow?",
        required: true,
    },
    FieldSpec {
        id: "environment",
        label: "OS / architecture",
        required: true,
    },
    FieldSpec {
        id: "agents",
        label: "Which coding agent(s) are involved?",
        required: false,
    },
    FieldSpec {
        id: "logs",
        label: "Relevant output / logs",
        required: false,
    },
    FieldSpec {
        id: "context",
        label: "Additional context",
        required: false,
    },
];

/// A sanitized, validated upstream issue draft plus its prefilled GitHub form URL.
#[derive(Debug, Clone, Serialize)]
pub struct FeedbackDraft {
    pub kind: FeedbackKind,
    pub repo: &'static str,
    pub title: String,
    pub body: String,
    pub template: &'static str,
    pub label: &'static str,
    pub form_url: String,
    /// True when the draft was too long to prefill in the GitHub form URL,
    /// so `form_url` carries only the template and title.
    pub form_url_truncated: bool,
    pub security_advisory_url: &'static str,
}

impl FeedbackDraft {
    pub fn build(kind: FeedbackKind, title: &str, body: &str) -> Result<Self> {
        let title = normalize_title(kind, title)?;
        if let Some(secret) = find_obvious_secret(&title).or_else(|| find_obvious_secret(body)) {
            bail!(
                "Refusing to prepare a public issue: the draft looks like it contains {secret}. \
                 Remove or redact it first. If this is a security vulnerability, report it privately \
                 at {SECURITY_ADVISORY_URL} instead of filing a public issue."
            );
        }

        let mut values = parse_sections(kind, body)?;
        if kind == FeedbackKind::Bug {
            for (id, fallback) in [
                ("version", default_version()),
                ("environment", default_environment()),
            ] {
                let entry = values.entry(id).or_default();
                if entry.trim().is_empty() {
                    *entry = fallback;
                }
            }
        }

        let missing: Vec<String> = kind
            .fields()
            .iter()
            .filter(|spec| {
                spec.required
                    && values
                        .get(spec.id)
                        .map(|value| value.trim().is_empty())
                        .unwrap_or(true)
            })
            .map(|spec| format!("`### {}`", spec.label))
            .collect();
        if !missing.is_empty() {
            bail!(
                "Missing required section(s) for a {} issue: {}. Expected sections: {}.",
                kind.as_str(),
                missing.join(", "),
                expected_headings(kind.fields())
            );
        }

        match kind {
            FeedbackKind::Feature => {
                if let Some(area) = values.get_mut("area") {
                    *area = canonical_choice(area, FEATURE_AREAS, "Area")?.to_string();
                }
            }
            FeedbackKind::Bug => {
                if let Some(install) = values.get_mut("install") {
                    let field = "How did you install ForgeFlow?";
                    *install = canonical_choice(install, BUG_INSTALL_METHODS, field)?.to_string();
                }
                if let Some(agents) = values.get_mut("agents") {
                    let field = "Which coding agent(s) are involved?";
                    *agents =
                        canonical_checkbox_choices(agents, BUG_AGENT_CHOICES, field)?.join("\n");
                }
            }
        }

        let body = render_body(kind, &values);
        let full_url = build_form_url(kind, &title, &values);
        let (form_url, form_url_truncated) = if full_url.len() > MAX_FORM_URL_LEN {
            (minimal_form_url(kind, &title), true)
        } else {
            (full_url, false)
        };
        Ok(Self {
            kind,
            repo: UPSTREAM_REPO,
            title,
            body,
            template: kind.template(),
            label: kind.label(),
            form_url,
            form_url_truncated,
            security_advisory_url: SECURITY_ADVISORY_URL,
        })
    }
}

/// Create the issue through the authenticated GitHub CLI (`gh`).
pub fn submit_with_gh(draft: &FeedbackDraft) -> Result<String> {
    let mut child = Command::new("gh")
        .args([
            "issue",
            "create",
            "--repo",
            UPSTREAM_REPO,
            "--title",
            draft.title.as_str(),
            "--body-file",
            "-",
            "--label",
            draft.label,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => anyhow::anyhow!(
                "GitHub CLI (`gh`) was not found on PATH. Install it and run `gh auth login`, \
                 or use `--open` / `--print-url` instead."
            ),
            _ => anyhow::anyhow!("Failed to start `gh issue create`: {err}"),
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        let write_result = stdin.write_all(draft.body.as_bytes());
        drop(stdin);
        if let Err(err) = write_result {
            let _ = child.wait();
            return Err(err).context("Failed to send the issue body to `gh`");
        }
    }

    let output = child
        .wait_with_output()
        .context("Failed to wait for `gh issue create`")?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let details = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        bail!(
            "`gh issue create` failed: {details}. Check `gh auth status` and repository access, \
             or use `--open` / `--print-url` to submit in the browser."
        );
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let url = stdout
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.starts_with("https://") && line.contains("/issues/"))
        .unwrap_or_default()
        .to_string();
    if url.is_empty() {
        bail!(
            "`gh issue create` succeeded but did not print an issue URL. Check the repository issues page."
        );
    }
    Ok(url)
}

fn normalize_title(kind: FeedbackKind, title: &str) -> Result<String> {
    let title = title.trim();
    if title.is_empty() {
        bail!("Issue title may not be empty.");
    }
    if title.chars().any(|c| c == '\n' || c == '\r') {
        bail!("Issue title must be a single line.");
    }
    let lower = title.to_ascii_lowercase();
    let already_prefixed = match kind {
        FeedbackKind::Feature => lower.starts_with("feat:") || lower.starts_with("feature:"),
        FeedbackKind::Bug => lower.starts_with("bug:") || lower.starts_with("fix:"),
    };
    if already_prefixed {
        Ok(title.to_string())
    } else {
        Ok(format!("{}: {title}", kind.prefix()))
    }
}

fn parse_sections(kind: FeedbackKind, body: &str) -> Result<BTreeMap<&'static str, String>> {
    let specs = kind.fields();
    let mut values: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut current: Option<(&'static str, String)> = None;
    let mut in_fence = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
        }
        if !in_fence {
            if let Some(heading) = section_heading(line) {
                if let Some((id, content)) = current.take() {
                    insert_section(&mut values, kind, id, &content)?;
                }
                let Some(spec) = specs
                    .iter()
                    .find(|spec| spec.label.eq_ignore_ascii_case(heading))
                else {
                    bail!(
                        "Unknown section `### {heading}`. {} issues use these sections: {}.",
                        title_case(kind.as_str()),
                        expected_headings(specs)
                    );
                };
                current = Some((spec.id, String::new()));
                continue;
            }
        }
        if let Some((_, content)) = current.as_mut() {
            if !content.is_empty() {
                content.push('\n');
            }
            content.push_str(line);
        } else if !trimmed.is_empty() {
            bail!(
                "Feedback body must start with a section heading (for example `### {}`). Expected sections: {}.",
                specs[0].label,
                expected_headings(specs)
            );
        }
    }

    if let Some((id, content)) = current.take() {
        insert_section(&mut values, kind, id, &content)?;
    }
    if values.is_empty() {
        bail!(
            "Feedback body has no sections. Expected sections: {}.",
            expected_headings(specs)
        );
    }
    Ok(values)
}

fn insert_section(
    values: &mut BTreeMap<&'static str, String>,
    kind: FeedbackKind,
    id: &'static str,
    content: &str,
) -> Result<()> {
    if values.contains_key(id) {
        let label = kind
            .fields()
            .iter()
            .find(|spec| spec.id == id)
            .map(|spec| spec.label)
            .unwrap_or(id);
        bail!("Duplicate section `### {label}` in the feedback body.");
    }
    values.insert(id, content.trim().to_string());
    Ok(())
}

fn section_heading(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("### ")
        .or_else(|| trimmed.strip_prefix("## "))?;
    let heading = rest.trim().trim_end_matches(':').trim();
    (!heading.is_empty()).then_some(heading)
}

fn expected_headings(specs: &[FieldSpec]) -> String {
    specs
        .iter()
        .map(|spec| format!("`### {}`", spec.label))
        .collect::<Vec<_>>()
        .join(", ")
}

fn title_case(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn canonical_choice<'a>(value: &str, choices: &[&'a str], field: &str) -> Result<&'a str> {
    let normalized = value.trim();
    choices
        .iter()
        .find(|choice| choice.eq_ignore_ascii_case(normalized))
        .copied()
        .ok_or_else(|| {
            anyhow::anyhow!(
                "{field} must match one of: {}. Got `{normalized}`.",
                choices.join(" | ")
            )
        })
}

/// Parse a checkboxes field (one label per line, comma-separated, or pasted
/// as `- [x]` / `- label` markdown list items) and canonicalize each entry to
/// the form's option labels, preserving order and dropping duplicates.
fn canonical_checkbox_choices(
    value: &str,
    choices: &[&'static str],
    field: &str,
) -> Result<Vec<&'static str>> {
    let mut selected: Vec<&'static str> = Vec::new();
    for raw in value.split(['\n', ',']) {
        let mut token = raw.trim();
        for marker in ["- [x]", "- [X]", "* [x]", "* [X]", "-", "*"] {
            if let Some(rest) = token.strip_prefix(marker) {
                token = rest.trim();
                break;
            }
        }
        if token.is_empty() {
            continue;
        }
        let choice = choices
            .iter()
            .find(|choice| choice.eq_ignore_ascii_case(token))
            .copied()
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "{field} has unknown choice `{token}`. Use any of: {}.",
                    choices.join(" | ")
                )
            })?;
        if !selected.contains(&choice) {
            selected.push(choice);
        }
    }
    Ok(selected)
}

fn default_version() -> String {
    format!("forgeflow {}", env!("CARGO_PKG_VERSION"))
}

fn default_environment() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

fn render_body(kind: FeedbackKind, values: &BTreeMap<&'static str, String>) -> String {
    let mut body = String::new();
    for spec in kind.fields() {
        if let Some(value) = values
            .get(spec.id)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            body.push_str("### ");
            body.push_str(spec.label);
            body.push_str("\n\n");
            body.push_str(value);
            body.push_str("\n\n");
        }
    }
    body.trim_end().to_string()
}

fn build_form_url(
    kind: FeedbackKind,
    title: &str,
    values: &BTreeMap<&'static str, String>,
) -> String {
    let mut url = format!(
        "https://github.com/{UPSTREAM_REPO}/issues/new?template={}&title={}",
        kind.template(),
        percent_encode_component(title)
    );
    for spec in kind.fields() {
        if let Some(value) = values
            .get(spec.id)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        {
            url.push('&');
            url.push_str(spec.id);
            url.push('=');
            if spec.id == "agents" {
                let joined = value
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join(",");
                url.push_str(&percent_encode_component(&joined));
            } else {
                url.push_str(&percent_encode_component(value));
            }
        }
    }
    url
}

fn minimal_form_url(kind: FeedbackKind, title: &str) -> String {
    format!(
        "https://github.com/{UPSTREAM_REPO}/issues/new?template={}&title={}",
        kind.template(),
        percent_encode_component(title)
    )
}

fn find_obvious_secret(text: &str) -> Option<&'static str> {
    if text.contains("-----BEGIN ") && text.contains("PRIVATE KEY-----") {
        return Some("a private key block");
    }
    const PREFIXES: &[(&str, usize, &str)] = &[
        ("ghp_", 20, "a GitHub token"),
        ("gho_", 20, "a GitHub token"),
        ("ghu_", 20, "a GitHub token"),
        ("ghs_", 20, "a GitHub token"),
        ("ghr_", 20, "a GitHub token"),
        ("github_pat_", 20, "a GitHub token"),
        ("npm_", 20, "an npm token"),
        ("xoxb-", 10, "a Slack token"),
        ("xoxp-", 10, "a Slack token"),
        ("xoxa-", 10, "a Slack token"),
        ("xoxr-", 10, "a Slack token"),
        ("xoxs-", 10, "a Slack token"),
        ("sk-", 20, "an API key"),
    ];
    for (prefix, min_tail, label) in PREFIXES {
        if contains_token(text, prefix, *min_tail) {
            return Some(label);
        }
    }
    if contains_aws_access_key(text) {
        return Some("an AWS access key");
    }
    None
}

fn contains_token(text: &str, prefix: &str, min_tail: usize) -> bool {
    text.match_indices(prefix).any(|(index, _)| {
        if !at_token_boundary(&text[..index]) {
            return false;
        }
        let tail = &text[index + prefix.len()..];
        let tail_len = tail
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .count();
        tail_len >= min_tail
    })
}

fn contains_aws_access_key(text: &str) -> bool {
    text.match_indices("AKIA").any(|(index, _)| {
        if !at_token_boundary(&text[..index]) {
            return false;
        }
        let tail = &text[index + 4..];
        let mut chars = tail.chars();
        let body_ok = (0..16).all(|_| {
            chars
                .next()
                .map(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                .unwrap_or(false)
        });
        let boundary_ok = chars
            .next()
            .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(true);
        body_ok && boundary_ok
    })
}

fn at_token_boundary(prefix: &str) -> bool {
    prefix
        .chars()
        .next_back()
        .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature_body() -> &'static str {
        r#"### Problem / use case
Agents have no way to file upstream improvements.

### Proposed solution
Add /feedback and forgeflow feedback.

### Area
CLI / commands

### Additional context
Sanitized example."#
    }

    fn bug_body(install: &str) -> String {
        format!(
            "### What happened?\n`forgeflow init` crashed.\n\n### Steps to reproduce\n1. Run `forgeflow init`\n\n### How did you install ForgeFlow?\n{install}"
        )
    }

    #[test]
    fn builds_feature_draft_with_prefilled_form_url() {
        let draft =
            FeedbackDraft::build(FeedbackKind::Feature, "Add feedback flow", feature_body())
                .unwrap();
        assert_eq!(draft.kind, FeedbackKind::Feature);
        assert_eq!(draft.repo, "GNTI-X/forgeflow");
        assert_eq!(draft.title, "feat: Add feedback flow");
        assert_eq!(draft.template, "feature_request.yml");
        assert_eq!(draft.label, "enhancement");
        assert!(draft.body.contains("### Problem / use case"));
        assert!(draft.body.contains("### Proposed solution"));
        assert!(draft.body.contains("### Area\n\nCLI / commands"));
        assert!(!draft.body.contains("Alternatives considered"));
        assert!(draft
            .form_url
            .starts_with("https://github.com/GNTI-X/forgeflow/issues/new?template=feature_request.yml&title=feat%3A%20Add%20feedback%20flow"));
        assert!(draft
            .form_url
            .contains("&problem=Agents%20have%20no%20way%20to%20file%20upstream%20improvements."));
        assert!(draft
            .form_url
            .contains("&proposal=Add%20%2Ffeedback%20and%20forgeflow%20feedback."));
        assert!(draft.form_url.contains("&area=CLI%20%2F%20commands"));
        assert!(draft.form_url.contains("&context=Sanitized%20example."));
        assert!(!draft.form_url.contains("&alternatives="));
        assert_eq!(draft.form_url.matches("&title=").count(), 1);
        assert!(!draft.form_url.contains("labels="));
    }

    #[test]
    fn normalizes_title_prefix_per_kind() {
        let already = FeedbackDraft::build(
            FeedbackKind::Feature,
            "feat: Already prefixed",
            feature_body(),
        )
        .unwrap();
        assert_eq!(already.title, "feat: Already prefixed");

        let bug = FeedbackDraft::build(FeedbackKind::Bug, "Crash on init", &bug_body("install.sh"))
            .unwrap();
        assert_eq!(bug.title, "bug: Crash on init");

        let fix = FeedbackDraft::build(
            FeedbackKind::Bug,
            "fix: Crash on init",
            &bug_body("install.sh"),
        )
        .unwrap();
        assert_eq!(fix.title, "fix: Crash on init");

        let err = FeedbackDraft::build(FeedbackKind::Feature, "   ", feature_body())
            .unwrap_err()
            .to_string();
        assert!(err.contains("may not be empty"));
    }

    #[test]
    fn bug_draft_autofills_version_and_environment() {
        let draft =
            FeedbackDraft::build(FeedbackKind::Bug, "Crash on init", &bug_body("install.sh"))
                .unwrap();
        assert_eq!(draft.template, "bug_report.yml");
        assert_eq!(draft.label, "bug");
        assert!(draft.body.contains(&format!(
            "### ForgeFlow version\n\nforgeflow {}",
            env!("CARGO_PKG_VERSION")
        )));
        assert!(draft.body.contains(&format!(
            "### OS / architecture\n\n{} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )));
        assert!(draft.form_url.contains("&version=forgeflow%20"));
        assert!(draft.form_url.contains("&install=install.sh"));
        assert!(draft.form_url.contains("&environment="));
        assert!(!draft.form_url.contains("&logs="));

        let with_agents = FeedbackDraft::build(
            FeedbackKind::Bug,
            "Crash in Cursor",
            "### What happened?\nCrash\n\n### Steps to reproduce\n1. Run init\n\n### How did you install ForgeFlow?\nOther\n\n### Which coding agent(s) are involved?\nCursor\n\n### Relevant output / logs\n```\npanic\n```",
        )
        .unwrap();
        assert!(with_agents
            .body
            .contains("### Which coding agent(s) are involved?\n\nCursor"));
        assert!(with_agents.form_url.contains("&agents=Cursor"));
        assert!(with_agents.form_url.contains("&logs="));

        let multi_agent = FeedbackDraft::build(
            FeedbackKind::Bug,
            "Crash in OpenCode and Claude",
            "### What happened?\nCrash\n\n### Steps to reproduce\n1. Run init\n\n### How did you install ForgeFlow?\nOther\n\n### Which coding agent(s) are involved?\n- [x] claude code\n- Cursor, OpenCode\n- claude code",
        )
        .unwrap();
        assert!(multi_agent
            .body
            .contains("### Which coding agent(s) are involved?\n\nClaude Code\nCursor\nOpenCode"));
        assert!(multi_agent
            .form_url
            .contains("&agents=Claude%20Code%2CCursor%2COpenCode"));

        let bad_agent = FeedbackDraft::build(
            FeedbackKind::Bug,
            "Crash",
            "### What happened?\nCrash\n\n### Steps to reproduce\n1. Run init\n\n### How did you install ForgeFlow?\nOther\n\n### Which coding agent(s) are involved?\nUnknown Agent",
        )
        .unwrap_err()
        .to_string();
        assert!(bad_agent.contains("unknown choice `Unknown Agent`"));
    }

    #[test]
    fn validates_required_sections_and_choices() {
        let err = FeedbackDraft::build(
            FeedbackKind::Feature,
            "Idea",
            "### Problem / use case\nOnly problem",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("Missing required section(s)"));
        assert!(err.contains("Proposed solution"));
        assert!(err.contains("Area"));

        let err = FeedbackDraft::build(
            FeedbackKind::Feature,
            "Idea",
            "### Problem / use case\nx\n\n### Proposed solution\ny\n\n### Area\nTeleportation",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("Area must match one of"));
        assert!(err.contains("Notice Board / desktop dashboard"));

        let err = FeedbackDraft::build(FeedbackKind::Bug, "Crash", &bug_body("snap package"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("How did you install ForgeFlow? must match one of"));
        assert!(err.contains("npx @gnti-x/forgeflow"));
    }

    #[test]
    fn rejects_malformed_sections_but_ignores_fenced_headings() {
        let err = FeedbackDraft::build(FeedbackKind::Feature, "Idea", "plain freeform text")
            .unwrap_err()
            .to_string();
        assert!(err.contains("must start with a section heading"));

        let err = FeedbackDraft::build(FeedbackKind::Feature, "Idea", "### Bogus\nx")
            .unwrap_err()
            .to_string();
        assert!(err.contains("Unknown section `### Bogus`"));

        let err = FeedbackDraft::build(
            FeedbackKind::Feature,
            "Idea",
            "### Problem / use case\na\n\n### Problem / use case\nb",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("Duplicate section `### Problem / use case`"));

        let body = "### Problem / use case\nExample:\n```markdown\n### Not a section\n```\n\n### Proposed solution\nFix\n\n### Area\nDocumentation";
        let draft = FeedbackDraft::build(FeedbackKind::Feature, "Docs", body).unwrap();
        assert!(draft.body.contains("### Not a section"));
        assert!(draft.form_url.contains("&problem="));
    }

    #[test]
    fn long_drafts_fall_back_to_title_only_form_url() {
        let long = "x".repeat(MAX_FORM_URL_LEN);
        let body = format!(
            "### Problem / use case\n{long}\n\n### Proposed solution\ny\n\n### Area\nDocumentation"
        );
        let draft = FeedbackDraft::build(FeedbackKind::Feature, "Long draft", &body).unwrap();
        assert!(draft.form_url_truncated);
        assert!(draft.form_url.len() < 300);
        assert!(draft.form_url.contains("template=feature_request.yml"));
        assert!(draft.form_url.contains("title=feat%3A%20Long%20draft"));
        assert!(!draft.form_url.contains("&problem="));
        assert!(draft.body.contains(&long));
    }

    #[test]
    fn rejects_obvious_secrets_in_title_or_body() {
        let token = format!("ghp_{}", "A".repeat(30));
        let body = format!(
            "### Problem / use case\nLeaked token {token}\n\n### Proposed solution\nRotate it\n\n### Area\nCLI / commands"
        );
        let err = FeedbackDraft::build(FeedbackKind::Feature, "Leak", &body)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Refusing to prepare a public issue"));
        assert!(err.contains("a GitHub token"));
        assert!(err.contains(SECURITY_ADVISORY_URL));

        let err = FeedbackDraft::build(
            FeedbackKind::Feature,
            "npm_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            feature_body(),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("an npm token"));

        let key_body = "### Problem / use case\n-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\n\n### Proposed solution\nx\n\n### Area\nDocumentation";
        let err = FeedbackDraft::build(FeedbackKind::Feature, "Key", key_body)
            .unwrap_err()
            .to_string();
        assert!(err.contains("a private key block"));
    }
}
