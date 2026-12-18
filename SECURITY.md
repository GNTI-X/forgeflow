# Security Policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.1.x | ✅ |
| < 0.1.0 | ❌ |

## Reporting a vulnerability

Please **do not report security vulnerabilities through public GitHub issues, discussions, or pull requests**.

Report privately through GitHub's private vulnerability reporting:

**https://github.com/GNTI-X/forgeflow/security/advisories/new**

Include as much of the following as you can:

- Affected version (`forgeflow --version`) and platform/OS
- Which component is affected: CLI, installer scripts, MCP stdio server, context indexer, board server, hooks, skills/templates, or npm launcher
- A clear description of the impact and attack preconditions
- Reproduction steps or a proof of concept
- Any suggested fix or mitigation

### What to expect

- We aim to acknowledge reports within **3 business days**.
- We'll investigate, keep you updated on progress, and coordinate disclosure timing with you.
- Once a fix is released, we'll publish a GitHub Security Advisory and credit you if you wish.

Please give us a reasonable window to ship a fix before public disclosure.

## Scope and security model

ForgeFlow is a local developer tool. Areas in scope include:

- The `forgeflow` Rust CLI and `forgeflow mcp` stdio server
- Installer scripts (`scripts/install.sh`, `scripts/install.ps1`) and the npm launcher (`npm/bin/forgeflow.js`)
- Generated configs/hooks and the release workflow/packaging
- The local Notice Board HTTP server (`forgeflow board --serve`, bound to `127.0.0.1` with no authentication — do not expose it publicly)
- Command execution paths: hooks and skills run local commands and write agent configs; tampering with repository-provided configs or release assets is security-relevant

Out of scope:

- Vulnerabilities in third-party coding agents, editors, or MCP clients themselves (report those upstream)
- Issues requiring an attacker to already control your local machine, shell environment, or repository write access
- The optional `desktop/` dashboard's upstream framework (`anomalyco/rune`) — report upstream unless ForgeFlow's integration is at fault
- Missing hardening that has no realistic security impact

## Security audit skill and private findings

ForgeFlow bundles Cloudflare's MIT-licensed `security-audit` skill as `/security-audit`. It is a merge/release gate: use diff-review mode for a feature or PR, and a full audit before GA/releases or when explicitly requested.

Audit output is private by design. `forgeflow init` and `forgeflow upgrade` create `.workflow/.gitignore` containing `security/` and `reviews/`; keep reports, baselines, SARIF/JSON artifacts, and sensitive review notes under `.workflow/security/` or `.workflow/reviews/`. Never commit them, attach them to a public issue or pull request, or paste them into release notes. If you believe a finding affects ForgeFlow itself, report it through the private advisory link above.

## Safe harbor

We welcome good-faith security research. We will not pursue legal action or ask GitHub to take action against researchers who:

- Make a good-faith effort to avoid privacy violations, data destruction, and service disruption
- Only test against their own installations/projects
- Report findings promptly and privately, and do not exploit them beyond what is needed to demonstrate the issue

## Release integrity

Release binaries are built in GitHub Actions from tagged source and published with a `SHA256SUMS` file. The install scripts verify checksums when available. If you find a mismatch, stop and report it privately.
