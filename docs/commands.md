# All commands

The program prints this page with `ikarus commands`. Do not edit it by hand. `ikarus commands --json` gives the same list to other programs.

A command works on a Mac and on Linux when nothing else stands there. Every command also takes `--json` and `--help`. The commands of `op` hand `--help` on to 1Password, so use `ikarus help op run` there.

## Commands

### `ikarus commands`

Print this list of all commands, options and hooks.

- `--table` Print one table with these and the commands of the app instead

### `ikarus launch`

Start or recover a session.

- `--directory` Start in a folder of its own without a repository
- `--tool VALUE` Agent tool, `claude`, `codex`, `agy` or `opencode`
- `--model VALUE` Model of the worker
- `--kind VALUE` Kind of work, which picks the model
- `--tier VALUE VALUE` Tier `default` or `light` for this start, with the reason
- `--profile VALUE` Named set of models and checks from the settings
- `--set VALUE` Change one setting of the profile as `key=value`, repeatable
- `--issue VALUE` GitHub issue whose text is the order
- `--issue-id VALUE` GitHub issue that belongs to the order from standard input
- `--weekly-update` Start the weekly update of the project
- `--weekly-housekeeping` Start the weekly clean-up of the project
- `--repository VALUE` Main checkout of a further repository, repeatable
- `--push-branch VALUE VALUE` Main checkout and the remote branch that it ships to
- `--managed-by VALUE` Bot that manages the worker, as `bot:<name>`
- `--proof-for VALUE` Live session that this throwaway session tests for
- `--host VALUE` Start on this paired computer
- `--remote-binary VALUE` Program to use on the paired computer for this start
- `--redispatch` Restart the worker in its workspace with a new conversation
- `--take-over` Move a worker whose manager is gone to the calling bot
- `--repin` Operator-ordered re-pin of the workspace tool, model, effort, support, end reviewer and gate on --redispatch
- `--allow-shipping` Let this session ship although its planet denies it, on the operator's order
- `--upgrade` Move the workspace to the installed version on --redispatch
- `--reload` Write the current rules and skills into the running session
- `--confirm` Check a start again that was not confirmed
- `--confirm-timeout VALUE` Seconds to wait for the confirmation, 1 to 3600
- `--abandon` Stop the worker and give its issue back
- `--handoff VALUE` Saved handoff in the workspace, needed by --abandon
- `--note VALUE` Note whose text is the order
- `--resume VALUE` Claude session to continue on --redispatch
- `--preflight` Check everything and start nothing

### `ikarus workspace remove`

Remove a finished workspace, or stop its worker.

- `--force` Remove it although it holds unsaved work
- `--self` Remove the workspace that calls, with its report on standard input
- `--stop-only` Stop the worker and keep everything, with --self

### `ikarus workspace occupants`

List the processes in a workspace.

### `ikarus workspace check`

Check that the rules of a workspace are unchanged and remove tool files that Git wrote back.

- `--verify-only` Only check and change nothing

### `ikarus workspace forget`

Drop the record of a workspace that is already gone.

### `ikarus workspace repository add`

Add a repository to a session, or change where it ships to.

- `--workspace VALUE` First workspace of the session
- `--repo VALUE` Main checkout of the repository to add
- `--push-branch VALUE` Remote branch that it ships to

### `ikarus workspace repository status`

Show the repositories of a session.

- `--workspace VALUE` First workspace of the session

### `ikarus dispatch`

Start a dispatcher, the bot that launches and watches workers.

- `--open` Open it in Orca instead of this terminal
- `--host-name` Name it after this computer and the tool
- `--model VALUE` Model to start with

### `ikarus opencode start`

Start OpenCode with the login of its provider, for the launcher.

- `--model VALUE` Model to start with
- `--session VALUE` Session to continue
- `--restore` Second step of the start, set by the program itself

### `ikarus plots list`

List the planets.

### `ikarus plots show`

Show the settings of a planet.

- `--tasks` Show only where its tasks live
- `--commit` Show only whether agents may commit
- `--shipping` Show only whether agents may ship
- `--slots` Show only its slots

### `ikarus plots declare`

Create the file of a new planet.

### `ikarus kickoff check`

Check the order text of a session, from a file or `-` for standard input.

### `ikarus kickoff rules`

List the rules of the order check.

### `ikarus slot up`

Start or recover a session.

- `--slot VALUE` Number of the slot
- `--directory` Start in a folder of its own without a repository
- `--tool VALUE` Agent tool, `claude`, `codex`, `agy` or `opencode`
- `--model VALUE` Model of the worker
- `--kind VALUE` Kind of work, which picks the model
- `--tier VALUE VALUE` Tier `default` or `light` for this start, with the reason
- `--profile VALUE` Named set of models and checks from the settings
- `--set VALUE` Change one setting of the profile as `key=value`, repeatable
- `--issue VALUE` GitHub issue whose text is the order
- `--issue-id VALUE` GitHub issue that belongs to the order from standard input
- `--weekly-update` Start the weekly update of the project
- `--weekly-housekeeping` Start the weekly clean-up of the project
- `--repository VALUE` Main checkout of a further repository, repeatable
- `--push-branch VALUE VALUE` Main checkout and the remote branch that it ships to
- `--managed-by VALUE` Bot that manages the worker, as `bot:<name>`
- `--proof-for VALUE` Live session that this throwaway session tests for
- `--host VALUE` Start on this paired computer
- `--remote-binary VALUE` Program to use on the paired computer for this start
- `--redispatch` Restart the worker in its workspace with a new conversation
- `--take-over` Move a worker whose manager is gone to the calling bot
- `--repin` Operator-ordered re-pin of the workspace tool, model, effort, support, end reviewer and gate on --redispatch
- `--allow-shipping` Let this session ship although its planet denies it, on the operator's order
- `--upgrade` Move the workspace to the installed version on --redispatch
- `--reload` Write the current rules and skills into the running session
- `--confirm` Check a start again that was not confirmed
- `--confirm-timeout VALUE` Seconds to wait for the confirmation, 1 to 3600
- `--abandon` Stop the worker and give its issue back
- `--handoff VALUE` Saved handoff in the workspace, needed by --abandon
- `--note VALUE` Note whose text is the order
- `--resume VALUE` Claude session to continue on --redispatch
- `--preflight` Check everything and start nothing

