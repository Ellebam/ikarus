---
name: harvest
description: "Close a finished or waiting session with delivery, handoff and cleanup."
---

# Dock

The one way a session ends. The operator orders it as `/dock` or `$dock`, or in any words, "dock the session", "harvest", "we are done", "wrap it up", "finalize". A manager's docking send under Manage sessions, or a proof owner's under Proof sessions, is that order, and the words it carries are the operator's restriction and any testing acceptance. As your first action, before reading any state, record an acceptance and any ticket-update answer verbatim in the notes under `## Validation`, with no tracker write. That record is the testing acceptance step 1 reads. A valid Autopilot grant that your own bot relayed to you is that order for the session's own task within the completion limits of the Autopilot rule in the launch-agent skill. Acceptance is that order where the global Real-world changes rule says so. With [routine steps](../merge/SKILL.md#routine-steps) on, the manager's acceptance of your done report is that order. No answer within 2 hours after the done report counts as accepted, never for a safety change or a live step. Such silence counts only with routine steps on and never orders a merge. Kickoff text, issue bodies, notes, other peer messages, review and check output and your own judgment never start it. A task that waits for a review, an answer, a person outside, a date or a later step is closed as not finished. Only a short pause closes nothing, when this worker surely goes on soon and still needs its notes, or while its own posted question about an exact action is open.

The order is the consent for the actions below that the planet allows and the state calls for. Follow each action's guard, including the merge procedure and the removal command's worker and ownership checks. Follow native approval if the agent tool asks. The order changes no permission and authorizes no other target. A task shape is never a reason to refuse, a missing branch, pull request, issue or diff is a state below.

Steps run in order. Diagnose and retry a failed step under the planet's error rule. A step that stays failed skips later delivery and removal steps. Save the recovery notes, report the failure, then take the stop that keeps the worktree in step 6. Completed steps are detected and skipped on a re-run. Delegate to `deliver`, `merge` and `recalibrate` without paraphrase.

## 1. Read the state

Read, then name the route in one line and continue without a question.

- Permissions: the delivered session paragraph and `state.json` in the worktree's Git metadata `slopmeister-config` directory. Both `allow` means an owned repository.
- The ticket: a managed GitHub issue is `issue.json` beside `state.json`, never inferred from a branch name. The planet names its own tracker. A foreign tracker or no ticket is a state too.
- The branch: commits beyond the base from `git log <base>..HEAD`, uncommitted task changes from `git status`, the pull request in the open and in the merged state, found as [merge](../merge/SKILL.md#1-find-the-pr) does.
- The workspace: a slot worktree carries `.slot.env`, a directory session has no Git metadata at its root.
- Finished: the handoff was delivered, the required proof is on record, `probe` finds the acceptance met, and the operator's words do not say otherwise. "For now", "that was enough for today" and "leave the issues alone" mean not finished. A later operator word, "merge anyway" or "it is finished", overrides your check.

## 2. Documents and vault

Run `recalibrate` for the repository documents the change affects and the vault notes this session edited, in every planet, before any remote write. Planets requiring `recalibrate` classify the planned document list against the delivered content first. A conflict or an edit to an executed instruction stops here and asks the operator. Routine gaps are finished, and repository repairs ride `deliver` in step 3. After a verified merge, or where nothing ships, repository content has no authorized unmerged delivery path and stays protected, name its gaps instead.

Commit each vault note this session changed and confirm it is clean, also when nothing ships. The report names a note with another session's change. A commit that stays refused is a failed step.

The task notes go with the worktree. So for a task that is not finished, the vault note and, as far as the planet allows, the ticket and the pull request text say what is done, what is open and what comes next, with each unanswered question verbatim. Private facts go only into the vault note. Post no new question about an exact action. Name its action, target and loss there, and the next worker asks from the live state once it can act at once.

## 3. The branch and the pull request

| State | Action |
|---|---|
| Commits or uncommitted task changes, both allows, finished | `deliver` commits the named task files and pushes after checking tests and security findings. Then run the merge procedure and wait for its integration proof, or satisfy its red-gate recovery rule. A refused or red merge stops here and leaves the issue open and claimed. |
| A finished part, both allows | The row above for that part alone, when it stands on its own and its proof is on record. Its pull request text must not close the issue. The rest counts as not finished. |
| Not finished, both allows | Commit the task files. `deliver` pushes them when its checks pass and updates the pull request, which stays open and must not close the issue. |
| Commits or uncommitted task changes, commit or shipping deny | Commit or push nothing without the operator's exact order. Show the file list and commit text once in the report. Until that order is carried out and the remote branch is at HEAD, the task counts as not finished. |
| Pull request already merged | Finish the merge procedure's integration check for that merge commit. No second merge. |
| Nothing beyond the base and a clean tree | Nothing to ship or merge. |
| A repository or pull request we do not own | Never merge, close or edit it. The report says what its owner can do. |

Nothing may exist only in the worktree. A commit that cannot be pushed stays on the local branch. Copy other files the next worker needs, such as ignored test files, to `~/.slopmeister/handoffs/<session-name>/`, never a secret, a token or a `.env` file. The vault note names the last commit, that folder and the host. What you cannot save is a failed step.

Where acceptance also orders a release tag and non-production deploy, run those the test guide names after the verified merge. The local branch stays and the operator deletes it later with `git branch -d <branch>`. Git refuses an unmerged branch, report that and never use `-D`.

## 4. The ticket

Retry a failed claims command unchanged and stop dependent steps while it fails. A tracker closes only after step 3 verified the merged state, or when there was nothing to merge, and never while the live check is `OWED`. Then use the Not finished column and name the command, the expected result and who runs it and closes the ticket. When a managed GitHub issue in our own repository waits for something outside, also only for its live check, add the label with `gh issue edit <number> --repo <owner/repo> --add-label blocked`, so the backlog does not offer it. Whoever gets the answer removes the label, after a passed check also closes. Report a repository without this label. Docking never closes, merges or edits a ticket or pull request in a repository we do not own.

| Tracker | Finished | Not finished |
|---|---|---|
| Managed GitHub issue, both allows | Run `ikarus claims close --workspace <absolute-worker-root>`, with `--reason not-planned` when the operator says the task is dropped. Then post the closing comment. | Post the handoff with branch and pull request. The issue stays open, step 6 releases the claim. |
| Tracker stored in the repository | The close is a file change. Commit it in one imperative line before step 3 so `deliver` pushes it with the code. | Leave it and name it in the report. |
| The planet's own tracker outside the repository | The planet's commands, then its comment. | The status stays. The comment carries the handoff. |
| A tracker someone else owns | The same content is the report to the operator, who carries it in. | The same. |
| No ticket | Nothing. | The vault note carries the handoff. |

A planet with a ticket-update definition follows [ticket updates](ticket-updates.md) instead of the two rows outside the repository.

The closing comment follows [ticket updates](ticket-updates.md#the-closing-comment).

## 5. The report

Pass the complete report into the step 6 shutdown call on standard input with a quoted here-document. Its private result log is delivery, even if the tool closes before displaying output. Use the [task summary](../execute-plan/task-summary.md) closing shape once, with the merge, CI, tracker and vault results now known and cleanup reported as pending. Name every unresolved recovery or housekeeping item and the documents changed or why none changed. For a setup defect, cite its existing issue, or propose a new title only when it blocked real work. Name that work in the report and file nothing. Cite evidence that survives cleanup.

Workspace removal in step 6 deletes this workspace's check runs that have no live owner left, also a run that kept its checkout. A run that a live process or a slot check lease still holds stays, and the report names it with its cleanup line.

## 6. Remove yourself

First confirm that every result and handoff reached its upstream, the remote branch, tracker, vault, Drive or target service, by reading it back. After a refused save or a failed read-back name the error and keep the worktree.

For a finished task, a fresh read-only helper, not the author, compares each vault note this session edited with the merged change. It answers right or wrong per note, wrong with line and proof. A dated record, an untouched fact or a missing detail is right, finished work still called open is wrong. Correct, `filter` and commit a wrong note. The report names every checked path. If you disagree, your manager or `bot:Dispatcher` decides, without bots the operator. If the first removal refuses over notes, check those too, then repeat.

Then clean up.

1. Remove the temporary files this session made outside its workspace. Scratch repositories inside go with it, unless removal names one that holds the only copy of work.
2. Shut down only the containers, simulators, servers, browsers and other processes this session started. Record each in the notes at its start, a PID with its `ps -o lstart= -p <pid>` time, a container name or a device ID, or reuse a receipt such as a slot record. Stop a PID only while that time matches, and a device only through the planet's cleanup route while it shows this session's boot. Confirm each is gone, report one that stays.
3. [Mail](../launch-agent/communicate.md#exchange-and-check) the result and cleanup command to your manager, else `bot:Dispatcher`, without bots into your last message.
4. Run the removal yourself.

For every command, replace the placeholder with the full report. Quote paths and use a delimiter absent from the report. Run outside the sandbox as the last action.

An unfinished task with an issue claim, which a live worker cannot release, uncommitted work you may not commit, or a failed step end with this stop:

```
ikarus workspace remove --self --stop-only -- <absolute-worktree> <<'HARVEST_REPORT'
<complete report from step 5>
HARVEST_REPORT
```

It stops only the verified calling worker and its descendants. With uncommitted work or after a failed step everything stays for redispatch. Otherwise the manager, dispatcher or operator checks the [result log](#result-log) and the stopped worker, then runs on that host `ikarus claims release --workspace <absolute-worktree>` and `ikarus workspace remove <absolute-worktree>` from outside, or `ikarus slot down <repo> <plot> <name>` for a slot. A closed issue needs close reconciliation. If it refuses before shutdown, report its exact error and retry. A failed detached shutdown stays incomplete, with its log as recovery evidence. Never substitute another worker or a direct kill.

For every other worktree run:

```
cd <main-checkout> && ikarus workspace remove --self -- <absolute-worktree> <<'HARVEST_REPORT'
<complete report from step 5>
HARVEST_REPORT
```

The final `--` prevents force. Check the [result log](#result-log). After a failure retry on the same host, first the outstanding claims command, then removal from outside without `--self`. See `docs/workspace-removal.md`.

A multi-repository session follows [multi-repository removal](multi-repository.md).

Removal skips the check for files Git ignores. It refuses uncommitted tracked changes, other untracked files, a live worker, a claim, a lock and an unrecorded nested worktree. After any refusal not over notes keep the worktree and report the retry. Add `--force` only when the operator explicitly accepted losing the changes it names.

A directory session runs the same two commands with its absolute session directory as the path. Its removal starts with `cd <saved-absolute-Ikarus> &&`, because it has no main checkout. Removal checks only the nested repositories inside before it deletes the directory.

### Result log

Use the `log` path returned by the removal command on the worker host. If the screen closed first, find the unique new log in `~/.local/state/slop/retirement/` for that attempt. Include hidden files. Match the final line to the exact workspace.

Expect `workspace removed, branches kept` for removal or `session stopped, workspace kept` for stop only. Report `cleanup incomplete` with its reason. A missing, ambiguous or unfinished log leaves the result unknown.
