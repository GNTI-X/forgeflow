use include_dir::{include_dir, Dir};

pub mod agents;
pub mod agents_md;
pub mod board;
pub mod browser;
pub mod comments;
pub mod config;
pub mod context;
pub mod continuity;
pub mod feedback;
pub mod mcp_config;
pub mod onboarding;
pub mod registry;
pub mod sessions;
pub mod tracker;
pub mod update;

/// All canonical skills, hooks, templates, and board.html embedded directly in the binary.
pub static EMBEDDED_ASSETS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../assets");

pub const SKILL_NAMES: &[&str] = &[
    "onboard",
    "scope",
    "audit",
    "architect",
    "develop",
    "check",
    "test",
    "security-audit",
    "handoff",
    "document",
    "sync",
    "debug",
    "feedback",
];