### `ikarus slot down`

Release the slot of a session.

- `--slot VALUE` Number of the slot
- `--force` Release it although a check failed
- `--host VALUE` Do it on this paired computer

### `ikarus slot status`

Show the slots of all planets or of one repository.

- `--host VALUE` Do it on this paired computer

### `ikarus claims inspect`

Show the saved claim of a workspace with its issue and processes.

- `--repo VALUE` Main checkout of the repository, for backlog
- `--plot VALUE` Planet of the issue
- `--workspace VALUE` Workspace that holds the claim
- `--issue-id VALUE` Number of the GitHub issue
- `--kickoff VALUE` Accepted without an effect
- `--tool VALUE` Accepted without an effect
- `--session VALUE` Accepted without an effect
- `--evidence VALUE` Accepted without an effect
- `--pid VALUE` Accepted without an effect
- `--reason VALUE` Reason for close, `completed` or `not-planned`
- `--host VALUE` Do it on this paired computer

### `ikarus claims backlog`

List the issues of a planet and whether a worker can take them.

- `--repo VALUE` Main checkout of the repository, for backlog
- `--plot VALUE` Planet of the issue
- `--workspace VALUE` Workspace that holds the claim
- `--issue-id VALUE` Number of the GitHub issue
- `--kickoff VALUE` Accepted without an effect
- `--tool VALUE` Accepted without an effect
- `--session VALUE` Accepted without an effect
- `--evidence VALUE` Accepted without an effect
- `--pid VALUE` Accepted without an effect
- `--reason VALUE` Reason for close, `completed` or `not-planned`
- `--host VALUE` Do it on this paired computer

### `ikarus claims reconcile`

Confirm the claim of a worker that runs.

- `--repo VALUE` Main checkout of the repository, for backlog
- `--plot VALUE` Planet of the issue
- `--workspace VALUE` Workspace that holds the claim
- `--issue-id VALUE` Number of the GitHub issue
- `--kickoff VALUE` Accepted without an effect
- `--tool VALUE` Accepted without an effect
- `--session VALUE` Accepted without an effect
- `--evidence VALUE` Accepted without an effect
- `--pid VALUE` Accepted without an effect
- `--reason VALUE` Reason for close, `completed` or `not-planned`
- `--host VALUE` Do it on this paired computer

### `ikarus claims close`

Close the issue of a workspace and end its claim.

- `--repo VALUE` Main checkout of the repository, for backlog
- `--plot VALUE` Planet of the issue
- `--workspace VALUE` Workspace that holds the claim
- `--issue-id VALUE` Number of the GitHub issue
- `--kickoff VALUE` Accepted without an effect
- `--tool VALUE` Accepted without an effect
- `--session VALUE` Accepted without an effect
- `--evidence VALUE` Accepted without an effect
- `--pid VALUE` Accepted without an effect
- `--reason VALUE` Reason for close, `completed` or `not-planned`
- `--host VALUE` Do it on this paired computer

### `ikarus claims release`

Give an open issue back.

- `--repo VALUE` Main checkout of the repository, for backlog
- `--plot VALUE` Planet of the issue
- `--workspace VALUE` Workspace that holds the claim
- `--issue-id VALUE` Number of the GitHub issue
- `--kickoff VALUE` Accepted without an effect
- `--tool VALUE` Accepted without an effect
- `--session VALUE` Accepted without an effect
- `--evidence VALUE` Accepted without an effect
- `--pid VALUE` Accepted without an effect
- `--reason VALUE` Reason for close, `completed` or `not-planned`
- `--host VALUE` Do it on this paired computer

### `ikarus mail send`

Send a message to a bot, a Run or a terminal.

- `--workspace VALUE` Folder of the sender
- `--to VALUE` Address, as `bot:<name>`, `<host>:bot:<name>`, `run:run_<id>` or `<host>:term_<id>`
- `--subject VALUE` Subject of the message
- `--body VALUE` Text of the message
- `--body-file VALUE` File with the text, or `-` for standard input
- `--type VALUE` Type of the message, such as `question` or `status`
- `--wait-ms VALUE` Milliseconds to wait for a reply, 0 for none
- `--retry-request VALUE` ID of an uncertain message, to send it again without a double

### `ikarus mail bot-reply`

Answer a worker and note the reply in a file.

- `--host VALUE` Name in Orca of the computer of the worker, or `local`
- `--workspace VALUE` Folder of the worker
- `--roster VALUE` File with the workers of the bot, to check the address
- `--to VALUE` Address of the worker, as `term_<id>` or `run:run_<id>`
- `--note-file VALUE` File that gets a line about the message
- `--note-key VALUE` Key of that line, which a later message replaces
- `--note VALUE` Text of that line
- `--subject VALUE` Subject of the message
- `--body VALUE` Text of the message
- `--body-file VALUE` File with the text, or `-` for standard input
- `--retry-request VALUE` ID of an uncertain message, to send it again without a double

### `ikarus mail bot-ask-board`

Post the question of a worker on the board and tell the worker its number.

- `--host VALUE` Name in Orca of the computer of the worker, or `local`
- `--workspace VALUE` Folder of the worker
- `--roster VALUE` File with the workers of the bot, to check the address
- `--to VALUE` Address of the worker, as `term_<id>` or `run:run_<id>`
- `--note-file VALUE` File that gets a line about the message
- `--note-key VALUE` Key of that line, which a later message replaces
- `--note VALUE` Text of that line
- `--run VALUE` Bot that asks, as `bot:<name>`
- `--question-json VALUE` File with the question, or `-` for standard input
- `--board VALUE` Board to use, `remote` or `local`
- `--config VALUE` Settings file of the board
- `--environment VALUE` Name in Orca of the computer that asks
- `--worker-subject VALUE` Subject of the message to the worker

### `ikarus mail bot-clear-push`

