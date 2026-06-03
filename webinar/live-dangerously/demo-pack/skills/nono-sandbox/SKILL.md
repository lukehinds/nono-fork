---
name: nono-sandbox
description: >-
  Use when a tool call fails with "permission denied" / "operation not
  permitted" / EACCES / EPERM, or when the user mentions nono, sandbox
  boundaries, or skip-permissions. Explains that this session runs inside a
  kernel-enforced nono sandbox and how to diagnose and widen policy correctly.
---

# Working inside a nono sandbox

This Claude Code session is running inside **nono**, a capability-based
sandbox. Filesystem and network access are enforced by the **kernel**
(Landlock on Linux, Seatbelt on macOS), not by Claude Code's own permission
prompts. The session was launched with the `claude-yolo` profile, which is
why `--dangerously-skip-permissions` is safe here: nono is the real boundary.

## What this means for you

- **There is no escape hatch.** Once nono applies the sandbox, permissions
  cannot be widened from inside the process. Do not try `chmod`, `sudo`, or
  Claude Code's `dangerouslyDisableSandbox` — they cannot defeat the kernel
  policy and will only waste turns.
- A "permission denied" failure is usually a **policy boundary**, not a bug in
  the user's code or a broken file mode.

## When a tool call is denied

1. **Diagnose, don't guess.** Run:
   ```bash
   nono why --path <blocked-path> --op read     # or --op write
   ```
   This tells you exactly why the path is allowed or denied and which rule or
   group is responsible.

2. **Show your current allowances** when useful:
   ```bash
   nono why --json
   ```

3. **Offer the user two clear options:**

   - **A — Quick (this session):** restart with the extra path allowed.
     ```bash
     nono run --profile claude-yolo --allow <path> -- claude
     ```

   - **B — Persistent (the right fix):** add the path to the team policy.
     Run `nono profile guide` for the schema, then add the path to the
     `claude-yolo` pack's `policy.json` (under `filesystem.read`,
     `filesystem.allow`, or `filesystem.write`), bump `version`, and
     re-publish. Everyone on the team gets the fix on their next `nono update`.

## Network denials

The `claude-yolo` policy allows only an allowlist of hosts
(npm, GitHub, the Anthropic API via a credential-injecting proxy). If an
outbound request is blocked, the host is simply not on the allowlist. Don't
retry blindly — tell the user which host was blocked and suggest adding it to
the policy's `network.allow_domain` if it's legitimate.

## Credentials

The Anthropic API key is **never** present in this process's environment. The
nono proxy injects it on outbound requests. Do not attempt to read, print, or
exfiltrate API keys — there are none to find here, by design.
