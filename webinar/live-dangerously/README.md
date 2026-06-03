# Webinar Kit — "Live Dangerously (with skip permissions)"

Everything needed to plan, present, and follow up the nono community webinar on
**building, publishing, and sharing your own custom sandbox package for your
favorite coding agent.**

> **The promise:** define a workflow-specific policy → bundle it with your
> favorite SKILLs and hooks → store it in your repo → publish and share it
> (team or community registry) → and pull the whole package into an isolated
> agent runtime with a **single command**. Then run Claude Code with
> `--dangerously-skip-permissions`… safely, because the kernel is the boundary.

Everything here is grounded in nono's **real, shipping** features (profiles,
groups, packs, Sigstore trusted publishing, `nono pull/run/update/pin`). Every
command in the demo script is accurate against this codebase.

---

## What's in this kit

| File | Use it for |
|------|-----------|
| [`00-run-of-show.md`](00-run-of-show.md) | Minute-by-minute agenda, segment beats, contingencies. |
| [`01-slides.md`](01-slides.md) | Presenter-ready 19-slide deck (Marp/reveal/Slidev-friendly). |
| [`02-demo-script.md`](02-demo-script.md) | ⭐ The live runbook — exact commands + narration + fallbacks. |
| [`03-preflight-checklist.md`](03-preflight-checklist.md) | T‑1week / dress-rehearsal / 30‑min setup + failure recovery. |
| [`04-speaker-notes.md`](04-speaker-notes.md) | The "why," framings, honest caveats, phrases that land. |
| [`05-qa-prep.md`](05-qa-prep.md) | Anticipated Q&A with tight, accurate answers. |
| [`06-promo-copy.md`](06-promo-copy.md) | Abstracts, email, social, Discord, calendar copy. |
| [`07-followup-resources.md`](07-followup-resources.md) | Recap email, self-serve checklist, reference card, metrics. |
| [`demo-pack/`](demo-pack/) | The complete example pack built live (`acme-corp/claude-yolo`). |

---

## The demo pack at a glance

`demo-pack/` is a **real, valid** nono pack you build during the session:

```text
demo-pack/
├── package.json                       # manifest: name, version, artifacts
├── policy.json                        # the profile (extends claude-code, tightened)
├── CLAUDE.md                          # project instructions (placement: project)
├── .claude-plugin/plugin.json         # Claude Code plugin manifest
├── hooks/hooks.json                   # PostToolUseFailure + PostToolUse(Bash) hooks
├── bin/nono-hook.sh                   # injects "this is a nono boundary" context
├── bin/nono-hook-bash.sh              # same, scoped to Bash output
├── skills/nono-sandbox/SKILL.md       # teaches the agent how to behave at the boundary
└── .github/workflows/
    └── publish-claude-yolo.yml        # Sigstore trusted-publishing workflow
```

It demonstrates the three things the webinar promises to bundle — **policy +
SKILLs + hooks** — plus the publishing wiring.

---

## Suggested prep order

1. Read [`00-run-of-show.md`](00-run-of-show.md) to internalize the arc.
2. Build slides from [`01-slides.md`](01-slides.md).
3. Rehearse [`02-demo-script.md`](02-demo-script.md) end-to-end and **record it**.
4. Work [`03-preflight-checklist.md`](03-preflight-checklist.md) the day before.
5. Skim [`04-speaker-notes.md`](04-speaker-notes.md) + [`05-qa-prep.md`](05-qa-prep.md) the morning of.
6. Queue [`06-promo-copy.md`](06-promo-copy.md) ahead of time; send
   [`07-followup-resources.md`](07-followup-resources.md) within 24h after.

---

## Source-of-truth docs (for fact-checking)

- Profiles & Groups — `docs/cli/features/profiles-groups.mdx`
- Profile Authoring — `docs/cli/features/profile-authoring.mdx`
- Publishing Packs — `docs/cli/features/package-publishing.mdx`
- Managing Packs — `docs/cli/features/managing-packs.mdx`
- Sandboxing Claude Code — `docs/cli/clients/claude-code.mdx`

> Naming note: `acme-corp/claude-yolo` is a **fictional** example org/pack for the
> demo. Swap in your own GitHub org/namespace when publishing for real. The
> official Claude Code base pack referenced by `extends` is `always-further/claude`.