Verify --head (git rev-parse HEAD) and a clean --workspace before sending. --base requires an ancestor. --check-leak scans files and outgoing history from origin/HEAD.

- `--host VALUE` Name in Orca of the computer of the worker, or `local`
- `--workspace VALUE` Folder of the worker
- `--roster VALUE` File with the workers of the bot, to check the address
- `--to VALUE` Address of the worker, as `term_<id>` or `run:run_<id>`
- `--note-file VALUE` File that gets a line about the message
- `--note-key VALUE` Key of that line, which a later message replaces
- `--note VALUE` Text of that line
- `--head VALUE` Commit that the worker may push
- `--base VALUE` Commit that must be an ancestor
- `--check-leak` Scan files and outgoing history for private names
- `--subject VALUE` Subject of the message
- `--body VALUE` Text of the message
- `--body-file VALUE` File with the text, or `-` for standard input
- `--retry-request VALUE` ID of an uncertain message, to send it again without a double

### `ikarus board start`

Start the local board.

### `ikarus board stop`

Stop the local board.

### `ikarus board status`

Show whether the local board runs.

### `ikarus board post`

Post one question from standard input to the operator.

- `--run VALUE` Run or bot that asks, as `run_<id>` or `bot:<name>`
- `--environment VALUE` Name in Orca of the computer that asks
- `--config VALUE` Settings file of the board
- `--board VALUE` Board to use, `remote` or `local`
- `--image VALUE` PNG or JPEG file to show, at most four

### `ikarus board pickup`

Take the answer to a question.

- `--run VALUE` Run or bot that asks, as `run_<id>` or `bot:<name>`
- `--environment VALUE` Name in Orca of the computer that asks
- `--config VALUE` Settings file of the board
- `--board VALUE` Board to use, `remote` or `local`
- `--number VALUE` Number of the question on that board
- `--once` Remove the question in the same step, so that the answer is given once
- `--expect VALUE` File with the action that the answer must approve

### `ikarus board withdraw`

Take back an open question.

- `--run VALUE` Run or bot that asks, as `run_<id>` or `bot:<name>`
- `--environment VALUE` Name in Orca of the computer that asks
- `--config VALUE` Settings file of the board
- `--board VALUE` Board to use, `remote` or `local`
- `--number VALUE` Number of the question on that board

### `ikarus board list`

List the questions of a Run.

- `--run VALUE` Run or bot that asks, as `run_<id>` or `bot:<name>`
- `--environment VALUE` Name in Orca of the computer that asks
- `--config VALUE` Settings file of the board
- `--board VALUE` Board to use, `remote` or `local`

### `ikarus flow`

Show waiting work and repeated test failures.

- `--event` Report new or worse findings after a work event

### `ikarus worker live-starts`

Start real sessions of each tool to test the launcher. It costs money.

- `--paid` Confirm that the test may cost money

### `ikarus worker status`

Show every worker with its state and last progress.

- `--environment VALUE` Name in Orca of the computer to ask, or `local`
- `--host VALUE` Same as --environment

### `ikarus worker watch`

Watch workers and wake the calling bot when one stalls.

- `--run VALUE` Bot to wake, as `bot:<name>`
- `--member VALUE VALUE VALUE VALUE` Worker as host, folder, session or `none`, and time of the last nudge in milliseconds or 0

### `ikarus worker activity`

Show the last progress in the named workspaces.

### `ikarus worker watch-ensure`

Start the watch of this bot again when it ended. A hook calls it.

### `ikarus worker timer`

Run the watch itself. The watch starts it.

### `ikarus redispatch inspect`

Say whether a worker should ask for its restart.

- `--workspace VALUE` Folder of the worker, without it the current one
- `--questions-clear` Say that no question to the operator is open
- `--windows-clear` Say that no window of the worker is open
- `--handoff-checked` Say that the notes hold a good handoff
- `--tool VALUE` Agent tool of the worker
- `--session-id VALUE` Session of the tool that was seen
- `--orca-session VALUE` Session in Orca that was seen
- `--owner-run VALUE` Owner of the recovery that the notes name
- `--self-run VALUE` Address of the caller
- `--host VALUE` Paired computer of the worker

### `ikarus redispatch verify`

Check that a worker with a very long chat can be restarted now.

- `--workspace VALUE` Folder of the worker, without it the current one
- `--questions-clear` Say that no question to the operator is open
- `--windows-clear` Say that no window of the worker is open
- `--handoff-checked` Say that the notes hold a good handoff
- `--tool VALUE` Agent tool of the worker
- `--session-id VALUE` Session of the tool that was seen
- `--orca-session VALUE` Session in Orca that was seen
- `--owner-run VALUE` Owner of the recovery that the notes name
- `--self-run VALUE` Address of the caller
- `--host VALUE` Paired computer of the worker

### `ikarus redispatch stall`

Check that a silent worker on this computer can be restarted now.

- `--workspace VALUE` Folder of the worker, without it the current one
- `--questions-clear` Say that no question to the operator is open
- `--windows-clear` Say that no window of the worker is open
- `--handoff-checked` Say that the notes hold a good handoff
- `--tool VALUE` Agent tool of the worker
- `--session-id VALUE` Session of the tool that was seen
- `--orca-session VALUE` Session in Orca that was seen
- `--owner-run VALUE` Owner of the recovery that the notes name
- `--self-run VALUE` Address of the caller
- `--host VALUE` Paired computer of the worker

### `ikarus redispatch bot`

Reset the chat of a bot when it became too long.

- `--workspace VALUE` Folder of the worker, without it the current one
- `--questions-clear` Say that no question to the operator is open
- `--windows-clear` Say that no window of the worker is open
- `--handoff-checked` Say that the notes hold a good handoff
- `--tool VALUE` Agent tool of the worker
- `--session-id VALUE` Session of the tool that was seen
- `--orca-session VALUE` Session in Orca that was seen
- `--owner-run VALUE` Owner of the recovery that the notes name
- `--self-run VALUE` Address of the caller
- `--host VALUE` Paired computer of the worker

### `ikarus account status`

Show which sessions need a restart after a change of the Claude account.

