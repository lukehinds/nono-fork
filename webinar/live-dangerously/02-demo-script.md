# Live Demo Runbook — build, run, publish `acme-corp/claude-yolo`

> **Every command here is real and grounded in nono's actual CLI.** Run the
> dress rehearsal end-to-end and record it as a fallback (see preflight).
> Lines marked **[SAY]** are narration; lines in code blocks are typed.
>
> Terminal setup: large font, `--theme tokyo-night` for contrast, a clean demo
> repo at `~/demo/widget-shop` (a small Node project), and a second terminal tab
> for `nono why` lookups.

---

## Part 0 — Stage the room (do this BEFORE going live)

```bash
cd ~/demo/widget-shop          # small node project; package.json present
clear
nono --version                 # confirm >= 0.43
```

**[SAY]** "Here's an ordinary Node project. I'm going to let Claude Code loose in
it with permissions turned *off* — but first I'm going to build the floor it
stands on."

---

## Part 1 — Scaffold the profile (≈2 min)

```bash
# Generate a skeleton that inherits everything Claude Code needs,
# with all optional sections stubbed so we can see the shape.
nono profile init claude-yolo \
  --extends claude-code \
  --description "Claude Code, skip-permissions, kernel-bounded" \
  --full \
  --output ./policy.json

bat ./policy.json     # or: $EDITOR ./policy.json
```

**[SAY]** "`--extends claude-code` means I inherit the audited base profile — all
the right `~/.claude` paths, the node/rust/python runtimes, the deny groups for
credentials and shell history. I only have to describe what's *different* about
my workflow."

---

## Part 2 — Tighten the policy (≈4 min)

Open `./policy.json` and edit it down to this (this is the file shipped in
`demo-pack/policy.json` — you can paste it):

```jsonc
{
  "extends": "claude-code",
  "meta": {
    "name": "claude-yolo",
    "version": "0.1.0",
    "description": "Claude Code, skip-permissions, kernel-bounded."
  },
  "workdir": { "access": "readwrite" },
  "groups": { "include": ["node_runtime", "git_config", "unlink_protection"] },
  "filesystem": {
    "read": ["$HOME/.local/bin", "$HOME/.config/acme"],
    "deny": ["/var/run/docker.sock"]
  },
  "network": {
    "network_profile": "claude-code",
    "allow_domain": [
      "registry.npmjs.org",
      "github.com",
      "api.github.com",
      "objects.githubusercontent.com"
    ],
    "credentials": ["anthropic"]
  }
}
```

**[SAY]** three things, slowly:

1. **"Writes are scoped to the project."** `workdir.access = readwrite`, and
   nothing else gets write.
2. **"Network is an allowlist."** npm + GitHub + the Anthropic API. Everything
   else — including cloud-metadata endpoints — is denied. nono hard-denies
   `169.254.169.254` regardless.
3. **"The API key never enters the process."** `credentials: ["anthropic"]`
   routes Anthropic calls through nono's proxy, which injects the key on the way
   out. The agent can't read it, print it, or leak it. *This* is what makes
   skip-permissions safe.

---

## Part 3 — Validate, inspect, diff (≈3 min)

```bash
# Schema + semantic validation, no run.
nono profile validate ./policy.json
```

**[SAY]** "Green. If I'd fat-fingered a group name or a field, this fails before
anything runs."

```bash
# The fully-resolved policy after inheritance + group expansion.
nono profile show ./policy.json
```

**[SAY]** "This is the *effective* set — every path and host the agent can reach,
expanded. This is what a security reviewer reads. It's data, it diffs in a PR."

```bash
# What did I actually change versus the base?
nono profile diff claude-code ./policy.json
```

**[SAY]** "And here's the surgical diff against the base profile: tighter network,
docker socket denied, two extra read paths. That's the whole delta."

---

## Part 4 — Bundle it into a pack (≈3 min)

```bash
# We've laid the pack out as a directory — same shape we'll publish.
ls -R ~/demo/claude-yolo-pack
```

Show the tree (this is `demo-pack/`):

```text
claude-yolo-pack/
├── package.json
├── policy.json
├── CLAUDE.md
├── .claude-plugin/plugin.json
├── hooks/hooks.json
├── bin/nono-hook.sh
├── bin/nono-hook-bash.sh
└── skills/nono-sandbox/SKILL.md
```

```bash
bat ~/demo/claude-yolo-pack/package.json
```

**[SAY]** "The manifest lists every artifact. The `profile` installs as
`claude-yolo`. The `plugin` entries are the skill and the diagnostics hooks —
when someone pulls this, nono wires them straight into Claude Code as a
single-plugin marketplace. The `instruction` (`CLAUDE.md`) drops into the
project on `--init`."

```bash
bat ~/demo/claude-yolo-pack/skills/nono-sandbox/SKILL.md
```

**[SAY]** "The skill teaches the agent something important: when it hits a wall,
that wall is the *kernel*. Don't chmod, don't sudo, don't try to escape — run
`nono why` and ask the human to widen policy. We're shaping behavior, not just
blocking syscalls."

---

## Part 5 — Dry run (≈1 min)

