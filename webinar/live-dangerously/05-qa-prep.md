# Q&A Prep

Anticipated questions with tight, accurate answers. Grouped by theme. Keep the
demo terminal warm for "can you show me…" asks.

---

## Security model

**Q: If I run with `--dangerously-skip-permissions`, what actually stops a malicious agent?**
A: The kernel. Landlock (Linux) / Seatbelt (macOS) enforce the profile's
filesystem and network limits below the agent process. Skip-permissions only
disables *Claude's own* prompts; it can't touch nono's boundary. Writes are
scoped to the workdir, sensitive paths are denied by `deny_credentials` et al.,
network is an allowlist, and the API key lives in the proxy — not the process.

**Q: Once the sandbox is applied, can the agent ask for more access?**
A: No. There's no escape hatch by design — `restrict_self()` / `sandbox_init()`
are irreversible and inherited by every child process. To widen, you change the
*profile* and start a new session.

**Q: Is command blocking (`dangerous_commands`) a real control?**
A: It's best-effort surface control — it matches the invoked executable name. A
process can bypass it by calling the syscall from inside an interpreter
(`os.remove()` in Python). For *hard* protection rely on the kernel-enforced deny
groups and `unlink_protection`, which can't be bypassed from userspace. We're
honest about this distinction.

**Q: What about cloud metadata endpoints / SSRF?**
A: nono hard-denies cloud metadata endpoints (e.g. `169.254.169.254`) regardless
of your allowlist. Outbound is allowlist-only through the local proxy.

**Q: How are credentials kept out of the agent?**
A: With `network.credentials: ["anthropic"]` (or `--credential`), the key stays
in the keystore; the local proxy injects it on outbound requests to the matching
upstream. The agent's environment never contains the secret. You can scope it
further with `endpoint_rules` (method + path allowlists).

---

## Profiles & policy

**Q: Do I have to write a profile from scratch?**
A: No — `extends` an audited base (`claude-code`, `default`, a dev profile) and
describe only the delta. `nono profile init --extends <base>` scaffolds it,
`nono profile diff` shows exactly what you changed.

**Q: How do I debug "why was this denied?"**
A: `nono why --path <p> --op read --profile <name>` gives the precise rule/group
responsible. The Claude Code plugin's hook even tells the agent to run it.

**Q: Linux vs macOS differences?**
A: macOS (Seatbelt) supports deny-within-allow. Linux (Landlock) is strictly
allow-list, so deny groups are exclusion filters — avoid granting a parent dir of
a deny path. Use `when` predicates for platform-specific entries; nono warns on
conflicts.

**Q: Can a profile pick which binary to run?**
A: User-authored profiles can set `binary` so `-- <cmd>` is optional. For
security, pack and built-in profiles can't set `binary` — it's ignored there.

**Q: CLI flag vs profile — who wins?**
A: CLI flags always win. Precedence is CLI > user profile > pack/preset.

---

## Packs, publishing, registry

**Q: Is there a `nono publish` command?**
A: Publishing is a **CI flow**, not a local command — you push a tag and a GitHub
Actions workflow signs and uploads via the `agent-sign` action. That's
deliberate: it ties every release to an attestable GitHub identity rather than a
local secret. Consumption is the one-liner: `nono pull <org>/<pack>`.

**Q: What stops someone publishing a malicious pack under my namespace?**
A: Namespace binding + trusted publishing. The pack namespace must match the
GitHub org, and a trusted-publisher entry pins the exact repo, workflow path, and
ref pattern. GitHub OIDC attests who ran it; the registry rejects identities that
don't match. The client then verifies the Sigstore bundle locally and pins the
signer.

**Q: What if the registry itself is compromised?**
A: The registry delivers bytes; it doesn't make the trust decision. `nono pull`
verifies the Sigstore bundle and checks the signer org against the namespace on
*your* machine. A tampered artifact fails verification.

**Q: Can I run my own / an enterprise registry?**
A: Yes. Every pack command takes `--registry <url>`, or set `NONO_REGISTRY`. Great
for internal-only team packs.

**Q: How do versions and updates work?**
A: `version` in `package.json` is canonical (not the tag). `nono outdated` shows
drift, `nono update` re-verifies signatures and replaces artifacts, `nono pin`
freezes a vetted version. Signer-identity changes prompt before applying.

**Q: How do I uninstall cleanly?**
A: `nono remove <org>/<pack>` reverses all wiring (marketplace entries, symlinks,
`settings.json` toggles, hooks) and cleans the lockfile. Claude's view of the
world returns to pre-install.

---

## Practical / adoption

**Q: Does this work with agents other than Claude Code?**
A: Yes — the registry has packs for Codex, OpenCode, OpenClaw, and more, and the
sandbox primitive is agent-agnostic. The packaging/wiring is per-agent; the
policy model is shared.

**Q: Windows?**
A: macOS, Linux, and WSL2 today; native Windows is in planning.

**Q: Overhead?**
A: Kernel mediation is cheap. `nono wrap` execs with no parent process for minimal
overhead. The proxy adds a hop only for credentialed/filtered hosts.

**Q: Can I use this in CI?**
A: Yes — it runs locally, in CI, in containers/K8s, and on VMs/microVMs. Set
`NONO_AUTO_MIGRATE=1` to auto-accept pack installs non-interactively.

**Q: Where do I start tomorrow?**
A: `nono run --profile claude-code -- claude`. Then `nono profile init my-agent
--extends claude-code`, tweak, and you've got your own. Bundle it into a pack when
you're ready to share.

---

## If you don't know an answer

Say so, and route it: "Great question — drop it in Discord
(discord.gg/pPcjYzGvbS) and we'll get you a precise answer," or "check
`nono profile guide` / docs.nono.sh." Don't guess on security specifics.
