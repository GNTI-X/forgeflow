# Third-party notice: Cloudflare security-audit skill

This directory vendors the `security-audit` skill from Cloudflare:

- Source: <https://github.com/cloudflare/security-audit-skill>
- Upstream path: `skills/security-audit/`
- Pinned commit: `ff8913ca900023b4b50b7d0db54fb9c321d7d29f`
- License: MIT (see [LICENSE](LICENSE)); copyright Cloudflare, Inc.

## Local ForgeFlow modifications

- Added the **ForgeFlow integration** stage and private-findings policy at the top of `SKILL.md`.
- Updated the **Output directory** rule in `SKILL.md` to prefer the gitignored `.workflow/security/` directory in ForgeFlow projects.
- Everything else in this directory is copied verbatim from upstream.

ForgeFlow installs the whole directory (including companion references and Node.js helper scripts) into each detected agent's skills directory.
