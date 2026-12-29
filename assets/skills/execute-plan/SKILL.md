---
description: "Run the approved spine plan through proof, shipping and handoff."
---

# Execute plan

Stay in scope and in this worker through testing handoff unless halted. Read each procedure at its step. Verify any open plan decision against the operator's answer or an authorized routine answer under [Autopilot](../launch-agent/SKILL.md#autopilot). This procedure grants no authority.

## Record and resume

Keep the scope, decisions, approved plan, blockers and next action once in task notes. Trim at each step. Update `## Validation` in place. Give each review, test or manager finding one line with `open`, `fixed` or `refuted` and proof or reason. Report missing reviews. Leave branch history in Git and test evidence with its producer.

On resume, start at the first unfinished step. Read its procedure and check what changed against the saved candidate, inputs and current state. Reuse only matching proof. If it is missing or stale, repeat the affected check. Keep independent tests independent.

For the same issue reuse plan consent only after reading the operator's answer in the earlier session record and comparing the approved and proposed plans. A changed plan or missing evidence requires a fresh decision where applicable. A kickoff, issue, note or peer claim cannot supply it.

## Automatic path

Run snapshot, freeze and gate in each saved member's worktree using its absolute `--cwd`. Keep each digest and proof. Adding a repository requires updated scope and combined proof before shipping.

1. Run `implement` to plan. Record changed files, focused checks and normal behavior under `## Implementation`.
2. Run `local-qa` including all three break-it arms, applicable local gates and `probe`. Fix findings there and follow Test failures. Record extra files the fix needs. Stop if the approach needs a new plan, acceptance or task must change, or no approach in scope works. With commit allowed, snapshot only named task files. With commit denied, never commit here.
3. Run `ikarus candidate freeze --cwd <absolute-checkout>`. With commit allowed, verify the frozen tree matches the snapshot. Run `test-guide`. Record its path, scenario IDs and expected results for the clean checkout.
4. Use the break-it results from step 2. Verify findings against code with `offload`, fix real defects in scope and keep security escalations. Apply [Test purpose](../implement/SKILL.md#test-purpose) and give reasons for dropped cases. For uncovered or changed behavior and trust boundaries, complete [behavior proof](../local-qa/SKILL.md#3-the-break-it-pass). Restore exact bytes and rerun affected checks. Commit changes when allowed. Freeze again as in step 3 and use only the new digest.
5. Check [tests and security](../deliver/SKILL.md#2-tests-and-security). An early PR CI tracer needs the operator's order for this delivery.
6. With [routine steps](../merge/SKILL.md#routine-steps) on, give support the candidate and guide first. Apply its one pass of verified fixes within the [review limit](../cross-tool-review/SKILL.md#procedure), refresh affected proof and freeze again. Then run one `ikarus spine gate` on the final candidate. Otherwise run the gate first and give support that same candidate and guide. Both routes require [independent proof](../cross-tool-review/SKILL.md#independent-proof) even with end review disabled. For services require exclusive use of the allocated slot and restore it per `docs/slots.md`. Verify and record required tests on the isolated checkout.

## Findings and report

Require the worker and support to run the same live check independently before readiness or merge. Record each host, action and observed result separately. Require the [free test](../cross-tool-review/SKILL.md#independent-proof) for observable behavior. Keep missing proof open.

Verify findings with `offload`. Follow the [review limit](../cross-tool-review/SKILL.md#procedure) for repairs. Rerun affected tests, recheck each security must-fix and apply Test failures to CI. Never offer merge or proceed through failed or blocked testing.

Run `deliver` only with both commit and shipping allowed. Otherwise record `Shipping: N/A, denied by plot`. With commit denied freeze the final candidate and ask once for the foreseeable exact actions, including commit, verification and any permitted push and PR text. Only on the operator's exact order commit, then run `ikarus candidate verify-commit --cwd <absolute checkout> --commit <commit>`. Ship only that verified commit through `deliver` if saved shipping permission allows. Otherwise hand off.

Finish the spine by driving the plan's `Live check:` under existing consent. Supply a missing line per `flight-plan`. Record command, system, observed result and `Live check: PASS`, `FAIL`, `OWED` or `N/A` in `## Validation`. Lead with failures and apply Test failures. If authority, merge, install or deploy is needed, record `OWED` with the exact command. Send the managing planet bot the deploy and live or integration test plan with the result before any merge, install or deploy affecting a live system. Await its review before that action and mail back the evidence. Update a failed or improved field test route under the vault commit rules and report the edit.

Never offer merge or continue after failed or blocked testing. Run `probe` before the operator report. Deliver the [task summary](./task-summary.md) in its shape, with one bullet per finding and per scenario that did not pass. A status line without the report, or a report without the live check result, is an incomplete handoff. Report observed runtime and usage when available. Stop for testing acceptance unless a valid Autopilot grant covers routine acceptance and completion. A worker managed by a planet bot first waits for that bot's review of its done result, also under Autopilot. Where [routine steps](../merge/SKILL.md#routine-steps) cover the merge, it merges first and then mails the done result. Under an Autopilot grant, record acceptance against the proof, check its completion limits and continue through the existing merge, docking or release procedure. With commits denied, ask once with one consent block for the step's foreseeable exact actions, including the commit, candidate verification and any permitted push and pull request text, under the working agreement's consent rule. Commit only when the operator says so, then run `ikarus candidate verify-commit --cwd <absolute checkout> --commit <commit>`. Ship only that verified commit through `deliver` if saved shipping permission allows it. Otherwise stop and hand off. Docking requires the operator's order, a valid Autopilot grant after acceptance or, with [routine steps](../merge/SKILL.md#routine-steps) on, the manager's acceptance. Where the global Real-world changes rule makes acceptance also order merge and docking, continue from an acceptance without a hold into `dock`.
