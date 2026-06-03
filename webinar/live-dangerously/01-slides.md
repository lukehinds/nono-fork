# Slide Deck — "Live Dangerously (with skip permissions)"

> Presenter-ready outline. One `---` per slide. Speaker cue in _italics_ under each.
> Render with Marp / reveal.js / Slidev, or paste into your deck tool of choice.
> Assets referenced live in `../../docs/assets/`.

---

## Slide 1 — Title

# Live Dangerously
### …with skip permissions

**Build your own custom sandbox package for your favorite coding agent**

nono • Always Further • Friday webinar

_Cue: "You asked for it, so here we are. By the end of this hour you'll build, sign, and share a sandbox package — and run Claude Code with `--dangerously-skip-permissions` without losing sleep."_

---

## Slide 2 — The meme that started it

![Claude overrides the sandbox](../../docs/assets/claude-code-overrides-the-sandbox-without-permission.webp)

> Claude Code's sandbox has an **intentional escape hatch**:
> a blocked command can be retried with `dangerouslyDisableSandbox` after approval.

_Cue: Permission prompts are UX. They are not a boundary. Anyone who's clicked "allow" 40 times in a session knows where this ends._

---

## Slide 3 — The gap

**Two bad options for running an agent:**

| | Access | Pain |
|---|---|---|
| Run it directly | 🔓 your keys, your whole disk, your network | One bad tool call away from disaster |
| Seal it in a VM/guest OS | 🔒 isolated | Slow, awkward, not your real dev env |

**nono lives in between:** real dev environment, host resources modeled as **explicit capabilities**.

_Cue: We want the agent in our actual repo, with our actual tools — but only touching what we said it could._

---

## Slide 4 — The thesis

## If the boundary is real,
## you can stop pretending the prompts are.

Make a **kernel-enforced** policy → then turn the prompts **off on purpose**.

`nono run --profile claude-yolo -- claude --dangerously-skip-permissions`

_Cue: This is the whole talk. Let's earn that command line._

---

## Slide 5 — nono in one sentence

> **nono** is a capability-based, policy-governed runtime for AI agents.
> A *profile* states what the agent may touch; nono applies it; the **kernel** enforces it.

- **Landlock** (Linux) + **Seatbelt** (macOS)
- **Irreversible** once applied — inherited by every child process
- **No escape hatch**

_Cue: Same primitive Docker/containers wish they had at the file granularity._

---

## Slide 6 — Three concepts, bottom-up

```
capabilities   →   groups        →   profiles
(library:        (reusable rule     (named, composable
 allow_read,      bundles:           capability sets;
 allow_write,     deny_credentials,  compose via `extends`)
 network…)        node_runtime…)
```

- **Library is policy-free.** It applies only what you put in the `CapabilitySet`.
- **CLI + profiles + packs carry the policy.** All of it composable & overridable.

_Cue: This separation is why the same core can be locked down for CI and opened up for dev — policy is data, not code._

---

## Slide 7 — Groups: the building blocks

32+ built-in groups, e.g.:

- **Deny:** `deny_credentials`, `deny_shell_history`, `deny_browser_data_*`
- **Runtime:** `node_runtime`, `python_runtime`, `rust_runtime`, `go_runtime`
- **System:** `system_read_*`, `user_caches_*`
- **Protection:** `unlink_protection`, `dangerous_commands`

```jsonc
"groups": { "include": ["node_runtime", "git_config"], "exclude": ["dangerous_commands"] }
```

_Cue: `nono profile groups` lists them all. You compose, you don't hand-roll paths._

---

## Slide 8 — Profiles compose

```
((default groups + profile.include) − profile.exclude)
  + filesystem.{allow,read,write}
  − (deny groups + filesystem.deny)
  + bypass_protection
  + CLI flags          ← always win
```

```jsonc
{ "extends": "claude-code", "meta": { "name": "claude-yolo" }, … }
```

_Cue: You almost never start from scratch. You `extend` an audited base and surgically tweak._

---

## Slide 9 — What is a *pack*?

A **pack** is a **signed bundle of artifacts**, distributed via the registry:

| Artifact | Example |
|---|---|
| `profile` | the sandbox policy (`policy.json`) |
| `plugin` | SKILLs + hooks (`SKILL.md`, `hooks.json`, `bin/*.sh`) |
| `instruction` | `CLAUDE.md` context |
| `groups` / `trust_policy` / `script` | shared rules, trust, helpers |

Verified with **Sigstore** at install time. Versioned. Pinnable.

_Cue: This is "your favorite policy + skills + hooks, in your repo, shareable with one command."_

---

## Slide 10 — `package.json`

