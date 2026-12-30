# Architecture

## The package

The workspace builds `ikarus` and its alias `slop`. The [binary](../crates/slop/src/main.rs) collects module declarations, selects the command and passes it to the owning crate. See [Contributing](../CONTRIBUTING.md#build) to build it.

| Responsibility | Crate |
|---|---|
| Shared types, state, bounded processes and paths | [slop-core](../crates/slop-core) |
| Agent policy and native command guards | [slop-policy](../crates/slop-policy) |
| Rendering, checks, installation and rollback | [slop-setup](../crates/slop-setup) |
| Launch, workspaces, planets, slots, claims and recovery | [slop-session](../crates/slop-session) |
| Proof, review and delivery | [slop-spine](../crates/slop-spine) |
| Approval and service actions | [slop-secrets](../crates/slop-secrets) |
| Note history and synchronization | [slop-cellar](../crates/slop-cellar) |
| Transcript reading and timing | [slop-transcripts](../crates/slop-transcripts) |
| Board, collector and receiver | [slop-serve](../crates/slop-serve) |
| Browser and CI integrations | [slop-tools](../crates/slop-tools) |
| [Password keeper](keyward.md), a separate macOS program with a small library for its plugins, that no other crate uses | [keyward](../crates/keyward), [keyward-plugin](../crates/keyward-plugin), [keyward-ssh](../crates/keyward-ssh), [keyward-web](../crates/keyward-web) |

## The way of one task

One task passes through these steps from your first message to the merge. The crate in the last column holds the code of the step.

| Step | What happens | Owner |
|---|---|---|
| 1. Message | You write to a bot in Orca. The bot is an agent session that follows its [written instructions](../assets/home/orca/bots). It writes the order for the worker and checks its form with `ikarus kickoff check`. | The bot, with [slop-session](../crates/slop-session/src/kickoff) for the check |
| 2. Rules | `ikarus launch` builds the project rules and skills from `assets/` and your planet files. The permission rules for each agent tool come from one list. | [slop-setup](../crates/slop-setup/src/render) for the rules, [slop-policy](../crates/slop-policy/src/render) for the permissions |
| 3. Start | The same command makes a branch with its own Git worktree, puts the rules there and starts the worker in Orca. It looks for the order in the session record of the worker, marks the GitHub issue as taken when you named one, and only then reports success. | [slop-session](../crates/slop-session/src/launch) |
| 4. Work | The worker changes the files. Its tool applies the permission rules as far as it can. In Codex and Antigravity a guard of Ikarus also checks commands before they run. [Permissions](permissions.md) names the limits. | [slop-policy](../crates/slop-policy/src/hooks) |
| 5. Questions | The worker posts an open question on the decision board and picks up your answer. The board is optional. | [slop-session](../crates/slop-session/src/board) for the worker, [slop-serve](../crates/slop-serve/src/board) for the board |
| 6. Proof | `ikarus candidate freeze` records the exact files. `ikarus review run` has another agent check them and `ikarus spine gate` runs the tests of the project. | [slop-spine](../crates/slop-spine/src) |
| 7. Pull request | The worker commits these files. `ikarus deliver` refuses a commit with other files or without a passed gate. Then it pushes the branch and opens or updates the pull request. | [slop-spine](../crates/slop-spine/src/deliver) |
| 8. Merge | The worker runs `gh pr merge` when the merge is ordered and the checks are green. No crate merges. | The [merge skill](../assets/skills/merge/SKILL.md) |

After the merge `ikarus claims close` closes the issue and `ikarus workspace remove` removes the worktree. Both belong to [slop-session](../crates/slop-session/src). [One session, start to finish](session-walkthrough.md) tells the same way from your side.

## Global agent configuration

Read [planet composition](plot-shape.md) and [command policy](permissions.md) before changing instructions. The public renderer stages [assets](../assets) privately. It composes global rules, planet fragments and skills for each tool. Generated files under `dist/` stay local. The [installer](home-install.md) previews the managed entries and records recoverable changes.

## Delivered code

The build embeds public assets, including browser resources. The launcher binds each session to a release and prepares its own instruction and permission files. See [launcher](launcher.md) for workspace checks. Use [service actions](service-actions.md) for selected integrations. Keep credentials outside the checkout, generated instructions and logs.

## Dependency rules

Use the owning crate's public API. The [graph check](../xtask/src/main.rs) enforces allowed dependency edges. Developer tools and [test helpers](../crates/slop-testkit) stay outside the runtime. Check dependency changes with the lockfile and the [advisory and license gate](../.github/workflows/slop.yml).

## Budgets

[Size limits](budgets.md) apply to sources and composed instructions.

## Tests

Use [testing](testing.md) for isolation and browser prerequisites. The [command tests](../crates/slop/tests) exercise real binaries with disposable inputs.

## The gate

`task check` runs offline checks. See [the required jobs](testing.md#workstation-and-ci-boundaries) for the additional candidate checks.
