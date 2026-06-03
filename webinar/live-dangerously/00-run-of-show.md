# Run of Show — "Live Dangerously (with skip permissions)"

**Format:** 60-minute live webinar (50 min content + 10 min Q&A)
**Host:** Luke Hinds (Always Further)
**Theme:** Build, publish, and share your own custom nono sandbox package for your favorite coding agent — then run that agent with `--dangerously-skip-permissions` *safely*, because the kernel is the real boundary.

---

## Timing grid

| Time | Segment | Mode | Goal |
|------|---------|------|------|
| 0:00–0:04 | **Cold open + the hook** | Slides | Frame the title. Show the meme: Claude Code's `dangerouslyDisableSandbox` escape hatch. "What if skip-permissions was actually safe?" |
| 0:04–0:09 | **The problem** | Slides | Why agent permission prompts are both annoying *and* not a real security boundary. The two bad options today: full access vs. a whole VM. |
| 0:09–0:16 | **nono mental model** | Slides + 1 terminal | Capabilities → groups → profiles → kernel enforcement. The library-vs-CLI boundary. One live `nono run --profile claude-code -- claude`. |
| 0:16–0:21 | **What's in a package** | Slides | Anatomy of a pack: profile + SKILLs + hooks + instructions, signed and versioned. The `package.json` manifest. |
| 0:21–0:40 | **LIVE BUILD** ⭐ | Terminal | Build `acme-corp/claude-yolo` from scratch: scaffold profile → tighten policy → add SKILL + hooks → validate → dry-run → `claude --dangerously-skip-permissions` inside it. |
| 0:40–0:48 | **Publish & share** | Slides + Terminal | Trusted publishing via GitHub Actions + Sigstore. Create pack, register publisher, tag, `nono pull`. Provenance chain. |
| 0:48–0:50 | **Recap + CTA** | Slides | Five-command lifecycle. Where to get the demo pack. Community registry invite. |
| 0:50–1:00 | **Q&A** | Live | See `05-qa-prep.md`. |

---

## Segment-by-segment beats

### 1. Cold open (0:00–0:04)
- Open on the title slide. Acknowledge the community ask ("you asked, we're making it happen").
- Show the screenshot: Claude Code retrying a blocked command with `dangerouslyDisableSandbox` after approval (asset: `docs/assets/claude-code-overrides-the-sandbox-without-permission.webp`).
- Land the thesis: *permission prompts are UX, not a boundary. We're going to make a boundary you can trust — and then turn the prompts off on purpose.*

### 2. The problem (0:04–0:09)
- The agent-sandboxing gap: "run on my machine with full access to my keys" vs. "seal it in a guest OS."
- Permission fatigue → people hit "allow all" / `--dangerously-skip-permissions` anyway.
- Set up the promise: a per-workflow policy, kernel-enforced, that you can *share* so the whole team inherits the safe default.

### 3. nono mental model (0:09–0:16)
- Three concepts, bottom-up: **capabilities** (what the library applies) → **groups** (reusable rule bundles) → **profiles** (named capability sets that compose via `extends`).
- Kernel enforcement: Landlock (Linux) / Seatbelt (macOS). No escape hatch once applied.
- Library is policy-free; CLI + profiles + packs carry the policy.
- **Live:** `nono run --profile claude-code -- claude` — show the capability banner, then exit.

### 4. What's in a package (0:16–0:21)
- A pack = a signed bundle of artifacts: `profile`, `plugin` (skills/hooks), `instruction`, `groups`, `trust_policy`, `script`.
- Walk the `package.json` manifest (slide). Emphasize: the registry just stores files; `package.json::artifacts[]` drives local install behavior.
- Mention wiring: on `nono pull`, nono synthesizes the Claude Code marketplace/plugin entries automatically.

### 5. LIVE BUILD (0:21–0:40) — the core
Follow `02-demo-script.md` exactly. High-level arc:
1. `nono profile init claude-yolo --extends claude-code --full` → scaffold.
2. Edit policy: network allowlist + proxy-injected Anthropic key + docker deny.
3. `nono profile validate` → `nono profile show` → `nono profile diff claude-code claude-yolo`.
4. Add the `nono-sandbox` SKILL + diagnostics hooks; show `package.json`.
5. `nono run --profile ./policy.json --dry-run -- claude`.
6. **Money shot:** `nono run --profile ./policy.json -- claude --dangerously-skip-permissions`, trigger a denial, show the hook teaching Claude that nono is the boundary, run `nono why`.

### 6. Publish & share (0:40–0:48)
- Producer side: create pack in registry, register trusted publisher (repo + workflow + ref pattern), add the inlined GitHub Actions workflow, bump `version`, push `claude-yolo-v0.1.0`.
- Trust handshake: GitHub OIDC → registry authorizes the exact identity → Sigstore bundle → client verifies locally on pull.
- Consumer side: `nono pull acme-corp/claude-yolo --init`, then `nono outdated` / `nono update` / `nono pin`.
- Provenance: signer identity pinned in the lockfile; straight chain from installed artifact → repo → workflow → git ref.

### 7. Recap + CTA (0:48–0:50)
- The five-command lifecycle slide.
- "The demo pack is yours" — repo link.
- Invite to publish to the community registry + Discord.

---

## Backups & contingencies
- If live `claude` auth/network misbehaves, fall back to the **pre-recorded demo clip** (record during dress rehearsal — see preflight checklist).
- Keep a **pre-built pack** already pulled (`nono list --installed`) so the publish→pull loop can be shown even if the registry round-trip is slow.
- Have `nono why` output **pre-captured** as a slide in case the terminal is hard to read.
