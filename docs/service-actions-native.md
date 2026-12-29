# Native write actions

This guide describes one person's setup, with Jira or Confluence and a Home Assistant approval for each write. Skip it unless you want the same.

The Rust candidate registers a selected writer as `ikarus action jira-write --native` or `ikarus action confluence-write --native` at the native integration gate. Its `run` tool takes the exact argument list in `args` and a one-line `reason`. It requires the read features and `home_assistant = true`. A shell cannot run a write. The tool returns the receipts directly. On `WRITE_INCOMPLETE`, read the affected targets again before deciding what remains. Keep the existing launch commands until the integration gate passes.

[Profiles, reads and collection limits](service-actions.md) · [Launcher](launcher.md)

## Write actions

A declared manager may relay only the operator’s exact approval for one named worker and action. Follow the [manager procedure](../assets/skills/launch-agent/manage.md). Other prompts and workers remain excluded. A relay does not grant permission for another action or change native approval.

`jira-write` and `confluence-write` change Jira and Confluence under the existing service profile's account. Declare either or both in the planet's `service_actions` list. Preparation reuses `jira-read.json` or `confluence-read.json` and derives `action` for the delivered writer. No separate write profile is needed. Shared credentials grant no standing write permission or additional upstream rights. The `service_action` section of `assets/permissions.toml` supplies each action's `needs_intent`, justification and bounded credential exception. Rendering produces the tool policies, and preparation registers one native `run` tool for each selected writer in both agent tools. The command argument retains the complete fixed consumer command with literal selectors and its private result path. Missing or invalid intent policy refuses delivery. Existing sessions keep their original snapshots.