### `ikarus account stop`

Stop a session that Orca resumed without its rules. A hook calls it.

### `ikarus meter run`

Restart each worker whose chat became too long, from its notes.

- `--dry-run` Show what it would restart and change nothing

### `ikarus meter startup`

Show what the first turn of a session log cost.

### `ikarus meter usage`

Add up the tokens of sessions.

- `--home VALUE` Home folder with the session logs
- `--tool VALUE` Count only this agent tool
- `--session VALUE` Count only this session

### `ikarus meter census`

Count requests, prompts, usage limits and vault calls from --since to --until (exclusive). The stops field counts refused actions by cause and covers Claude only. The failures field counts known errors of agents by their text. The old_words field counts calls with an old word that goes. With --used it lists instead how often each command of Ikarus and Orca, each skill and each agent program was used, and which never. Status 1 with counts means that a named source, or with --used any log or row, could not be read.

- `--since VALUE` Start of the period
- `--until VALUE` End of the period, not included
- `--plots VALUE` Planets to count, separated by commas
- `--host VALUE` Name of this computer in the answer
- `--home VALUE` Home folder with the session logs
- `--thresholds VALUE` Limits for the advice, as JSON or a JSON file
- `--notes-root VALUE` Folder with task notes whose sizes are counted
- `--used` List what was used and what was not, only names from our lists and numbers. Commands that Orca hides from its own list are known as of release 1.4.329
- `--add VALUE` With --used, file with the result of the other computer for the same days

### `ikarus improve run`

Try the change of a case folder in made-up copies, or compare an agreed change again. Post one question when the numbers are clearly better.

- `--run VALUE` Run or bot that gets the answer
- `--config VALUE` Settings file of the board

### `ikarus improve settle`

Take up the answer to the open question and say what comes next: wait, later, check or case.

### `ikarus improve status`

Show the switch, the limits, the file that changes them, the open change and past rounds.

### `ikarus improve suite`

Repeat real failures of agents in made-up projects with the texts, skills, settings and shell of --setup. Name single cases with --case, tries with --runs and a folder for the records with --keep.

- `--setup VALUE` Folder with the texts, skills, settings and shell to test
- `--case VALUE` Name of a single case, repeatable
- `--runs VALUE` Number of tries for each case
- `--keep VALUE` Folder that keeps the records

### `ikarus node status`

Show which planets a computer manages.

- `--host VALUE` Computer to ask, without it this one

### `ikarus node drain`

Hold launches and restarts on a computer before its planets move.

- `--host VALUE` Computer to ask, without it this one

### `ikarus node takeover`

Move a planet to this computer.

- `--plot VALUE` Planet to move
- `--from VALUE` Computer that manages the planet now
- `--attested VALUE` Sentence that the old computer cannot act, on the operator's order

### `ikarus node handback`

Give a moved planet back to this computer, its first owner.

- `--plot VALUE` Planet to move

### `ikarus hook turn-end`

Check mail, notes and chat length when a turn ends.

### `ikarus spine resolve`

Show the tools, models and checks that a new session would get.

- `--plot VALUE` Planet of the session
- `--profile VALUE` Named set of models and checks from the settings
- `--kind VALUE` Kind of work, which picks the model
- `--tool VALUE` Agent tool of the worker
- `--set VALUE` Change one setting as `key=value`, repeatable
- `--proposal VALUE` Settings as TOML to try

### `ikarus spine explain`

Show the tools, models and checks of this session.

- `--cwd VALUE` Workspace, without it the current folder

### `ikarus spine timing`

Show how long each stage of this session took.

- `--cwd VALUE` Workspace, without it the current folder
- `--since VALUE` Show stages since this time
- `--table` Print a table instead of JSON
- `--live` Count the open stage up to now

### `ikarus review run`

Let another model review a plan, a change or the final state.

- `--direction VALUE` Pair of worker and reviewer, as `claude-to-codex`
- `--candidate VALUE` Frozen candidate to review
- `--read-dir VALUE` Further folder in the workspace to read, repeatable
- `--mode VALUE` What to review, `plan`, `diff`, `security` or `end`
- `--cwd VALUE` Workspace, without it the current folder
- `--prompt VALUE` Text for the reviewer
- `--prompt-file VALUE` File with the text for the reviewer
- `--guide VALUE` File with the test scenarios, for `diff`
- `--effort VALUE` Effort of the reviewer
- `--model VALUE` Model of the reviewer
- `--allowed-by VALUE` Words of the operator that allow one more review

### `ikarus candidate freeze`

Save the present state of the files as the candidate for checks.

- `--cwd VALUE` Workspace, without it the current folder

### `ikarus candidate status`

Show the frozen candidate and whether the files still match.

- `--cwd VALUE` Workspace, without it the current folder

### `ikarus candidate verify-commit`

Check that a commit holds exactly the frozen candidate.

- `--commit VALUE` Commit to compare
- `--cwd VALUE` Workspace, without it the current folder

### `ikarus review council`

Let several models grade one subject.

- `--prompt-file VALUE` File with the subject
- `--dir VALUE` Folder in the workspace that the models may read
- `--round VALUE` Number of the round
- `--skip VALUE` Tools to leave out, separated by commas
- `--advanced` Use the strongest models

### `ikarus deliver`

Use --check for readiness across all members. Push the current member with --push-only or supply --title and --body-file for a PR.

- `--cwd VALUE` Workspace, without it the current folder
- `--push-only` Push the branch without a pull request
- `--check` Check whether everything is ready and send nothing
- `--tag VALUE` Tag at this commit to push too, with --push-only
- `--title VALUE` Title of the pull request
- `--body-file VALUE` File with the text of the pull request

### `ikarus spine gate`

Run the pinned gate on the frozen candidate from its workspace. Use ikarus spine explain to inspect settings.

- `--cwd VALUE` Workspace, without it the current folder

### `ikarus spine bench`

Run the benchmark of the planet on the frozen candidate.

- `--cwd VALUE` Workspace, without it the current folder

### `ikarus spine receipt`

