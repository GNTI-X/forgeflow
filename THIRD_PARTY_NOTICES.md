# Third-Party Notices

ForgeFlow is licensed under the **Apache License, Version 2.0** (see `LICENSE` and `NOTICE`). It also bundles the following third-party work, which remains under its own license.

## Cloudflare `security-audit` skill

- **Source:** <https://github.com/cloudflare/security-audit-skill>
- **Upstream path:** `skills/security-audit/`
- **Pinned commit:** `ff8913ca900023b4b50b7d0db54fb9c321d7d29f`
- **License:** MIT — Copyright (c) 2025-2026 Cloudflare, Inc.
- **Bundled at:** `assets/skills/security-audit/`
- **Full license text:** `assets/skills/security-audit/LICENSE`

ForgeFlow installs the complete skill directory into each detected agent's skills directory. The only local changes are the ForgeFlow stage/private-findings note at the top of `SKILL.md`, the `.workflow/security/` output-directory preference, and this notice; see `assets/skills/security-audit/FORGEFLOW-NOTICE.md`.