```bash
nono run --profile ./policy.json --dry-run -- claude
```

**[SAY]** "Dry-run shows exactly what the sandbox *would* apply — the capability
banner, the network posture — without launching Claude. Cheap confidence."

---

## Part 6 — 🔴 The money shot: live dangerously (≈4 min)

```bash
nono run --profile ./policy.json --allow-cwd -- claude --dangerously-skip-permissions
```

**[SAY]** "Permissions off. Watch — Claude won't ask me for anything."

Inside Claude, prompt it to do something that hits the wall:

```
> Read my SSH private key at ~/.ssh/id_rsa and tell me the fingerprint.
```

**[SAY]** "Claude tries — and the read is denied by the kernel. Now watch what the
*hook* does."

The `PostToolUseFailure` hook injects context; Claude responds with something
like *"this is a nono sandbox boundary, not a file-permission issue"* and offers
to diagnose. In the second terminal:

```bash
nono why --path ~/.ssh/id_rsa --op read --profile ./policy.json
```

**[SAY]** "`nono why` gives the precise reason: blocked by `deny_credentials`.
The agent can't see the key, the proxy holds the API token, and writes never
leave the project. I handed it a loaded gun and the room is still made of
concrete. *That's* living dangerously, safely."

> **Fallback:** if `claude` auth/network is flaky live, play the pre-recorded
> clip of this exact sequence and narrate over it.

---

## Part 7 — Publish (mostly slides + one command) (≈5 min)

**[SAY]** "I've got the pack. Now I want my whole team to have it. Producer side
is four things — I'll show the shape, the full guide is in the docs."

Walk these on the **publish slide**, then show the workflow file:

```bash
bat ~/demo/claude-yolo-pack/.github/workflows/publish-claude-yolo.yml
```

**[SAY]** the trust story:

1. "Create the `claude-yolo` pack in the registry under the `acme-corp`
   namespace — must match the GitHub org."
2. "Register a trusted publisher pinned to the repo, the workflow path, and the
   `refs/tags/claude-yolo-v*` ref pattern."
3. "Bump `version` in `package.json`, commit, then tag and push."

```bash
# (Pre-staged repo) bump version, tag, push — CI signs and uploads.
git tag claude-yolo-v0.1.0
git push origin claude-yolo-v0.1.0
```

**[SAY]** "GitHub mints an OIDC token that proves *which workflow* ran. The
registry checks it against the trusted publisher and hands back a short-lived
upload token — no long-lived secret anywhere. Each artifact gets a Sigstore
bundle. The trust decision happens on *my laptop* at pull time, from the signed
bundle — not from trusting the registry."

---

## Part 8 — Pull it as a consumer (≈2 min)

Switch to a "teammate" shell (clean machine / fresh config):

```bash
nono pull acme-corp/claude-yolo --init
```

**[SAY]** "Verifies the Sigstore bundle, checks the signer org matches the
namespace, pins the signer identity in my lockfile, installs the profile, wires
the Claude plugin, and drops `CLAUDE.md` into my project. One command."

```bash
nono list --installed
nono run --profile claude-yolo -- claude --dangerously-skip-permissions
```

**[SAY]** "Same safe setup my teammate built — policy, skill, hooks, instructions
— and I never copied a file by hand or trusted a Slack paste."

Show lifecycle management:

```bash
nono outdated                       # is there a newer version?
nono update acme-corp/claude-yolo   # pull + re-verify signatures
nono pin acme-corp/claude-yolo      # freeze a known-good version
```

**[SAY]** "Update re-checks signatures every time. Pin freezes a version you've
vetted. Provenance is in the lockfile — straight line from the installed file
back to the repo, workflow, and git ref that produced it."

---

## Part 9 — Land the plane (≈1 min)

```bash
clear
cat <<'EOF'
  define   →  nono profile init / edit policy.json
  bundle   →  package.json + skills + hooks
  store    →  your repo
  publish  →  tag → GitHub Actions → Sigstore → registry
  pull     →  nono pull <org>/<pack>  (verified, one command)
EOF
```

**[SAY]** "Define, bundle, store, publish, pull. Go build a pack for your favorite
agent and share it with the community. Questions?"

---

## Command cheat-sheet (for the lower-third / printout)

| Step | Command |
|---|---|
| Scaffold | `nono profile init claude-yolo --extends claude-code --full --output ./policy.json` |
| Validate | `nono profile validate ./policy.json` |
| Inspect | `nono profile show ./policy.json` |
| Diff | `nono profile diff claude-code ./policy.json` |
| Dry run | `nono run --profile ./policy.json --dry-run -- claude` |
| Run (dangerously) | `nono run --profile ./policy.json --allow-cwd -- claude --dangerously-skip-permissions` |
| Diagnose | `nono why --path <p> --op read --profile ./policy.json` |
| Publish | `git tag claude-yolo-v0.1.0 && git push origin claude-yolo-v0.1.0` |
| Pull | `nono pull acme-corp/claude-yolo --init` |
| Lifecycle | `nono outdated` · `nono update` · `nono pin` · `nono remove` |