In the proof session send tester or recheck with --candidate DIGEST --verdict pass|fail --evidence-file FILE. In the owner workspace pick up the same kind with --run RUN.

- `--run VALUE` Run of the proof session whose result to fetch
- `--candidate VALUE` Frozen candidate that was tested
- `--verdict VALUE` Result of the test, `pass` or `fail`
- `--evidence-file VALUE` File with what was seen

### `ikarus hook guard`

Check a command of Claude or Codex before it runs.

### `ikarus hook agy-guard`

Check a command of agy before it runs.

### `ikarus hook notice`

Tell the manager, if there is one, that a worker waits for an approval.

### `ikarus hook state`

Save whether a Claude session waits for an approval.

### `ikarus prompt show`

Show the approval that a worker waits for.

### `ikarus prompt answer`

Answer the approval that a worker waits for.

### `ikarus op run`

Use the configured 1Password route to start a command with the secrets that its references name.

- `--env-file VALUE` File with the references of the secrets

### `ikarus op tier-two`

Use the configured 1Password route with an approval for secrets of the second tier.

- `--reason VALUE` Reason that the approval shows
- `--require-home-assistant` Accept only an approval on the phone

### `ikarus op desktop`

Use the configured 1Password route of the desktop app for one command.

### `ikarus op metadata`

Use the configured 1Password route to list names of items in one vault, never their values.

```text
Supported options:
  --vault NAME [--search TEXT]
```

### `ikarus action jira-read`

Run a selected service read.

- `--plot VALUE` Planet whose service is read

```text
Supported options (see docs/service-actions.md):
  --backlog [--start N] [--limit N]
  --issue KEY [--related [links,children,parent]]
  --issues KEY,KEY,...
  --transitions KEY
  --find [--text T] [--summary T] [--project KEY] [--component NAME] [--label NAME]
         [--status-category todo|in-progress|done] [--assignee me|none|USER]
         [--sprint ID|open] [--epic KEY] [--parent KEY] [--board ID] [--filter ID]
         [--keys KEY,...] [--linked-to KEY]
         [--order updated|created|priority|rank|key] [--start N] [--limit N]
  --projects [--start N] [--limit N]
  --boards [--project KEY] [--name T] [--start N] [--limit N]
  --sprints BOARD_ID [--state active|future|closed] [--start N] [--limit N]
  --permissions PROJECT_KEY
```

### `ikarus action confluence-read`

Run a selected service read.

- `--plot VALUE` Planet whose service is read

```text
Supported options (see docs/service-actions.md):
  --page PAGE_ID_OR_URL
  --latest-edited
  --search TEXT [--start N] [--limit N]
  --title TEXT [--start N] [--limit N]
  --spaces [--start N] [--limit N]
  --pages-in-space SPACE [--start N] [--limit N]
  --children PAGE_ID [--start N] [--limit N]
  --permissions PAGE_ID
```

### `ikarus action asc-read`

Run a selected service read.

- `--plot VALUE` Planet whose service is read

```text
Supported options (see docs/service-actions-asc.md), N from 1 to 50:
  --builds [--limit N]
  --feedback [--limit N]
  --releases [--limit N]
```

### `ikarus action jira-write`

Only through the agent tool's native integration.

```text
A shell cannot write. Give one of these forms to the tool run of jira-write, one array entry in args for each word or value.
--create PROJECT --fields JSON_OBJECT_OR_ARRAY_OF_1_TO_3
--update KEYS --fields JSON_OBJECT --if-updated UPDATED,...
--comment KEYS --body TEXT --if-updated UPDATED,...
--transition KEYS --to TRANSITION_OR_STATUS_NAME --if-updated UPDATED,...
--link KEY --type LINK_TYPE --to-issue KEY --if-updated UPDATED,UPDATED
--change KEY --field description|environment|customfield_N --title SUMMARY --changes JSON_ARRAY --if-updated UPDATED
KEYS are one to three tickets with commas between them. UPDATED is the field `updated` of each ticket, as `ikarus action jira-read --issue KEY` shows it. `ikarus action jira-read --transitions KEY` lists the names for --to. Not possible here are a move that requires a field without a default, files and deleting.
JSON_ARRAY holds 1 to 20 exact changes of one text, each as {"in":[...],"after":"...","old":"...","new":"..."} with the source text of the read, `in` and `after` are optional. The rest of the text stays, so take this form for a long page or field. Try it first without a tap. Write {"reason":...,"args":[...]} to a file ASK_FILE and run `ikarus action jira-write --check RESULT_FILE ASK_FILE` in the shell, where RESULT_FILE is the `result_file` of the read.
A write waits up to 30 minutes for one tap of the operator. When a notice says that the call was moved to the background, it is not finished and it has not failed. Its result comes by itself as the result of the same call, and until then you find it under the task number in that notice. Never send the write a second time meanwhile, a second request is refused.
The launcher starts that tool with --native. --native --check tests its settings and --check READ ASK tests the forms with fake programs.
```

### `ikarus action confluence-write`

Only through the agent tool's native integration.

```text
A shell cannot write. Give one of these forms to the tool run of confluence-write, one array entry in args for each word or value.
--create-page PARENT_ID --pages '[{"title": T, "body": STORAGE}, ...]'
--update-page PAGE_IDS --body STORAGE --if-version N,...
--comment-page PAGE_IDS --body STORAGE --if-version N,...
--change-page PAGE_ID --title TITLE --changes JSON_ARRAY --if-version N
PAGE_IDS are one to three pages with commas between them. N is the version number of each page, as `ikarus action confluence-read --page ID` shows it. Not possible here are inline comments, files and deleting.
JSON_ARRAY holds 1 to 20 exact changes of one text, each as {"in":[...],"after":"...","old":"...","new":"..."} with the source text of the read, `in` and `after` are optional. The rest of the text stays, so take this form for a long page or field. Try it first without a tap. Write {"reason":...,"args":[...]} to a file ASK_FILE and run `ikarus action confluence-write --check RESULT_FILE ASK_FILE` in the shell, where RESULT_FILE is the `result_file` of the read.
A write waits up to 30 minutes for one tap of the operator. When a notice says that the call was moved to the background, it is not finished and it has not failed. Its result comes by itself as the result of the same call, and until then you find it under the task number in that notice. Never send the write a second time meanwhile, a second request is refused.
The launcher starts that tool with --native. --native --check tests its settings and --check READ ASK tests the forms with fake programs.
```