Each write needs the operator's order, either for one complete previewed command or for an exact action, target and text, as [the delivered instructions](service-actions-native.md#write-actions) define it. General requests, read research authority and delivered lists grant no write permission. In both permission modes the writer then waits for the operator's Home Assistant tap, which shows the session, the action and the complete command. A refused or unanswered request writes nothing. A change that is too long for the phone message [opens on a private page](#approve-a-long-change). An ask-first session also keeps approval in the agent tool. Claude asks on the named native write tool even under a broad saved allow, and the Codex reviewer checks the full command against the conversation. The launcher pins each Codex write server whole in the arguments to the agent tool, so a settings reload retains its command. Writers start under the bypass arguments the launcher sets for full permission, and each write still waits for the Home Assistant tap. They grant no standing write exception. Selected reads use their exact-command allow rules. `agy` workers register selected writers through a `0400` workspace plugin under `.agents/plugins/slop-service-actions/` with `--no-server` and a pinned `0400` `.agents/agy-settings.json`. Like Codex, `agy` exposes no per-session conversation ID at MCP startup and uses a sealed POSIX pipe channel. Because `agy` runs in `always-proceed` mode with shell-only command guards, its native write calls have no conversation-level intent layer and rely on mandatory Home Assistant approval. OpenCode has no service-action support yet (tracked in issue `#286`). Shell, module and standard wrapper invocations refuse delivered writes before credentials. The native adapter checks the identity of the agent tool, approval configuration and its input channel through macOS process APIs or Linux `/proc` and Unix peer credentials. Startup verifies the workspace state, pinned binary, process arguments and channel and immediately refuses a foreign or invalid launch record, allowing only the secret-free handshake before confirmation so agent tools can connect at launch. Every `run` call, read action and tier-two request waits briefly for confirmation and refuses unconfirmed or missing records. It executes only the fixed consumer and terminates it on cancellation or disconnect. On Linux the Codex and `agy` adapters seal their input pipe against a reopen through `/proc` and refuse to go on once any process opens it after the seal. Run `cargo test --locked -p slop --test secrets` after a change of agent tool or sandbox.

Use the selected native integration. It accepts only the registered write forms. A refusal before approval or a missing receipt must stop the write.

```text
jira-write        --create PROJECT --fields JSON_OBJECT_OR_ARRAY_OF_1_TO_3
                  --update KEYS --fields JSON_OBJECT --if-updated UPDATED,...
                  --comment KEYS --body TEXT --if-updated UPDATED,...
                  --transition KEYS --to TRANSITION_OR_STATUS_NAME --if-updated UPDATED,...
                  --link KEY --type LINK_TYPE --to-issue KEY --if-updated UPDATED,UPDATED
                  --change KEY --field description|environment|customfield_N --title SUMMARY
                    --changes JSON_ARRAY --if-updated UPDATED
confluence-write  --create-page PARENT_ID --pages '[{"title": T, "body": STORAGE}, ...]'
                  --update-page PAGE_IDS --body STORAGE --if-version N,...
                  --comment-page PAGE_IDS --body STORAGE --if-version N,...
                  --change-page PAGE_ID --title TITLE --changes JSON_ARRAY --if-version N
```

Each command names at most three tickets or pages, and one payload applies to all of them. More work means more commands, each approved on its own. The preview is a read of the targets plus the exact write command. Every form on an existing target carries the value each target had in that read, Jira's `updated` or the Confluence version number, one per target in target order. Before any write, the consumer reads every target again and refuses the whole command with `CONTENT_CHANGED` if one differs. Jira values compare at whole seconds, because the search behind `jira-read --issues` returns `updated` without milliseconds, so one batch read supplies every guard. A change made in the same second as the change the read saw is not detected. A Confluence update sends the next version number, so the server itself refuses a page that changed in between. Nothing retries.

`--create` takes the form project over `--fields.project`. `issuetype` and fields such as `parent` create sub-tasks or epics. `--transition --to` takes the exact name of an available transition or the exact name of its target status. The writer reads the available transitions of each ticket itself before it writes. Spaces and case must match. Exactly one transition must match, or the command returns `SELECTOR_UNAVAILABLE` before any write. A transition that matches both names counts once. `jira-read --transitions KEY` lists the names that `--to` takes at present. The writer sends no fields with a move, so Jira refuses one that requires a field without a default. `--link A --type Blocks --to-issue B` means A blocks B. `--update-page` preserves the title. All arguments of one command together accept up to 32768 characters, including newlines and tabs. The approval shows the whole command, or for `--change` and `--change-page` the exact old and new text. A request of more than 3500 bytes [opens on a private page](#approve-a-long-change), which holds up to 65536 bytes. To edit a long page or field, use an exact change. Hand other writes that are too long to the operator. The browser is no way around the limit. Deletion is unsupported.

### Change an exact piece of text

`--change-page` and `--change` replace one exact text and leave every other byte of the page or field alone. The operator approves only the old and the new text. After the tap the writer reads the page again, finds the place, builds the full text, sends it and reads it back. The same form serves a paragraph, a heading, a list line, a table cell, a row and a section. `--changes` is a JSON array of 1 to 20 changes on the same page or field. One approval covers one page or ticket.

```json
[{"in": ["<h2>Plan</h2>", "<td>Server one</td>"], "old": "<td>open</td>", "new": "<td>done</td>"}]
```

- `old` and `new` are exact source text as the read returned it, Confluence storage markup or Jira wiki markup, including entities and line breaks.
- An empty `new` removes `old`. An empty `old` inserts `new` directly behind the text in `after`.
- `after` is optional otherwise. It names the text directly before `old`, and it stays.
- `in` is optional. Use it when the text is there more than once. Each entry is a text that is there once, and narrows the search to its table row, its list line or the section of its heading. The approval shows it.
- `--title` is the title of the page or the summary of the ticket. The approval shows it, and the writer compares it after the tap.

Try the change before you ask for approval. Read the page or ticket with `--page` or `--issue`, write the input of the `run` tool to a file in the workspace as `{"reason": ..., "args": [...]}` and run the check with the `result_file` of that read. It uses no credential, contacts nobody and sends no request to the phone. It does the same search, measures the real message and prints it as `phone`. A change that is too long for the phone comes back as `page` with the text of its private page. `CHECK_PASS` means that the change fits the page or ticket as it was read and that the approval can show it. The check does not ask the decision board. The writer repeats every check after the tap.

```text
ikarus action confluence-write --check RESULT_FILE ASK_FILE
ikarus action jira-write --check RESULT_FILE ASK_FILE
```

Each of these reasons means that nothing was sent.

| Reason | What to do |
| --- | --- |
| `CONTENT_CHANGED` | The page or ticket was saved since the read. Read it again. |
| `TITLE_DIFFERS` | The title is not the one in the command. Check that it is the right page. |
| `TEXT_NOT_FOUND`, `CONTEXT_NOT_FOUND` | Copy the text exactly from the read. |
| `TEXT_NOT_UNIQUE` | Name the heading, row or list line in `in`, or take a longer `old`. |
| `CONTEXT_UNUSABLE` | The text in `in` is not in a heading, row or list line. |
| `CHANGE_CUTS_MARKUP` | The change holds only one end of a link, comment mark, macro, row or other element. Take the whole element or only text inside it. In a ticket it also means that text the approval does not show would become part of a heading, list line or row, or that a macro such as `{info}` would stay without its end. |
| `TABLE_ROW_UNEVEN` | A row would get another width than before, or a new row another width than the row next to it. Merged cells count with their full width. A new column needs a new whole table. |
| `CHANGES_OVERLAP` | Two changes touch the same place. Join them. |
| `NEW_TEXT_INCOMPLETE` | The new text opens or closes markup that it does not hold completely, or has a bare `<` or `&`. |
| `TEXT_UNREADABLE` | The page has markup that the writer cannot follow. |
| `FIELD_IS_NOT_TEXT` | The field is empty or holds no text. |
| `request exceeds page limit` | The change is longer than its private page may hold. Take a shorter `old` with `after` or `in`, or make several approved changes. The check calls it `MESSAGE_TOO_LONG` with `limit`. |
| `the decision board is unreachable, nothing was sent` | The page needs the board. Take a change that fits the phone, or wait until the board is back. |
| `the decision board cannot show this change, nothing was sent` | The board is older than this program, has no pinned phone or holds 16 waiting pages already. |
| `the approval page is gone, nothing was sent` | The board started again or forgot the page. Ask again. |
| `the approval page does not answer, nothing was sent` | Three looks at the page in a row failed. Ask again when the board is back. |

The receipt names in `read_back` whether the page now holds exactly the sent text, holds another text or could not be read. In the second case `differs` lists up to ten places with the sent and the found text, because a server may rewrite markup when it saves. In all three cases the change was sent. Never send it again by yourself. Read the page and tell the operator what you see.

Confluence itself refuses a page that was saved between the last look and the sending. The command then ends with `WRITE_INCOMPLETE` and `HTTP_STATUS_REFUSED`, and the page is unchanged. Jira has no such lock. The writer compares `updated` directly before it sends, so a save in that short moment is overwritten, as with `--update`.

The approval message shows each text on its own line. A text with line breaks, outer spaces or invisible characters appears as `Old (JSON)` or `New (JSON)` with escapes, so no text can look like another line of the message. The same holds for the reason and for the command line of the other forms.

### Approve a long change

A write whose message needs more than 3500 bytes shows its text on a private page of the [decision board](board.md) in remote mode. The phone message then holds only the address of the page, the reason, the session, the host, the form and its target, the secret references and the directory. Open the address in the browser of the phone, or press the line of the change in Decisions in the Star Map. Read the text and press yes or no at the end of the page.

The page shows every line that a longer message would show. The old and the new text stand one after the other. A form without lines of its own shows each argument on its own line. The page is plain text, runs nothing and loads nothing. In a text with `(JSON)` each marked line break also starts a new line.

- One yes sends one change once. It counts only for the exact text on the page, the exact command, the target and the session that asked. The writer compares the SHA-256 of all of them after the yes and then does every check of a short change, such as `CONTENT_CHANGED`.
- Only the page takes the yes. Approve in the phone message sends nothing, and the writer goes on waiting for the page. Deny in the phone message ends the request.
- The page and its text end with the answer, with the end of the request or after 30 minutes. The board keeps them in memory alone, so a restart of the board ends them too.
- A page holds up to 65536 bytes as JSON. The board keeps up to 16 pages at a time.

[Board access](board-access.md#pages-for-long-changes) says who can open the page and names its limits. Both sides need this function. A writer from before it stops a long change with `request exceeds notification limit`, whatever the board can do. A newer writer with an older board stops with `the decision board cannot show this change, nothing was sent`.

### Permissions and results

`--permissions` performs a read. You can run `ikarus action jira-read --permissions PROJECT` or `ikarus action confluence-read --permissions PAGE_ID` without write approval. Both commands return the provider's answer unchanged under `data`. For Jira, that is the `mypermissions` answer for the project. For Confluence, it is the page's restrictions by operation. That result does not prove that the account can update the page.

Success is `JIRA_WRITE_PASS` or `CONFLUENCE_WRITE_PASS` with one `written` line per write, naming the target, any created key or ID, the new `updated` or version and the SHA-256 of the exact request body. A write whose new version cannot be read afterwards keeps its line with `version_unconfirmed` naming the failure. A failure after an earlier write in the same command returns `WRITE_INCOMPLETE` with the lines of the writes made and the failing target, and exits nonzero. A failed request with an `HTTP_` code changed nothing. Any other code, such as `REQUEST_TIMEOUT`, leaves that target uncertain, so read it before deciding anything. Record every line in the session notes, since the consumer keeps no record. A mistaken batch is corrected from those lines with new approved writes over the same targets.

## While a write waits

A write waits up to 30 minutes for the tap. Claude Code moves a call that takes longer than about two minutes to the background and says so. The write is then neither finished nor failed. Its result comes by itself as the result of the same call, and until then the worker finds it under the task number in that notice. The description of the tool and the working agreement both say this.

Never send the write a second time meanwhile. The writer refuses every further request with `WRITE_WAITING` and does not send it, and the first one goes on. When the agent tool cancels the first call or ends, the writer stops it and writes nothing without a tap.

## Startup check

The launch starts each selected writer [once before it opens the worker](launcher-native.md#native-write-startup) and names the cause when one does not start. The check shows that the settings, the features and the workspace fit. It does not show that the credentials work, and it gives no authority to write. The writer itself checks its agent tool, the complete server settings and the approval settings again at its real start and before each write.
