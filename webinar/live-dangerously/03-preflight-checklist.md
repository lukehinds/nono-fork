# Pre-flight Checklist

Work through this in three passes: **T‑minus 1 week**, **dress rehearsal (T‑1 day)**,
and **30 minutes before going live**.

---

## T‑minus 1 week — environment & assets

- [ ] **nono installed** and current (`nono --version` ≥ 0.43). `brew install nono` / `brew upgrade nono`.
- [ ] **Claude Code installed** and logged in on the demo machine (`claude` runs standalone).
- [ ] **Anthropic API key in the keystore**, not an env var, so the proxy-injection story is true:
  - macOS: `security add-generic-password -s "nono" -a "anthropic_api_key" -w`
  - Linux: `secret-tool store --label="nono: anthropic_api_key" service nono username anthropic_api_key`
- [ ] **Demo repo prepared:** `~/demo/widget-shop`, a small Node project with a `package.json` and a couple of source files. Nothing sensitive in it.
- [ ] **Plant a "secret" to deny:** ensure `~/.ssh/id_rsa` exists (or use a throwaway key) so the denial demo is real. Confirm `deny_credentials` blocks it.
- [ ] **Pack directory staged:** copy `demo-pack/` to `~/demo/claude-yolo-pack/` and `chmod +x bin/*.sh`.
- [ ] **Registry access (if doing the real publish):**
  - [ ] `claude-yolo` pack created in the registry under your namespace.
  - [ ] Trusted publisher registered (repo + `.github/workflows/publish-claude-yolo.yml` + `refs/tags/claude-yolo-v*`).
  - [ ] Publishing repo has `agent-sign@<pinned-sha>` reference resolved to a real SHA.
- [ ] **Decide publish mode:** live registry round-trip *or* narrate over the workflow file + show a pre-published pack. (Recommended: pre-publish once, then `nono pull` live.)
- [ ] **Slides built** from `01-slides.md`; embed `claude-code-overrides-the-sandbox-without-permission.webp`.

---

## Dress rehearsal — T‑1 day

- [ ] **Run `02-demo-script.md` end-to-end**, out loud, timed. Target ≤ 19 min for the live build segment.
- [ ] **Record the full demo** as a screen capture → this is your fallback if anything is flaky live.
- [ ] **Record the money shot separately** (Part 6) at high quality — it's the most likely thing to misbehave live (auth/network).
- [ ] **Pre-capture `nono why` output** as a slide/image in case the terminal is hard to read.
- [ ] **Verify the hook fires:** trigger the SSH-key denial and confirm the `PostToolUseFailure` hook injects the "this is a nono boundary" context into Claude.
- [ ] **Confirm `--dry-run`** prints a clean capability banner.
- [ ] **Confirm `nono pull` on a clean profile dir** verifies and installs (test signer-pinning by re-pulling).
- [ ] **Test screen-share legibility:** font size, theme (`tokyo-night` or `minimal`), terminal width ≥ 100 cols.

---

## 30 minutes before — go-live

- [ ] Close Slack/Mail/anything that throws notifications.
- [ ] **Two terminal tabs ready:** (1) main demo in `~/demo/widget-shop`, (2) `nono why` scratch tab.
- [ ] `clear` both. History clean (no embarrassing prior commands on screen).
- [ ] **Network sanity:** `nono run --profile ./policy.json --dry-run -- claude` succeeds.
- [ ] **Auth sanity:** quick `claude` smoke test (then exit) so you know login is warm.
- [ ] Fallback recordings open in a hidden tab, ready to play.
- [ ] `05-qa-prep.md` open on a second screen.
- [ ] Demo pack repo link + Discord link in the chat, ready to paste.
- [ ] Water. Breathe. The floor is concrete. 🙂

---

## Known failure modes & instant recovery

| Symptom | Recovery |
|---|---|
| `claude` won't auth / network hiccup live | Play the **pre-recorded money-shot clip**, narrate over it. |
| Registry round-trip slow on `nono pull` | Use the **pre-pulled** pack (`nono list --installed`) and show lifecycle commands instead. |
| Hook doesn't fire (plugin not wired) | Show `bin/nono-hook.sh` source + `nono why` directly; explain what the hook *would* inject. |
| Terminal output unreadable on stream | Switch to the **pre-captured `nono why` slide**. |
| Profile validate errors live | You edited the wrong file — `nono profile validate ./policy.json` points at the line. Keep the known-good `demo-pack/policy.json` open to paste. |
