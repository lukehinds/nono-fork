# `acme-corp/claude-yolo` — the demo pack

> Built live during the **"Live Dangerously (with skip permissions)"** webinar.

A workflow-specific nono pack that lets a team run Claude Code with
`--dangerously-skip-permissions` **safely**, because the real boundary is the
kernel-enforced nono sandbox — not Claude's own (escapable) permission prompts.

## What's in the bundle

| File | Artifact type | What it does |
|------|---------------|--------------|
| `package.json` | — (manifest) | Declares the pack: name, version, platforms, and the artifact list. |
| `policy.json` | `profile` (`install_as: claude-yolo`) | The sandbox policy. Extends `claude-code`, tightens network to an allowlist, injects the Anthropic key via the proxy so it never enters the process. |
| `.claude-plugin/plugin.json` | `plugin` | Claude Code plugin manifest wiring the skill + hooks. |
| `skills/nono-sandbox/SKILL.md` | `plugin` | Teaches the agent it's inside nono and how to diagnose denials instead of trying to escape. |
| `hooks/hooks.json` | `plugin` | Registers `PostToolUseFailure` + `PostToolUse(Bash)` diagnostics hooks. |
| `bin/nono-hook.sh`, `bin/nono-hook-bash.sh` | `plugin` | Hook scripts that inject "this is a nono boundary" context on denials. |
| `CLAUDE.md` | `instruction` (`placement: project`) | Project context, copied into the working dir on `nono pull --init`. |
| `.github/workflows/publish-claude-yolo.yml` | — (CI) | Trusted-publishing workflow. Sigstore keyless signing via GitHub OIDC. |

## The whole lifecycle in five commands

```bash
# 1. Validate the policy locally (no registry needed)
nono profile validate ./policy.json

# 2. See the fully-resolved policy after inheritance + group expansion
nono profile show ./policy.json

# 3. Dry-run: what would the sandbox allow, without running anything?
nono run --profile ./policy.json --dry-run -- claude

# 4. Publish: bump version in package.json, commit, then tag
git tag claude-yolo-v0.1.0 && git push origin claude-yolo-v0.1.0
#    (CI signs + uploads to the registry)

# 5. Anyone on the team pulls it and runs Claude, dangerously, safely
nono pull acme-corp/claude-yolo --init
nono run --profile claude-yolo -- claude --dangerously-skip-permissions
```

## Before you publish for real

1. Create the `claude-yolo` pack in the registry UI under the `acme-corp`
   namespace (must match your GitHub org).
2. Register a trusted publisher pinned to this repo + workflow path + the
   `refs/tags/claude-yolo-v*` ref pattern.
3. Replace `always-further/agent-sign@<pinned-sha>` with a pinned commit SHA.
4. Bump `version` in `package.json` **before** tagging — the registry records
   the manifest version, not the tag name.

See `../02-demo-script.md` for the full live runbook and
[`docs/cli/features/package-publishing`](../../../docs/cli/features/package-publishing.mdx)
for the authoritative producer guide.
