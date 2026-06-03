# Speaker Notes & Talking Points

Use these to narrate the "why" with confidence. Grouped by theme, not by slide —
pull the right framing in wherever the conversation goes.

---

## The core narrative (memorize this)

> Permission prompts are **user experience**, not a **security boundary**.
> The moment a human is clicking "allow" forty times a session, the prompt has
> failed as a control — people just hit "allow all" or `--dangerously-skip-permissions`.
> nono flips it: make the boundary **real and kernel-enforced**, then you can
> turn the prompts off *on purpose*, because the floor is concrete.

Everything in the talk ladders up to that sentence.

---

## Why "skip permissions" is the hook (not just clickbait)

- It's the community's own meme — Claude Code's documented `dangerouslyDisableSandbox`
  escape hatch means its sandbox can be retried-around after approval.
- The provocation lands because everyone has felt prompt fatigue.
- The reveal: with nono underneath, skip-permissions is the *safe* default, not
  the reckless one. The danger was never the agent moving fast; it was moving
  fast over a boundary that wasn't there.

**If challenged ("isn't skip-permissions irresponsible?"):** Yes — *without a real
sandbox.* That's the point. We're not removing a boundary, we're replacing a soft
one (prompts) with a hard one (the kernel). You should still keep network on an
allowlist and credentials in the proxy — which we do.

---

## The mental model — explain it like this

- **Capabilities** are the atoms: "read this dir," "connect to this host." The
  *library* only ever applies what you explicitly add. It has **zero built-in
  policy** — that's a deliberate design decision.
- **Groups** are reusable bundles of rules: `deny_credentials`, `node_runtime`,
  `dangerous_commands`. You compose them; you don't hand-roll paths.
- **Profiles** are named capability sets that **compose via `extends`**. You start
  from an audited base (`claude-code`) and describe only the delta.
- **The CLI, profiles, and packs carry the policy.** The kernel enforces it.

Analogy that lands: *"Groups are like base Docker images; profiles are your
Dockerfile `FROM` + a few lines; the kernel is the runtime that actually enforces
it. Except here the granularity is individual files and hosts."*

---

## Why kernel enforcement matters (the "no escape hatch" point)

- Landlock (Linux) and Seatbelt (macOS) apply restrictions that are **irreversible**
  for the process and **inherited by every child**.
- Once `Sandbox::apply()` runs, there is **no API to widen** — by design. A
  compromised agent can't ask for more.
- Contrast with app-level prompts: those live *inside* the process that you don't
  trust. nono's boundary lives *below* it.

**Footgun honesty (build trust by being precise):** command blocking
(`dangerous_commands`) is best-effort surface control — a process can call the
syscall directly from Python/Node. So we rely on the **kernel-enforced deny
groups and `unlink_protection`** for hard protection, and treat command blocking
as a guardrail, not a wall. Say this out loud; it earns credibility.

---

## The package story — why bundling matters

- A policy alone isn't enough for a *team*. You also want:
  - the **skill** that teaches the agent how to behave at the boundary,
  - the **hooks** that turn a cryptic EPERM into "this is nono, run `nono why`,"
  - the **instructions** (`CLAUDE.md`) that set project context.
- A **pack** ships all of that as one signed, versioned unit. One `nono pull` and
  your teammate has the *whole* setup — not just a JSON file they have to wire up.
- **The registry stores files; `package.json` drives behavior.** Repeat this —
  it's the mental unlock for "how does install know what to do."

---

## The trust story — lean on the Sigstore pedigree

- nono is from the creator of **Sigstore** — the signing standard behind PyPI,
  npm, Homebrew, Maven Central. This isn't a homegrown signing scheme.
- **Trusted publishing** = no long-lived secrets. GitHub's OIDC token attests
  *which workflow* ran; the registry authorizes that exact identity; the client
  verifies the Sigstore bundle **locally** at pull time.
- The registry is part of the *distribution* path but **not** the *trust* decision.
  Even a compromised registry can't make you install something whose bundle
  doesn't verify against the pinned publisher.
- **Provenance** is recorded in the local lockfile: signer identity, repo,
  workflow, git ref, Rekor log index. Straight line from installed file → source.

---

## Anticipated skepticism & honest answers

- **"Is this a VM/container replacement?"** No — it's *in between*. The agent runs
  in your real dev env with your real tools; nono scopes what it can touch. Use it
  *with* containers if you want defence in depth.
- **"Performance?"** Landlock/Seatbelt are kernel features; overhead is negligible
  for filesystem/network mediation. `nono wrap` even removes the parent process for
  minimal overhead. Proxy adds a hop for *credentialed* hosts only.
- **"Windows?"** macOS, Linux, and WSL2 today. Native Windows is in planning.
- **"What if the policy is wrong / too tight?"** That's the `nono why` + hook loop:
  the agent surfaces the exact denial, you widen the policy in one place, bump the
  version, everyone gets the fix on `nono update`. Policy is *iterated*, in git.

---

## Phrases that land (steal these)

- "Permission prompts are carpet. We're pouring concrete."
- "The library has no opinions. The policy is data, and data diffs in a PR."
- "I handed the agent a loaded gun and the room is still made of concrete."
- "The registry delivers the bytes; your laptop makes the trust decision."
- "Your teammate types two lines and inherits your entire safe setup."
- "We're not removing a boundary — we're replacing a soft one with a hard one."

---

## Tone & pacing reminders

- The title is playful; the security content is **rigorous**. Hold both. Be the
  person who can joke about "living dangerously" *because* they did the homework.
- During the live build, **narrate the why before the what** — say what you're
  about to prove, then type.
- When something denies, **slow down**. The denial *is* the product. Don't rush
  past it.
- Leave generous room in Q&A for "can you show…" — keep the demo terminal warm.
