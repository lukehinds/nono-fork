# Follow-up & Resources

Send within 24 hours while attention is warm.

---

## Recap email

**Subject:** Your sandbox pack starter kit (recording + demo pack inside)

Thanks for joining **Live Dangerously (with skip permissions)**! As promised,
here's everything to build and share your own agent sandbox pack.

**▶️ Recording:** {recording_link}

**📦 The demo pack** (`acme-corp/claude-yolo`) — clone it, rename it, make it
yours: {repo_link}/tree/main/webinar/live-dangerously/demo-pack

**🚀 Try it in five commands:**
```bash
nono profile init my-agent --extends claude-code   # 1. scaffold
$EDITOR ~/.config/nono/profiles/my-agent.json      # 2. write policy
nono profile validate ~/.config/nono/profiles/my-agent.json   # 3. validate
git tag my-agent-v0.1.0 && git push --tags         # 4. publish (CI signs)
nono pull <your-org>/my-agent --init               # 5. share & run
```

**📚 Docs we referenced:**
- Profiles & Groups — https://docs.nono.sh/cli/features/profiles-groups
- Profile Authoring — https://docs.nono.sh/cli/features/profile-authoring
- Publishing Packs — https://docs.nono.sh/cli/features/package-publishing
- Managing Packs — https://docs.nono.sh/cli/features/managing-packs
- Sandboxing Claude Code — https://docs.nono.sh/cli/clients/claude-code
- Supply-chain trust — https://docs.nono.sh/cli/features/trust

**💬 Share what you build** in Discord — we're collecting community packs:
https://discord.gg/pPcjYzGvbS

Questions? Just reply. Happy (safe) dangerous living,
Luke & the Always Further team

---

## "Build your first pack" — self-serve checklist (link from recap)

1. **Pick an agent and a workflow.** e.g. "Claude Code for our frontend repo."
2. **Scaffold from a base:** `nono profile init <name> --extends claude-code --full`.
3. **Tighten the policy:**
   - `workdir.access` → scope writes to the project.
   - `network.allow_domain` → allowlist only the hosts you need.
   - `network.credentials` → push API keys into the proxy.
   - `filesystem.deny` → block anything sensitive the base would allow.
4. **Validate & inspect:** `nono profile validate`, `nono profile show`, `nono profile diff`.
5. **Add team ergonomics:** a `nono-sandbox` SKILL + `PostToolUseFailure` hook so
   the agent self-diagnoses denials. (Copy from the demo pack.)
6. **Write `package.json`** listing every artifact.
7. **Set up trusted publishing:** create the pack in the registry, register a
   trusted publisher pinned to your repo + workflow + `refs/tags/<name>-v*`.
8. **Publish:** bump `version`, commit, push a tag. Watch CI sign + upload.
9. **Verify the consumer path:** `nono pull <org>/<name>` on a clean machine.
10. **Share it** in Discord and with your team.

---

## Quick reference card (attach as PDF/image)

| Task | Command |
|---|---|
| Run an agent in a known profile | `nono run --profile claude-code -- claude` |
| Scaffold a profile | `nono profile init <name> --extends <base>` |
| Validate / inspect / diff | `nono profile validate · show · diff` |
| List groups | `nono profile groups` |
| Authoring guide (for LLMs) | `nono profile guide` |
| Why was this denied? | `nono why --path <p> --op read` |
| Dry run | `nono run --profile <p> --dry-run -- <cmd>` |
| Install a pack | `nono pull <org>/<pack> --init` |
| Update / outdated / pin | `nono update · outdated · pin` |
| Remove a pack | `nono remove <org>/<pack>` |
| Search the registry | `nono search <query>` |

---

## Metrics to capture post-event

- [ ] Registrations vs. live attendees vs. recording views
- [ ] Q&A questions logged (feed the best into FAQ/docs)
- [ ] New `nono pull`s of the demo pack (if instrumented)
- [ ] Discord joins + community packs published in the following 2 weeks
- [ ] Doc page traffic to the four linked guides