### `ikarus mainframe status`

Show changed notes, all or the named ones.

- `--porcelain` Print one short line per note for programs

### `ikarus mainframe log`

Show the history of all notes or of the named ones.

### `ikarus mainframe init`

Create the history of a notes folder.

- `--from-bundle VALUE` Backup file that holds the history to restore

### `ikarus mainframe commit`

Save the named notes in the history with one message.

### `ikarus mainframe adopt`

Take over note changes that another computer already saved in its history.

### `ikarus mainframe lint`

Look for links that lead nowhere and for conflict copies of notes.

- `--area VALUE` Check only this folder of the notes
- `--shallow` Leave out the folders below the area

### `ikarus mainframe sweep`

Save every open change of the notes.

- `--kind VALUE` Use `scheduled` for the timer, which skips a busy history

### `ikarus mainframe sync`

Exchange the history with its Git remote.

### `ikarus mainframe drive-sync`

Sync the notes folder with its Drive remote through rclone. Works only on Linux.

- `--resync` Download everything into an empty folder before the first sync

### `ikarus mainframe todos`

Show open tasks of the notes and file new ones.

- `--fields VALUE` Show only these fields, several words allowed
- `--today VALUE` Date to count from, as YYYY-MM-DD
- `--add VALUE` New tasks as `field: task, task`, fields separated by semicolons
- `--apply` Write the change instead of only showing it
- `--root VALUE` Folder of the notes, which must be the configured one

### `ikarus mainframe place`

Print the folder of the notes, or make, take or move them into the named one.

### `ikarus mainframe questions`

Check a set of test questions about the notes, or run it with an agent.

- `--set VALUE` Note with the table of questions
- `--out VALUE` New note beside the questions for the results of a run
- `--revision VALUE` Words in the result that name the state of the notes
- `--model VALUE` Model that answers
- `--vault VALUE` Folder of the notes, which must be the configured one
- `--only VALUE` IDs of single questions, separated by commas

### `ikarus mainframe obsidian`

Ask the Obsidian app for a read, such as search or backlinks, after `--`.

### `ikarus mainframe search`

Find notes by words, the best note first.

- `--field VALUE` One more project whose notes are searched

```text
Finds notes by words, in German and English. Each line of the answer is
  <path>:<line>  <date>  <text>
with the best note first. It searches the notes of your own planet and the shared ones.
--field adds the notes of one of the operator's own projects. A bot with several
planets names one of them there, for each question.
```

### `ikarus render`

Build the files for every agent tool into `dist/`.

- `--check` Compare and write nothing
- `--overlay VALUE` Local checkout with private settings to take in
- `--revision VALUE` Full commit of that checkout
- `--rollback` Go back to the private settings from before

### `ikarus quality`

Scan --root and outgoing history from origin/HEAD. Add --pr-text FILE to scan a PR. Use --inventory for leak checks alone.

- `--kind VALUE` Kind of checks to run
- `--skip VALUE` Check to leave out, repeatable
- `--report VALUE` File for the result as JSON
- `--list` Name the checks and run none
- `--inventory` Count the files and run only the leak checks
- `--root VALUE` Folder to check, without it the current one
- `--pr-text VALUE` File with the text of a pull request to scan

### `ikarus check`

Scan --root and outgoing history from origin/HEAD. Add --pr-text FILE to scan a PR. Use --inventory for leak checks alone.

- `--kind VALUE` Kind of checks to run
- `--skip VALUE` Check to leave out, repeatable
- `--report VALUE` File for the result as JSON
- `--list` Name the checks and run none
- `--inventory` Count the files and run only the leak checks
- `--root VALUE` Folder to check, without it the current one
- `--pr-text VALUE` File with the text of a pull request to scan
- `--mutate` Also plant faults and expect the checks to find them

### `ikarus install`

Install the agent rules, skills and settings into the home folder.

- `--all` Install everything
- `--diff` Show what would change and write nothing
- `--reset VALUE` Put back this installed file after an edit
- `--rollback VALUE` Put back the earlier state of this file
- `--adopt VALUE` Take over this existing file after a look at the preview

### `ikarus install drift`

Fail when installed files differ from this version.

### `ikarus install clean`

Show retired files of older versions.

- `--apply` Remove what the preview shows

### `ikarus doctor`

Look for gaps in the setup of this computer.

- `--mainframe VALUE` Folder of the notes to check

```text
--cellar is a permanent alias for --mainframe.
```

### `ikarus onboard`

Set up this computer and list what only you can do. Repeat it at any time.

- `--headless` Ask nothing
- `--adopt-existing` Take over the settings of an older setup
- `--step VALUE` Do only this step, `bots`, `browser`, `install`, `service` or `service-off`
- `--from VALUE` Server package on this computer, with --step service
- `--checksum VALUE` SHA-256 that the package must have, with --from
- `--bot VALUE VALUE` Name of a bot and its planet, repeatable

### `ikarus config show`

Show the settings in use.

### `ikarus config check`

Check the settings file.

### `ikarus update`

Verify an attested CI build (--to DIGEST) or --signed FILE --revision SHA with FILE.sig. Add --trial for a signed trial. Unsigned --local PATH needs --allow-unsigned and desktop approval. --rollback restores the previous binary.

- `--to VALUE` Digest of the build to install
- `--rollback` Go back to the version from before
- `--local VALUE` Program file on this computer to install
- `--allow-unsigned` Accept a file without a signature, with --local
- `--signed VALUE` Signed program file to install
- `--revision VALUE` Commit that the signed file was built from
- `--trial` Install the signed file as a trial

### `ikarus node units`

Install the timers and services of this computer.

- `--check` Compare and change nothing

### `ikarus node schedule`

Start a weekly job, `weekly` or `starlog`. A timer calls it.

### `ikarus node gc`

