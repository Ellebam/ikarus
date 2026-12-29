# Native worker startup

[Launcher contract](launcher.md) · [Native write actions](service-actions-native.md)

## How each tool starts

| Tool | Start | Delivery proof |
|---|---|---|
| Claude Code, the default | `--remote-control=<name>` so the phone can reach it, `-n <name>` for the prompt box and `/resume` picker, a pinned `--session-id`, `--strict-mcp-config` with the selected native writers, the planet through `--append-system-prompt-file`, `--setting-sources user,project` to skip local settings, and protected settings through `--settings`. They also leave out the skills of the claude.ai account, which bots and your own sessions keep. | The kickoff as a user message in the transcript under the selected Claude store's `projects/`. The store is the account that is active in [Orca](claude-accounts.md), else your own `CLAUDE_CONFIG_DIR`, else `~/.claude`. Every start reads that selection again. |
| Codex, `--tool codex` | A standalone `--no-daemon` process with the launcher's pinned `CODEX_HOME`, at the prepared root with `project_root_markers=["AGENTS.md"]` and no fallback instruction files. Codex has no name flag, so the session name is the kickoff's first line. | The kickoff in the rollout under `$CODEX_HOME/sessions/`. The report prints a matching resume command. |
| OpenCode, `--tool opencode` | The kickoff as `--prompt`, Claude-compatibility files off, permission rules passed inline. No extra tool arguments, no trust store. `--redispatch` keeps the saved model. | `opencode session export` of the one session carrying the kickoff. See [OpenCode](opencode.md). |
| agy, `--tool agy` | `--no-server` with the kickoff as `-i`, permission rules and the workspace's trust in a pinned `0400` `.agents/agy-settings.json` passed through `--settings`, granted roots as file rules instead of added folders, and selected native writers in a `0400` `.agents/plugins/slop-service-actions/` plugin. No extra tool arguments. `--redispatch` keeps the saved model, `--abandon` stops the agy process. | agy's own store, the one conversation of the workspace carrying the kickoff. See [Antigravity CLI](agy.md). |

Codex can look in the main checkout for hooks in a linked worktree. On startup and redispatch, the launcher supplies the pinned guard and notice with their trust hashes as process settings. It checks the generated file first and refuses changed or disabled hooks. The shared store never gets an approval for command-line hooks.

The launcher checks the transcript store before opening a terminal. Claude `projects`, Codex `sessions` and agy `antigravity-cli` can each be one owned link to a private directory owned by the same user. The launcher rejects world write access. Group write access requires a private Linux group and, for a link, a target of `~/.claude/projects`. Links inside the store cannot supply evidence. A failed check leaves the launch unconfirmed.

Claude also excludes memory discovery under the workspace and granted roots through `claudeMdExcludes`. Codex has no strict MCP switch, so turn off unused user-scope servers in `~/.codex/config.toml` with `enabled = false`, and on the Claude side remove them with `claude mcp remove <name> -s user`. The launcher refuses native tail arguments that would override these controls, the working directory, session identity, tool selection, hosting or configuration sources. Repository paths must name the actual root. A symlink to that root is accepted, but a nested directory is refused before allocation.

A fresh Claude worker, proof session or dispatcher uses `--dangerously-skip-permissions` by default. An explicit ask-first selection uses auto mode. The Bash sandbox stays off. [Permissions](permissions.md) covers the role limits, [Orca bots](orca.md#bots), and the optional standing dispatcher. A manager bot gets its helper rules from its rendered bot settings. An optional standalone dispatcher keeps its full MCP surface and its delivered `autoMode.allow` for operator-requested launches and [automatic context recovery](launcher-recovery.md) ([role rules](permissions.md)). Other launch and native approval requirements remain.

## Native write startup

After the workspace is ready and before the worker opens, the launch starts each selected writer once with `--native --check`. It uses the program, the arguments and the settings that the agent tool will use, and only the variables that Codex passes on to such a server. The writer checks the features, the saved state, its own settings, its release and the workspace, and answers with its list of forms. This check form has no way to a write, reads no secret, contacts no service and asks nobody. It needs no model request.

A writer that does not start does not stop the worker. The first message to the worker and the `warnings` of the launch reply name the tool and the cause. When it does not answer within 30 seconds, they say that it may still work. The same happens for [an action without a profile](service-actions.md#declare-and-provision), which `--preflight` reports too. A redispatch checks again. A release without this check form is skipped.

The writer accepts only the real agent tool as its parent at the real start, so the check cannot show a fault in the way the agent tool starts it. Codex receives each complete delivered server definition after the accepted configuration tail, so the tail cannot widen it. Its settings do not mark the writers as required, because Codex would otherwise not open at all when one fails. Claude uses the delivered settings and the strict server file. Launch, redispatch and the printed resume command pin the complete definition of each writer.

## Rust test candidate

Run the [Rust candidate](testing-rust.md#rust-candidate) in a disposable test home.

```bash
ikarus launch "$repo" "$plot" "$name" --tool codex --preflight
ikarus launch "$repo" "$plot" "$name" --tool codex < "$kickoff"
ikarus --json workspace check --verify-only "$repo/.worktrees/$name"
```

Expect the selected worker and release, then a confirmed session and `verified: true`. For a managed issue, launch from the test bot with `--managed-by "bot:$bot" --issue-id "$issue"`. Use `ikarus slot up` for resource planets.

From the new worktree, check the [Git identity and signing settings](launcher.md#git-in-a-prepared-worktree) for this checkout.

```bash
(cd "$repo/.worktrees/$name" && git rev-parse --absolute-git-dir && ikarus doctor)
```

Look for `git:identity` and `git:signing`. Repeat in each companion worktree. A missing signing key can affect one checkout while the others still pass.

Add `--redispatch` to resume a prepared legacy workspace. Later restarts keep the pinned model and effort. When a start fails after the workspace exists, read the reported state and run its printed retry command. The command names the issue again, also when no association was saved yet. On a bare `uncertain_mutation`, inspect the terminal, claim and workspace on the executing host before another attempt.

For a Rust launch, use `ikarus claims inspect --workspace "$workspace" --issue-id "$issue"` on that host. To release an open issue after the worker stops, use `ikarus claims release` with the same arguments.
