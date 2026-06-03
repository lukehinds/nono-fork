# Project context (installed by the `acme-corp/claude-yolo` pack)

This repository is worked on by Claude Code running inside a **nono** sandbox
using the `claude-yolo` profile. You can run with
`--dangerously-skip-permissions` because nono — not Claude's own permission
prompts — is the enforced boundary.

## Ground rules

- Filesystem and network limits are **kernel-enforced**. If something is denied,
  it is policy, not a bug. See the `nono-sandbox` skill before reacting to any
  "permission denied" / EPERM / EACCES failure.
- Do **not** try to disable or escape the sandbox. There is no escape hatch.
- Need a path or host that's blocked? Diagnose with `nono why`, then either
  restart with `--allow <path>` (quick) or update the team's `claude-yolo`
  policy and re-publish (persistent).

## Working with nono policy

If you need the profile schema or field reference, run:

```bash
nono profile guide
```