Remove installed versions that nothing uses.

### `ikarus node server-gc`

Count the installed versions on a server. It removes none. Works only on Linux.

### `ikarus fork import`

Bring one release such as v1.2.3 in: untouched on the branch orca-releases and staged as orca/, also in the place of an older one. Runs nothing of it and pushes nothing. --from names another source.

- `--from VALUE` Repository that has the release
- `--root VALUE` Checkout that gets or has it

### `ikarus fork verify`

Compare orca/ and the branch orca-releases with the release as the source has it now, with rights and links. Takes no release, it reads the one in orca.lock. A moved tag is refused.

- `--from VALUE` Repository that has the release
- `--root VALUE` Checkout that gets or has it

### `ikarus fork check`

Look for secrets, private words, licences and the name of Orca in a folder with a release, or without one in all that this branch changes in orca/. Lets through only what fork/reviewed.toml names.

- `--root VALUE` Checkout that gets or has it

### `ikarus serve board`

Serve the Board on its own sockets or locally.

- `--local` Serve the board of this computer only
- `--config VALUE` Settings file of the board

### `ikarus serve board-request`

Relay one Board request.

- `--config VALUE` Settings file of the board

### `ikarus serve holodeck`

Serve the published hologram pages on loopback.

- `--config VALUE` Settings file of the page server
- `--port VALUE` Port to listen on

### `ikarus serve grove`

Old name of serve holodeck, which installed services call.

- `--config VALUE` Settings file of the page server
- `--port VALUE` Port to listen on

### `ikarus serve board-notify`

Deliver pending Board notices. Works only on Linux.

- `--config VALUE` Settings file of the board
- `--channel VALUE` Socket that the sender in Orca reports to, set by the program itself
- `--once` Deliver what is pending and end

### `ikarus serve ikarus`

Serve the Star Map on loopback.

- `--port VALUE` Port to listen on, 0 for a free one

### `ikarus spine-timing`

Print the stages of sessions on this computer for the Star Map.

- `--live` Show the sessions that run now
- `--since VALUE` Show sessions since this time

### `ikarus collect`

Gather a snapshot of this computer for the Star Map.

- `--continuous` Keep sending until it is stopped
- `--recording VALUE` Read this saved snapshot instead of the computer

### `ikarus receive`

Store the snapshot that another computer sends over SSH on standard input.

### `ikarus hologram build`

Turn a file of words into one finished page.

- `--words VALUE` File with the words and blocks
- `--page VALUE` File to write

```text
Words file: one block on one line, "name: part | part". Rows of a block follow it as "- part | part". A line that starts with # is a remark. A | cannot stand inside a part. Pages are English, "language: de" makes a German one.

  title: name of the page, needed once
  kind: small word above the title
  intro: one line below the title, such as date and scope
  language: en or de, also decides how numbers are read
  labels: now | before (the names of the two values in all numbers)
  note: bold start | rest (what the reader must know first)
  good: bold start | rest (a result that is fine)
  section: heading
  sub: quiet sentence below a heading
  text: paragraph
  lead: like number, the most important one of a section
  number: question | now | its unit | before | its unit | sentence | other bar lengths, such as 2.4 5
  card: heading | text | advice
  bars: caption | name of the rows | name of the values, rows: name | value
  table: caption, rows: cell | cell, the first row is the head
  list: rows: text
  steps: rows: short name | text, in a fixed order
  picture: file | description for people who cannot see it | sentence below it
  decision: question | fixed number, rows: option | what it means | my advice
  fold: name (closed detail, holds the blocks up to the next heading, number, card, note, decision or fold)

Shortest example:

  title: Backup check
  note: All good. | Nothing to decide.
  section: This week
  number: How long did the backup take? | 12 min | 7 runs | 19 min | 7 runs | Faster, because old files are skipped.
  card: Keep the old copies? | They use 40 GB. | My advice: delete them in March.
```

### `ikarus hologram publish`

Publish one page and print its private address.

- `--config VALUE` Settings file of the page server
- `--worktree VALUE` Workspace that owns the page
- `--page VALUE` File of the page inside the workspace

### `ikarus hologram receive`

Store a page from standard input on the server.

- `--config VALUE` Settings file of the page server

### `ikarus hologram cleanup`

Remove published pages that are too old or too many.

- `--config VALUE` Settings file of the page server

### `ikarus hologram shots`

Turn screenshots into one page for a phone.

- `--title VALUE` Title of the page

### `ikarus login start`

Open an address in a browser of its own and print the state.

- `--profile VALUE` Browser profile, which keeps its own sign-ins
- `--mode VALUE` Browser to use, `playwright` or `orca`
- `--private-display` Show no window

### `ikarus login run`

Run one command in the open page.

### `ikarus login check`

Check the fields of sign-in steps without filling them.

- `--step VALUE` Sign-in step as JSON, repeatable

### `ikarus login fill`

Fill in and submit sign-in steps.

- `--step VALUE` Sign-in step as JSON, repeatable

### `ikarus login code`

Hand a mailed sign-in code from standard input to the waiting `ikarus login fill`.

### `ikarus login close`

Close the browser of a state.

### `ikarus authenticator approve`

Approve a Microsoft sign-in on the phone that is connected.

- `--account VALUE` Mail address that the page must show
- `--host VALUE` Computer that the phone is connected to, over SSH
- `--adb VALUE` Path of the program `adb` there

### `ikarus authenticator code`

Enter the code of the phone into a Microsoft sign-in.

- `--account VALUE` Mail address that the page must show
- `--host VALUE` Computer that the phone is connected to, over SSH
- `--adb VALUE` Path of the program `adb` there

### `ikarus ci rerun`

Repeat the failed jobs of a CI run once.

- `--run VALUE` Number of the CI run
- `--cwd VALUE` Workspace, without it the current folder
- `--status` Show the state and repeat nothing

### `ikarus ci watch`

Precheck of a bot automation for a GitHub repository without the Orca app. Exit 0 when others wrote, reviewed, merged or closed something, or when checks ended. Read the news with --seen. It writes only to watches/ in the current folder.