```json
{
  "schema_version": 1,
  "name": "claude-yolo",
  "version": "0.1.0",
  "platforms": ["macos", "linux"],
  "min_nono_version": "0.43.0",
  "artifacts": [
    { "type": "profile", "path": "policy.json", "install_as": "claude-yolo" },
    { "type": "plugin",  "path": "skills/nono-sandbox/SKILL.md" },
    { "type": "plugin",  "path": "hooks/hooks.json" },
    { "type": "instruction", "path": "CLAUDE.md", "placement": "project" }
  ]
}
```

_Cue: The registry just stores files. THIS manifest drives what install does. Version is canonical — not the git tag._

---

## Slide 11 — 🔴 LIVE: build `acme-corp/claude-yolo`

We'll go to the terminal and:

1. **Scaffold** — `nono profile init claude-yolo --extends claude-code --full`
2. **Tighten** — network allowlist + proxy-injected key + docker deny
3. **Validate / show / diff**
4. **Bundle** — SKILL + hooks into a pack
5. **Dry-run**, then run `claude --dangerously-skip-permissions`

_Cue: Switch to terminal. Follow the demo script. Narrate the "why" at each step._

---

## Slide 12 — The money shot (recap of the demo)

```bash
nono run --profile claude-yolo -- claude --dangerously-skip-permissions
```

- Claude blasts ahead, no prompts.
- It tries to read `~/.ssh/id_rsa` → **kernel denies it**.
- The bundled **hook** tells Claude: *"this is a nono boundary, run `nono why`, don't try to escape."*

_Cue: This is the payoff. Skip-permissions is safe because the floor is concrete, not carpet._

---

## Slide 13 — Why the key is safe

```jsonc
"network": {
  "network_profile": "claude-code",
  "allow_domain": ["registry.npmjs.org", "github.com", "api.github.com"],
  "credentials": ["anthropic"]      // injected by the proxy, never in the process
}
```

- API key **never enters** the sandbox env.
- Outbound limited to an **allowlist**; cloud-metadata IPs hard-denied.

_Cue: Even a fully compromised agent has nothing to exfiltrate and nowhere to send it._

---

## Slide 14 — Now share it: trusted publishing

```
GitHub Actions (OIDC)  →  registry authorizes exact identity  →  Sigstore bundle
        │                                                              │
        └────────── you tag claude-yolo-v0.1.0 ────────────┐          │
                                                            ▼          ▼
                                              nono pull verifies the bundle locally
```

- No long-lived secrets. GitHub attests *who* ran the workflow.
- Publisher pinned to **repo + workflow path + ref pattern**.

_Cue: This is the Sigstore model — the same trust backbone PyPI, npm, and Maven use._

---

## Slide 15 — The publish workflow (inlined)

```yaml
on: { push: { tags: ["claude-yolo-v*"] } }
permissions: { contents: read, id-token: write }
jobs:
  publish:
    steps:
      - uses: actions/checkout@v4
      - uses: always-further/agent-sign@<pinned-sha>
        with:
          package-name: claude-yolo
          package-namespace: acme-corp
          package-version: ${{ steps.version.outputs.version }}
          files: ${{ steps.files.outputs.files }}
```

_Cue: Inlined per-pack so the OIDC identity is exactly this file. Defence in depth, ~30 lines of YAML._

---

## Slide 16 — Consumer side: one command

```bash
nono pull acme-corp/claude-yolo --init        # verified + signed
nono run  --profile claude-yolo -- claude --dangerously-skip-permissions

nono outdated      # who's behind?
nono update        # pull latest, re-verify signatures
nono pin   acme-corp/claude-yolo   # freeze a known-good version
```

_Cue: Your teammate types two lines and inherits your entire safe setup — policy, skills, hooks, instructions._

---

## Slide 17 — The whole lifecycle

```bash
nono profile init claude-yolo --extends claude-code   # 1. scaffold
$EDITOR policy.json                                    # 2. write policy
nono profile validate ./policy.json                    # 3. validate
git tag claude-yolo-v0.1.0 && git push --tags          # 4. publish (CI signs)
nono pull acme-corp/claude-yolo --init                 # 5. share & run
```

**Define → bundle → store in your repo → publish → pull.**

_Cue: Five commands. That's the talk._

---

## Slide 18 — Take it home

- 📦 **Demo pack:** `webinar/live-dangerously/demo-pack/` in the repo
- 📚 **Docs:** https://docs.nono.sh
- 🗂 **Registry:** https://registry.nono.sh
- 💬 **Discord:** https://discord.gg/pPcjYzGvbS — share your pack!

**Publish a pack for your favorite agent and tag us.**

_Cue: The community registry is only as good as what we put in it. Go build one._

---

## Slide 19 — Q&A

# Questions?

`nono why` • `nono profile guide` • Discord • docs.nono.sh

_Cue: Pull up `05-qa-prep.md`. Have the demo terminal still live for "can you show…" asks._