- `--repo VALUE` Repository as `owner/name`
- `--seen` Print the news and mark them as read

### `ikarus codex-plugin sync`

Approve changed hooks of Codex plugins that were approved before.

### `ikarus codex-plugin check`

Look for changed hooks of Codex plugins without approving them.

## Old words that still work

| Old | Now | Goes |
| --- | --- | --- |
| `ikarus cellar` | `ikarus mainframe` | stays |
| `ikarus bloom` | `ikarus hologram` | stays |
| `ikarus doctor --cellar` | `ikarus doctor --mainframe` | stays |
| `ikarus meter usage --client` | `ikarus meter usage --tool` | stays |
| `ikarus browser` | `ikarus login` | 30 days after the first release that follows 2.0.0 |

An old word that goes names the new one on standard error each time. It goes later than the table says while somebody has used it in the last 14 days. The session logs keep that line, and `ikarus meter census` counts it. Calls by hand, calls by scripts and timers and calls that throw standard error away are in no log, so search our own scripts, services and settings too before an old word goes.

## Other names of the program

Installed links and services start the program under these names. A name alone stands for all words that no other row names.

| Started as | Same as |
| --- | --- |
| `op` | `ikarus op` |
| `slop-cellar` | `ikarus cellar` |
| `slopmeister-vault` | `ikarus cellar` |
| `slop-prompt show` | `ikarus prompt show` |
| `slop-prompt answer` | `ikarus prompt answer` |
| `slop-prompt` | `ikarus hook` |
| `slopmeister-prompt show` | `ikarus prompt show` |
| `slopmeister-prompt answer` | `ikarus prompt answer` |
| `slopmeister-prompt` | `ikarus hook` |
| `decision-board request` | `ikarus serve board-request` |
| `decision-board serve` | `ikarus serve board` |
| `decision-board serve-local` | `ikarus serve board --local` |
| `decision-board notify` | `ikarus serve board-notify` |
| `decision-board sender` | `ikarus serve board-notify` |
| `grove receive` | `ikarus hologram receive` |
| `grove cleanup` | `ikarus hologram cleanup` |

## Words that the program says to itself

- `remote-stdio` Read one JSON request from standard input
- `__inbox` Confirm the first mail of a new session
- `action --provider` Serve the sign-in of an approved write

## Hooks

An agent tool calls these programs by itself at the named event. A worker calls its own fixed version of the program.

| Tool | File | Event | Only for | Calls |
| --- | --- | --- | --- | --- |
| codex | `~/.codex/hooks.json` | PermissionRequest |  | `~/.local/bin/ikarus hook notice` |
| codex | `~/.codex/hooks.json` | PreToolUse | `^(apply_patch\|Bash)$` | `~/.local/bin/ikarus hook guard`, `~/.local/bin/slop hook guard` |
| agy | `~/.gemini/config/hooks.json` | PreToolUse | `run_command` | `~/.local/bin/ikarus hook agy-guard`, `~/.local/bin/slop hook agy-guard` |
| agy | `~/.gemini/config/hooks.json` | Stop |  | `~/.local/bin/ikarus hook turn-end` |
| claude | `~/.orca/bots/<bot>/.claude/settings.json` | SessionStart | `compact` | `~/.claude/notes-after-compaction.sh` |
| claude | `~/.orca/bots/<bot>/.claude/settings.json` | SessionStart | `compact` | `~/.claude/bot-housekeeping-hook.sh compact` |
| claude | `~/.orca/bots/<bot>/.claude/settings.json` | UserPromptSubmit |  | `~/.claude/bot-housekeeping-hook.sh watch` |
| claude | `~/.claude/settings.json` | Notification | `permission_prompt` | `~/.local/bin/ikarus hook state` |
| claude | `~/.claude/settings.json` | PermissionRequest |  | `~/.local/bin/ikarus hook notice` |
| claude | `~/.claude/settings.json` | PostToolBatch |  | `~/.local/bin/ikarus hook state` |
| claude | `~/.claude/settings.json` | SessionEnd |  | `~/.local/bin/ikarus hook state` |
| claude | `~/.claude/settings.json` | SessionStart | `compact` | `~/.claude/notes-after-compaction.sh` |
| claude | `~/.claude/settings.json` | SessionStart |  | `~/.local/bin/ikarus hook state` |
| claude | `~/.claude/settings.json` | Stop |  | `~/.local/bin/ikarus hook state` |
| claude | `~/.claude/settings.json` | StopFailure |  | `~/.local/bin/ikarus hook state` |
| claude | `~/.claude/settings.json` | UserPromptSubmit |  | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/access-settings.json` | ConfigChange | `user_settings\|project_settings\|local_settings` | `~/.local/bin/ikarus workspace check --verify-only` |
| claude | `<workspace>/.claude/access-settings.json` | Notification | `permission_prompt` | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/access-settings.json` | PermissionRequest |  | `~/.local/bin/ikarus hook notice` |
| claude | `<workspace>/.claude/access-settings.json` | PostToolBatch |  | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/access-settings.json` | SessionEnd |  | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/access-settings.json` | SessionStart | `compact` | `~/.claude/notes-after-compaction.sh` |
| claude | `<workspace>/.claude/access-settings.json` | SessionStart |  | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/access-settings.json` | Stop |  | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/access-settings.json` | Stop |  | `~/.local/bin/ikarus hook turn-end` |
| claude | `<workspace>/.claude/access-settings.json` | StopFailure |  | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/access-settings.json` | UserPromptSubmit |  | `~/.local/bin/ikarus hook state` |
| claude | `<workspace>/.claude/settings.json` | SessionStart | `resume` | `~/.local/bin/ikarus account stop` |
| codex | `<workspace>/.codex/hooks.json` | PermissionRequest |  | `~/.local/bin/ikarus hook notice` |
| codex | `<workspace>/.codex/hooks.json` | PreToolUse | `^(apply_patch\|Bash)$` | `~/.local/bin/ikarus hook guard` |
| codex | `<workspace>/.codex/hooks.json` | Stop |  | `~/.local/bin/ikarus hook turn-end` |
