# Each command of Ikarus and of the app in one table

The program prints this page with `ikarus commands --table`. Do not edit it by hand. [All commands](commands.md) explains our own ones, and `ikarus app <words> --help` those of the app.

- **Command** works in a terminal of Ikarus. In a terminal of Orca only the old way of a command of the app works.
- **From** says whose command it is, ours or the one of the app.
- **Yes** says who has to agree before an agent runs it, by the delivered rules. A session with full permission is asked less.
- **Old way goes** names the issue that brings a new way. The old one goes only after the new one has passed the same tests. Without a number it stays.

| Command | From | Old way | Computer | Yes | Old way goes |
| --- | --- | --- | --- | --- | --- |
| `ikarus account add` | app | `orca account add` | Mac, Linux | as your agent program is set | stays |
| `ikarus account list` | app | `orca account list` | Mac, Linux | as your agent program is set | stays |
| `ikarus account rm` | app | `orca account rm` | Mac, Linux | as your agent program is set | stays |
| `ikarus account select` | app | `orca account select` | Mac, Linux | as your agent program is set | stays |
| `ikarus account status` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus account stop` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus action asc-read` | ikarus | the same | Mac, Linux | nobody | stays |
| `ikarus action confluence-read` | ikarus | the same | Mac, Linux | nobody | stays |
| `ikarus action confluence-write` | ikarus | the same | Mac, Linux | you, for each one | stays |
| `ikarus action jira-read` | ikarus | the same | Mac, Linux | nobody | stays |
| `ikarus action jira-write` | ikarus | the same | Mac, Linux | you, for each one | stays |
| `ikarus agent hooks off` | app | `orca agent hooks off` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent hooks on` | app | `orca agent hooks on` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent hooks prepare-codex` | app | `orca agent hooks prepare-codex` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent hooks status` | app | `orca agent hooks status` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent installed` | app | `orca agent installed` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent launch` | app | `orca agent launch` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent list` | app | `orca agent list` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent models` | app | `orca agent models` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent read` | app | `orca agent read` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent send` | app | `orca agent send` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent show` | app | `orca agent show` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent wait` | app | `orca agent wait` | Mac, Linux | as your agent program is set | stays |
| `ikarus agent-context` | app | `orca agent-context` | Mac, Linux | as your agent program is set | stays |
| `ikarus artifacts delete` | app | `orca artifacts delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus artifacts list` | app | `orca artifacts list` | Mac, Linux | as your agent program is set | stays |
| `ikarus artifacts share` | app | `orca artifacts share` | Mac, Linux | as your agent program is set | stays |
| `ikarus artifacts unshare` | app | `orca artifacts unshare` | Mac, Linux | as your agent program is set | stays |
| `ikarus artifacts update` | app | `orca artifacts update` | Mac, Linux | as your agent program is set | stays |
| `ikarus auth login` | app | `orca auth login` | Mac, Linux | as your agent program is set | stays |
| `ikarus auth logout` | app | `orca auth logout` | Mac, Linux | as your agent program is set | stays |
| `ikarus auth status` | app | `orca auth status` | Mac, Linux | as your agent program is set | stays |
| `ikarus authenticator approve` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus authenticator code` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus automations cancel-run` | app | `orca automations cancel-run` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations create` | app | `orca automations create` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations edit` | app | `orca automations edit` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations list` | app | `orca automations list` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations remove` | app | `orca automations remove` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations run` | app | `orca automations run` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations runs` | app | `orca automations runs` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations show` | app | `orca automations show` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations trigger-options` | app | `orca automations trigger-options` | Mac, Linux | as your agent program is set | stays |
| `ikarus automations watch-pr` | app | `orca automations watch-pr` | Mac, Linux | as your agent program is set | stays |
| `ikarus board list` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus board pickup` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus board post` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus board start` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus board status` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus board stop` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus board withdraw` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus bot asks` | app | `orca bot asks` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot chats` | app | `orca bot chats` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot chats close` | app | `orca bot chats close` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot chats open` | app | `orca bot chats open` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot composio events` | app | `orca bot composio events` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot composio setup` | app | `orca bot composio setup` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot connectors` | app | `orca bot connectors` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot create` | app | `orca bot create` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup answer` | app | `orca bot google-setup answer` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup done` | app | `orca bot google-setup done` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup fail` | app | `orca bot google-setup fail` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup need-user` | app | `orca bot google-setup need-user` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup set` | app | `orca bot google-setup set` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup show` | app | `orca bot google-setup show` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup start` | app | `orca bot google-setup start` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot google-setup step` | app | `orca bot google-setup step` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot import done` | app | `orca bot import done` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot import plan` | app | `orca bot import plan` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot import read` | app | `orca bot import read` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot import sources` | app | `orca bot import sources` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item add` | app | `orca bot item add` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item cancel` | app | `orca bot item cancel` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item comment` | app | `orca bot item comment` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item done` | app | `orca bot item done` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item link` | app | `orca bot item link` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item list` | app | `orca bot item list` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item reassign` | app | `orca bot item reassign` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item set` | app | `orca bot item set` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot item show` | app | `orca bot item show` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot list` | app | `orca bot list` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot look-around set` | app | `orca bot look-around set` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot memory forget` | app | `orca bot memory forget` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot new-chat` | app | `orca bot new-chat` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot post` | app | `orca bot post` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot reply` | app | `orca bot reply` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot set` | app | `orca bot set` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot suggest` | app | `orca bot suggest` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot tools` | app | `orca bot tools` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot tools add` | app | `orca bot tools add` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot tools connect` | app | `orca bot tools connect` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot tools rm` | app | `orca bot tools rm` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot work forget` | app | `orca bot work forget` | Mac, Linux | as your agent program is set | stays |
| `ikarus bot work list` | app | `orca bot work list` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser back` | app | `orca browser back` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser capture start` | app | `orca browser capture start` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser capture stop` | app | `orca browser capture stop` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser check` | app | `orca browser check` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser clear` | app | `orca browser clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser click` | app | `orca browser click` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser clipboard read` | app | `orca browser clipboard read` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser clipboard write` | app | `orca browser clipboard write` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser console` | app | `orca browser console` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser cookie delete` | app | `orca browser cookie delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser cookie get` | app | `orca browser cookie get` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser cookie import` | app | `orca browser cookie import` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser cookie refresh` | app | `orca browser cookie refresh` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser cookie set` | app | `orca browser cookie set` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser cookie sources` | app | `orca browser cookie sources` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser dblclick` | app | `orca browser dblclick` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser dialog accept` | app | `orca browser dialog accept` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser dialog dismiss` | app | `orca browser dialog dismiss` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser download` | app | `orca browser download` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser drag` | app | `orca browser drag` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser eval` | app | `orca browser eval` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser exec` | app | `orca browser exec` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser extension list` | app | `orca browser extension list` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser extension reload` | app | `orca browser extension reload` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser fill` | app | `orca browser fill` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser find` | app | `orca browser find` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser focus` | app | `orca browser focus` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser forward` | app | `orca browser forward` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser full-screenshot` | app | `orca browser full-screenshot` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser geolocation` | app | `orca browser geolocation` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser get` | app | `orca browser get` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser goto` | app | `orca browser goto` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser highlight` | app | `orca browser highlight` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser hover` | app | `orca browser hover` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser identity get` | app | `orca browser identity get` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser identity set` | app | `orca browser identity set` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser inserttext` | app | `orca browser inserttext` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser intercept disable` | app | `orca browser intercept disable` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser intercept enable` | app | `orca browser intercept enable` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser intercept list` | app | `orca browser intercept list` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser is` | app | `orca browser is` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser keypress` | app | `orca browser keypress` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser mouse click` | app | `orca browser mouse click` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser mouse down` | app | `orca browser mouse down` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser mouse move` | app | `orca browser mouse move` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser mouse up` | app | `orca browser mouse up` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser mouse wheel` | app | `orca browser mouse wheel` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser network` | app | `orca browser network` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser pdf` | app | `orca browser pdf` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser reload` | app | `orca browser reload` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser screenshot` | app | `orca browser screenshot` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser scroll` | app | `orca browser scroll` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser scrollintoview` | app | `orca browser scrollintoview` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser select` | app | `orca browser select` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser select-all` | app | `orca browser select-all` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser set credentials` | app | `orca browser set credentials` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser set device` | app | `orca browser set device` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser set headers` | app | `orca browser set headers` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser set media` | app | `orca browser set media` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser set offline` | app | `orca browser set offline` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser snapshot` | app | `orca browser snapshot` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser storage local clear` | app | `orca browser storage local clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser storage local get` | app | `orca browser storage local get` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser storage local set` | app | `orca browser storage local set` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser storage session clear` | app | `orca browser storage session clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser storage session get` | app | `orca browser storage session get` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser storage session set` | app | `orca browser storage session set` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab annotations` | app | `orca browser tab annotations` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab close` | app | `orca browser tab close` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab create` | app | `orca browser tab create` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab current` | app | `orca browser tab current` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab list` | app | `orca browser tab list` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile clone` | app | `orca browser tab profile clone` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile create` | app | `orca browser tab profile create` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile delete` | app | `orca browser tab profile delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile list` | app | `orca browser tab profile list` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile set` | app | `orca browser tab profile set` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile set-default` | app | `orca browser tab profile set-default` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile show` | app | `orca browser tab profile show` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab profile use-default` | app | `orca browser tab profile use-default` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab show` | app | `orca browser tab show` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser tab switch` | app | `orca browser tab switch` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser type` | app | `orca browser type` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser uncheck` | app | `orca browser uncheck` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser upload` | app | `orca browser upload` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser viewport` | app | `orca browser viewport` | Mac, Linux | as your agent program is set | stays |
| `ikarus browser wait` | app | `orca browser wait` | Mac, Linux | as your agent program is set | stays |
| `ikarus calendar create` | app | `orca calendar create` | Mac, Linux | as your agent program is set | stays |
| `ikarus calendar delete` | app | `orca calendar delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus calendar get` | app | `orca calendar get` | Mac, Linux | as your agent program is set | stays |
| `ikarus calendar list` | app | `orca calendar list` | Mac, Linux | as your agent program is set | stays |
| `ikarus calendar respond` | app | `orca calendar respond` | Mac, Linux | as your agent program is set | stays |
| `ikarus calendar suggest-time` | app | `orca calendar suggest-time` | Mac, Linux | as your agent program is set | stays |
| `ikarus calendar update` | app | `orca calendar update` | Mac, Linux | as your agent program is set | stays |
| `ikarus candidate freeze` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus candidate status` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus candidate verify-commit` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus chat rename` | app | `orca chat rename` | Mac, Linux | as your agent program is set | stays |
| `ikarus chat-app find` | app | `orca chat-app find` | Mac, Linux | as your agent program is set | stays |
| `ikarus chat-app post` | app | `orca chat-app post` | Mac, Linux | as your agent program is set | stays |
| `ikarus check` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus ci rerun` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus ci watch` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus claims backlog` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus claims close` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus claims inspect` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus claims reconcile` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus claims release` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus claude-teams` | app | `orca claude-teams` | Mac, Linux | as your agent program is set | stays |
| `ikarus codex-plugin check` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus codex-plugin sync` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus collect` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus commands` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus computer capabilities` | app | `orca computer capabilities` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer click` | app | `orca computer click` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer drag` | app | `orca computer drag` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer get-app-state` | app | `orca computer get-app-state` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer hotkey` | app | `orca computer hotkey` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer launch-app` | app | `orca computer launch-app` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer list-apps` | app | `orca computer list-apps` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer list-windows` | app | `orca computer list-windows` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer paste-text` | app | `orca computer paste-text` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer perform-secondary-action` | app | `orca computer perform-secondary-action` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer permissions` | app | `orca computer permissions` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer press-key` | app | `orca computer press-key` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer scroll` | app | `orca computer scroll` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer set-value` | app | `orca computer set-value` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer type-text` | app | `orca computer type-text` | Mac, Linux | as your agent program is set | stays |
| `ikarus computer wait` | app | `orca computer wait` | Mac, Linux | as your agent program is set | stays |
| `ikarus config check` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus config show` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus contacts find` | app | `orca contacts find` | Mac, Linux | as your agent program is set | stays |
| `ikarus deliver` | ikarus | the same | Mac, Linux | you, by the permission of the session | stays |
| `ikarus diagnostics memory` | app | `orca diagnostics memory` | Mac, Linux | as your agent program is set | stays |
| `ikarus discord read` | app | `orca discord read` | Mac, Linux | as your agent program is set | stays |
| `ikarus dispatch` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus docs append` | app | `orca docs append` | Mac, Linux | as your agent program is set | stays |
| `ikarus docs comment` | app | `orca docs comment` | Mac, Linux | as your agent program is set | stays |
| `ikarus docs create` | app | `orca docs create` | Mac, Linux | as your agent program is set | stays |
| `ikarus docs read` | app | `orca docs read` | Mac, Linux | as your agent program is set | stays |
| `ikarus docs replace` | app | `orca docs replace` | Mac, Linux | as your agent program is set | stays |
| `ikarus doctor` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus drive list` | app | `orca drive list` | Mac, Linux | as your agent program is set | stays |
| `ikarus drive mkdir` | app | `orca drive mkdir` | Mac, Linux | as your agent program is set | stays |
| `ikarus drive move` | app | `orca drive move` | Mac, Linux | as your agent program is set | stays |
| `ikarus drive read` | app | `orca drive read` | Mac, Linux | as your agent program is set | stays |
| `ikarus drive search` | app | `orca drive search` | Mac, Linux | as your agent program is set | stays |
| `ikarus drive share` | app | `orca drive share` | Mac, Linux | as your agent program is set | stays |
| `ikarus drive upload` | app | `orca drive upload` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator attach` | app | `orca emulator attach` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator ax` | app | `orca emulator ax` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator button` | app | `orca emulator button` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator close-tab` | app | `orca emulator close-tab` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator devices` | app | `orca emulator devices` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator exec` | app | `orca emulator exec` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator gesture` | app | `orca emulator gesture` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator install` | app | `orca emulator install` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator key` | app | `orca emulator key` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator kill` | app | `orca emulator kill` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator launch` | app | `orca emulator launch` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator list` | app | `orca emulator list` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator logcat` | app | `orca emulator logcat` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator open-url` | app | `orca emulator open-url` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator permissions` | app | `orca emulator permissions` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator rotate` | app | `orca emulator rotate` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator screenshot` | app | `orca emulator screenshot` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator shake` | app | `orca emulator shake` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator shutdown` | app | `orca emulator shutdown` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator tabs` | app | `orca emulator tabs` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator tap` | app | `orca emulator tap` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator type` | app | `orca emulator type` | Mac, Linux | as your agent program is set | stays |
| `ikarus emulator wait` | app | `orca emulator wait` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment add` | app | `orca environment add` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment cancel-stop` | app | `orca environment cancel-stop` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment forget` | app | `orca environment forget` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment list` | app | `orca environment list` | Mac, Linux | nobody | stays |
| `ikarus environment recover` | app | `orca environment recover` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment rm` | app | `orca environment rm` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment rollback` | app | `orca environment rollback` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment show` | app | `orca environment show` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment status` | app | `orca environment status` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment stop` | app | `orca environment stop` | Mac, Linux | as your agent program is set | stays |
| `ikarus environment update` | app | `orca environment update` | Mac, Linux | as your agent program is set | stays |
| `ikarus file diff` | app | `orca file diff` | Mac, Linux | as your agent program is set | stays |
| `ikarus file open` | app | `orca file open` | Mac, Linux | as your agent program is set | stays |
| `ikarus file open-changed` | app | `orca file open-changed` | Mac, Linux | as your agent program is set | stays |
| `ikarus flow` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus fork check` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus fork import` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus fork verify` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail archive` | app | `orca gmail archive` | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail draft` | app | `orca gmail draft` | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail label` | app | `orca gmail label` | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail mark-read` | app | `orca gmail mark-read` | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail read` | app | `orca gmail read` | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail search` | app | `orca gmail search` | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail send` | app | `orca gmail send` | Mac, Linux | as your agent program is set | stays |
| `ikarus gmail trash-draft` | app | `orca gmail trash-draft` | Mac, Linux | as your agent program is set | stays |
| `ikarus google bot` | app | `orca google bot` | Mac, Linux | as your agent program is set | stays |
| `ikarus google client export` | app | `orca google client export` | Mac, Linux | as your agent program is set | stays |
| `ikarus google client import` | app | `orca google client import` | Mac, Linux | as your agent program is set | stays |
| `ikarus google connect` | app | `orca google connect` | Mac, Linux | as your agent program is set | stays |
| `ikarus google default` | app | `orca google default` | Mac, Linux | as your agent program is set | stays |
| `ikarus google disconnect` | app | `orca google disconnect` | Mac, Linux | as your agent program is set | stays |
| `ikarus google status` | app | `orca google status` | Mac, Linux | as your agent program is set | stays |
| `ikarus hologram build` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus hologram cleanup` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus hologram publish` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus hologram receive` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus hologram shots` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus hook agy-guard` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus hook guard` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus hook notice` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus hook state` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus hook turn-end` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus host list` | app | `orca host list` | Mac, Linux | as your agent program is set | stays |
| `ikarus host name` | app | `orca host name` | Mac, Linux | as your agent program is set | stays |
| `ikarus host rm` | app | `orca host rm` | Mac, Linux | as your agent program is set | stays |
| `ikarus improve run` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus improve settle` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus improve status` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus improve suite` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus install` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus install clean` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus install drift` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus jira assignee clear` | app | `orca jira assignee clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira assignee list` | app | `orca jira assignee list` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira assignee set` | app | `orca jira assignee set` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira comment add` | app | `orca jira comment add` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira comment list` | app | `orca jira comment list` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira connection` | app | `orca jira connection` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira create` | app | `orca jira create` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira issue` | app | `orca jira issue` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira label add` | app | `orca jira label add` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira label rm` | app | `orca jira label rm` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira label set` | app | `orca jira label set` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira list` | app | `orca jira list` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira priority clear` | app | `orca jira priority clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira priority list` | app | `orca jira priority list` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira priority set` | app | `orca jira priority set` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira project fields` | app | `orca jira project fields` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira project list` | app | `orca jira project list` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira project types` | app | `orca jira project types` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira search` | app | `orca jira search` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira status list` | app | `orca jira status list` | Mac, Linux | as your agent program is set | stays |
| `ikarus jira status set` | app | `orca jira status set` | Mac, Linux | as your agent program is set | stays |
| `ikarus kickoff check` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus kickoff rules` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus lark attach` | app | `orca lark attach` | Mac, Linux | as your agent program is set | stays |
| `ikarus lark delete` | app | `orca lark delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus lark edit` | app | `orca lark edit` | Mac, Linux | as your agent program is set | stays |
| `ikarus lark find` | app | `orca lark find` | Mac, Linux | as your agent program is set | stays |
| `ikarus lark pin` | app | `orca lark pin` | Mac, Linux | as your agent program is set | stays |
| `ikarus lark post` | app | `orca lark post` | Mac, Linux | as your agent program is set | stays |
| `ikarus lark react` | app | `orca lark react` | Mac, Linux | as your agent program is set | stays |
| `ikarus lark read` | app | `orca lark read` | Mac, Linux | as your agent program is set | stays |
| `ikarus launch` | ikarus | the same | Mac, Linux | as your agent program is set | #683 |
| `ikarus linear assignee clear` | app | `orca linear assignee clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear assignee set` | app | `orca linear assignee set` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear attach` | app | `orca linear attach` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear comment add` | app | `orca linear comment add` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear comment delete` | app | `orca linear comment delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear comment edit` | app | `orca linear comment edit` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear connect` | app | `orca linear connect` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear create` | app | `orca linear create` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear due-date clear` | app | `orca linear due-date clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear due-date set` | app | `orca linear due-date set` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear estimate clear` | app | `orca linear estimate clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear estimate set` | app | `orca linear estimate set` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear issue` | app | `orca linear issue` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear label add` | app | `orca linear label add` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear label remove` | app | `orca linear label remove` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear label set` | app | `orca linear label set` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear list` | app | `orca linear list` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear list-issues` | app | `orca linear list-issues` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear priority clear` | app | `orca linear priority clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear priority set` | app | `orca linear priority set` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear project list` | app | `orca linear project list` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear relation add` | app | `orca linear relation add` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear relation remove` | app | `orca linear relation remove` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear save-issue` | app | `orca linear save-issue` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear search` | app | `orca linear search` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear status set` | app | `orca linear status set` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear team labels` | app | `orca linear team labels` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear team list` | app | `orca linear team list` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear team members` | app | `orca linear team members` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear team states` | app | `orca linear team states` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear view issues` | app | `orca linear view issues` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear view list` | app | `orca linear view list` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear view projects` | app | `orca linear view projects` | Mac, Linux | as your agent program is set | stays |
| `ikarus linear view show` | app | `orca linear view show` | Mac, Linux | as your agent program is set | stays |
| `ikarus login check` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus login close` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus login code` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus login fill` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus login run` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus login start` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mail bot-ask-board` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus mail bot-clear-push` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus mail bot-reply` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus mail send` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus mainframe adopt` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe commit` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe drive-sync` | ikarus | the same | Linux | as your agent program is set | stays |
| `ikarus mainframe init` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe lint` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe log` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe obsidian` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe place` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe questions` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe search` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe status` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe sweep` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe sync` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mainframe todos` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus mcp connect` | app | `orca mcp connect` | Mac, Linux | as your agent program is set | stays |
| `ikarus mcp env` | app | `orca mcp env` | Mac, Linux | as your agent program is set | stays |
| `ikarus mcp exec` | app | `orca mcp exec` | Mac, Linux | as your agent program is set | stays |
| `ikarus mcp list` | app | `orca mcp list` | Mac, Linux | as your agent program is set | stays |
| `ikarus meter census` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus meter run` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus meter startup` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus meter usage` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus node drain` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus node gc` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus node handback` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus node schedule` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus node server-gc` | ikarus | the same | Linux | as your agent program is set | stays |
| `ikarus node status` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus node takeover` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus node units` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus onboard` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus op desktop` | ikarus | the same | Mac, Linux | you | stays |
| `ikarus op metadata` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus op run` | ikarus | the same | Mac, Linux | depends on the words after it | stays |
| `ikarus op tier-two` | ikarus | the same | Mac, Linux | you, on your phone | stays |
| `ikarus open` | app | `orca open` | Mac, Linux | as your agent program is set | stays |
| `ikarus open-url` | app | `orca open-url` | Mac, Linux | as your agent program is set | stays |
| `ikarus opencode start` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration approve` | app | `orca orchestration approve` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration ask` | app | `orca orchestration ask` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration brief` | app | `orca orchestration brief` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration check`, `ikarus mail check` | app | `orca orchestration check` | Mac, Linux | nobody | stays |
| `ikarus orchestration deny` | app | `orca orchestration deny` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration dispatch` | app | `orca orchestration dispatch` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration dispatch-show` | app | `orca orchestration dispatch-show` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration gate-create` | app | `orca orchestration gate-create` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration gate-list` | app | `orca orchestration gate-list` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration gate-resolve` | app | `orca orchestration gate-resolve` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration inbox`, `ikarus mail inbox` | app | `orca orchestration inbox` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration reply`, `ikarus mail reply` | app | `orca orchestration reply` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration request-show` | app | `orca orchestration request-show` | Mac, Linux | nobody | stays |
| `ikarus orchestration reset` | app | `orca orchestration reset` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration run-create` | app | `orca orchestration run-create` | Mac, Linux | nobody | stays |
| `ikarus orchestration run-current` | app | `orca orchestration run-current` | Mac, Linux | nobody | stays |
| `ikarus orchestration run-list` | app | `orca orchestration run-list` | Mac, Linux | nobody | stays |
| `ikarus orchestration run-show` | app | `orca orchestration run-show` | Mac, Linux | nobody | stays |
| `ikarus orchestration run-use` | app | `orca orchestration run-use` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration send` | app | `orca orchestration send` | Mac, Linux | nobody | stays |
| `ikarus orchestration task-create` | app | `orca orchestration task-create` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration task-list` | app | `orca orchestration task-list` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration task-update` | app | `orca orchestration task-update` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-abandon`, `ikarus worker abandon` | app | `orca orchestration worker-abandon` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-keep-open`, `ikarus worker keep-open` | app | `orca orchestration worker-keep-open` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-list`, `ikarus worker list` | app | `orca orchestration worker-list` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-read`, `ikarus worker read` | app | `orca orchestration worker-read` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-release`, `ikarus worker release` | app | `orca orchestration worker-release` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-retain`, `ikarus worker retain` | app | `orca orchestration worker-retain` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-show`, `ikarus worker show` | app | `orca orchestration worker-show` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-start`, `ikarus worker start` | app | `orca orchestration worker-start` | Mac, Linux | as your agent program is set | stays |
| `ikarus orchestration worker-stop`, `ikarus worker stop` | app | `orca orchestration worker-stop` | Mac, Linux | as your agent program is set | stays |
| `ikarus pair` | app | `orca pair` | Mac, Linux | as your agent program is set | stays |
| `ikarus pair devices` | app | `orca pair devices` | Mac, Linux | as your agent program is set | stays |
| `ikarus pair mobile` | app | `orca pair mobile` | Mac, Linux | as your agent program is set | stays |
| `ikarus pair revoke` | app | `orca pair revoke` | Mac, Linux | as your agent program is set | stays |
| `ikarus plots declare` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus plots list` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus plots show` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin catalog add` | app | `orca plugin catalog add` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin catalog list` | app | `orca plugin catalog list` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin catalog rm` | app | `orca plugin catalog rm` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin check` | app | `orca plugin check` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin create` | app | `orca plugin create` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev emit` | app | `orca plugin dev emit` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev hook` | app | `orca plugin dev hook` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev inspect` | app | `orca plugin dev inspect` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev load` | app | `orca plugin dev load` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev reload` | app | `orca plugin dev reload` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev request` | app | `orca plugin dev request` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev unload` | app | `orca plugin dev unload` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin dev watch` | app | `orca plugin dev watch` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin disable` | app | `orca plugin disable` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin enable` | app | `orca plugin enable` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin inspect` | app | `orca plugin inspect` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin install` | app | `orca plugin install` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin list` | app | `orca plugin list` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin logs` | app | `orca plugin logs` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin open` | app | `orca plugin open` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin release-entry` | app | `orca plugin release-entry` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin restart` | app | `orca plugin restart` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin shot` | app | `orca plugin shot` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin system off` | app | `orca plugin system off` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin system on` | app | `orca plugin system on` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin test` | app | `orca plugin test` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin types` | app | `orca plugin types` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin uninstall` | app | `orca plugin uninstall` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin update` | app | `orca plugin update` | Mac, Linux | as your agent program is set | stays |
| `ikarus plugin validate` | app | `orca plugin validate` | Mac, Linux | as your agent program is set | stays |
| `ikarus ports` | app | `orca ports` | Mac, Linux | as your agent program is set | stays |
| `ikarus profile state exports` | app | `orca profile state exports` | Mac, Linux | as your agent program is set | stays |
| `ikarus profile state rollback` | app | `orca profile state rollback` | Mac, Linux | as your agent program is set | stays |
| `ikarus project list` | app | `orca project list` | Mac, Linux | as your agent program is set | stays |
| `ikarus project setup-clone` | app | `orca project setup-clone` | Mac, Linux | as your agent program is set | stays |
| `ikarus project setup-create` | app | `orca project setup-create` | Mac, Linux | as your agent program is set | stays |
| `ikarus project setup-delete` | app | `orca project setup-delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus project setup-existing-folder` | app | `orca project setup-existing-folder` | Mac, Linux | as your agent program is set | stays |
| `ikarus project setup-update` | app | `orca project setup-update` | Mac, Linux | as your agent program is set | stays |
| `ikarus project setups` | app | `orca project setups` | Mac, Linux | as your agent program is set | stays |
| `ikarus prompt answer` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus prompt show` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus quality` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus receive` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus redispatch bot` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus redispatch inspect` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus redispatch stall` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus redispatch verify` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus reference add` | app | `orca reference add` | Mac, Linux | as your agent program is set | stays |
| `ikarus reference find` | app | `orca reference find` | Mac, Linux | as your agent program is set | stays |
| `ikarus reference list` | app | `orca reference list` | Mac, Linux | as your agent program is set | stays |
| `ikarus reference remove` | app | `orca reference remove` | Mac, Linux | as your agent program is set | stays |
| `ikarus render` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus repo add` | app | `orca repo add` | Mac, Linux | as your agent program is set | stays |
| `ikarus repo hide` | app | `orca repo hide` | Mac, Linux | as your agent program is set | stays |
| `ikarus repo list` | app | `orca repo list` | Mac, Linux | nobody | stays |
| `ikarus repo search-refs` | app | `orca repo search-refs` | Mac, Linux | as your agent program is set | stays |
| `ikarus repo set` | app | `orca repo set` | Mac, Linux | as your agent program is set | stays |
| `ikarus repo set-base-ref` | app | `orca repo set-base-ref` | Mac, Linux | as your agent program is set | stays |
| `ikarus repo show` | app | `orca repo show` | Mac, Linux | as your agent program is set | stays |
| `ikarus repo unhide` | app | `orca repo unhide` | Mac, Linux | as your agent program is set | stays |
| `ikarus review council` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus review run` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus search` | app | `orca search` | Mac, Linux | as your agent program is set | stays |
| `ikarus serve` | app | `orca serve` | Mac, Linux | as your agent program is set | stays |
| `ikarus serve board` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus serve board-notify` | ikarus | the same | Linux | as your agent program is set | #686 |
| `ikarus serve board-request` | ikarus | the same | Mac, Linux | as your agent program is set | #686 |
| `ikarus serve grove` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus serve holodeck` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus serve ikarus` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus serve reset-identity` | app | `orca serve reset-identity` | Mac, Linux | as your agent program is set | stays |
| `ikarus serve restore resume` | app | `orca serve restore resume` | Mac, Linux | as your agent program is set | stays |
| `ikarus serve service install` | app | `orca serve service install` | Mac, Linux | as your agent program is set | stays |
| `ikarus serve service status` | app | `orca serve service status` | Mac, Linux | as your agent program is set | stays |
| `ikarus serve service uninstall` | app | `orca serve service uninstall` | Mac, Linux | as your agent program is set | stays |
| `ikarus sheets append` | app | `orca sheets append` | Mac, Linux | as your agent program is set | stays |
| `ikarus sheets create` | app | `orca sheets create` | Mac, Linux | as your agent program is set | stays |
| `ikarus sheets read` | app | `orca sheets read` | Mac, Linux | as your agent program is set | stays |
| `ikarus sheets upsert` | app | `orca sheets upsert` | Mac, Linux | as your agent program is set | stays |
| `ikarus sheets write` | app | `orca sheets write` | Mac, Linux | as your agent program is set | stays |
| `ikarus skills get` | app | `orca skills get` | Mac, Linux | as your agent program is set | stays |
| `ikarus skills install` | app | `orca skills install` | Mac, Linux | as your agent program is set | stays |
| `ikarus skills installed` | app | `orca skills installed` | Mac, Linux | as your agent program is set | stays |
| `ikarus skills list` | app | `orca skills list` | Mac, Linux | as your agent program is set | stays |
| `ikarus skills share` | app | `orca skills share` | Mac, Linux | as your agent program is set | stays |
| `ikarus skills update` | app | `orca skills update` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack attach` | app | `orca slack attach` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack canvas` | app | `orca slack canvas` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack check` | app | `orca slack check` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack delete` | app | `orca slack delete` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack edit` | app | `orca slack edit` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack find` | app | `orca slack find` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack list` | app | `orca slack list` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack pin` | app | `orca slack pin` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack post` | app | `orca slack post` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack react` | app | `orca slack react` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack read` | app | `orca slack read` | Mac, Linux | as your agent program is set | stays |
| `ikarus slack scheduled` | app | `orca slack scheduled` | Mac, Linux | as your agent program is set | stays |
| `ikarus slot down` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus slot status` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus slot up` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus speech openai-key clear` | app | `orca speech openai-key clear` | Mac, Linux | as your agent program is set | stays |
| `ikarus speech openai-key set` | app | `orca speech openai-key set` | Mac, Linux | as your agent program is set | stays |
| `ikarus speech openai-key status` | app | `orca speech openai-key status` | Mac, Linux | as your agent program is set | stays |
| `ikarus spine bench` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus spine explain` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus spine gate` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus spine receipt` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus spine resolve` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus spine timing` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus spine-timing` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus status` | app | `orca status` | Mac, Linux | as your agent program is set | stays |
| `ikarus tab move` | app | `orca tab move` | Mac, Linux | as your agent program is set | stays |
| `ikarus teams find` | app | `orca teams find` | Mac, Linux | as your agent program is set | stays |
| `ikarus teams post` | app | `orca teams post` | Mac, Linux | as your agent program is set | stays |
| `ikarus teams react` | app | `orca teams react` | Mac, Linux | as your agent program is set | stays |
| `ikarus teams read` | app | `orca teams read` | Mac, Linux | as your agent program is set | stays |
| `ikarus telegram attach` | app | `orca telegram attach` | Mac, Linux | as your agent program is set | stays |
| `ikarus telegram find` | app | `orca telegram find` | Mac, Linux | as your agent program is set | stays |
| `ikarus telegram post` | app | `orca telegram post` | Mac, Linux | as your agent program is set | stays |
| `ikarus telegram read` | app | `orca telegram read` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal close` | app | `orca terminal close` | Mac, Linux | you | stays |
| `ikarus terminal create` | app | `orca terminal create` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal list` | app | `orca terminal list` | Mac, Linux | nobody | stays |
| `ikarus terminal read` | app | `orca terminal read` | Mac, Linux | nobody | stays |
| `ikarus terminal rename` | app | `orca terminal rename` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal send` | app | `orca terminal send` | Mac, Linux | you | stays |
| `ikarus terminal set-pane-title` | app | `orca terminal set-pane-title` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal show` | app | `orca terminal show` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal split` | app | `orca terminal split` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal switch` | app | `orca terminal switch` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal wait` | app | `orca terminal wait` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal-daemon restart` | app | `orca terminal-daemon restart` | Mac, Linux | as your agent program is set | stays |
| `ikarus terminal-daemon status` | app | `orca terminal-daemon status` | Mac, Linux | as your agent program is set | stays |
| `ikarus update` | ikarus | the same | Mac, Linux | as your agent program is set | stays |
| `ikarus vm env doctor` | app | `orca vm env doctor` | Mac, Linux | as your agent program is set | stays |
| `ikarus vm recipe doctor` | app | `orca vm recipe doctor` | Mac, Linux | as your agent program is set | stays |
| `ikarus webhooks calls` | app | `orca webhooks calls` | Mac, Linux | as your agent program is set | stays |
| `ikarus webhooks check` | app | `orca webhooks check` | Mac, Linux | as your agent program is set | stays |
| `ikarus webhooks list` | app | `orca webhooks list` | Mac, Linux | as your agent program is set | stays |
| `ikarus webhooks show` | app | `orca webhooks show` | Mac, Linux | as your agent program is set | stays |
| `ikarus window focus` | app | `orca window focus` | Mac, Linux | as your agent program is set | stays |
| `ikarus window list` | app | `orca window list` | Mac, Linux | as your agent program is set | stays |
| `ikarus worker activity` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus worker live-starts` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus worker status` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus worker timer` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus worker watch` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus worker watch-ensure` | ikarus | the same | Mac, Linux | as your agent program is set | #682 |
| `ikarus workspace check` | ikarus | the same | Mac, Linux | as your agent program is set | #683 |
| `ikarus workspace cleanup preview` | app | `orca workspace cleanup preview` | Mac, Linux | as your agent program is set | stays |
| `ikarus workspace cleanup report` | app | `orca workspace cleanup report` | Mac, Linux | as your agent program is set | stays |
| `ikarus workspace cleanup rules` | app | `orca workspace cleanup rules` | Mac, Linux | as your agent program is set | stays |
| `ikarus workspace cleanup rules set` | app | `orca workspace cleanup rules set` | Mac, Linux | as your agent program is set | stays |
| `ikarus workspace cleanup run` | app | `orca workspace cleanup run` | Mac, Linux | as your agent program is set | stays |
| `ikarus workspace forget` | ikarus | the same | Mac, Linux | as your agent program is set | #683 |
| `ikarus workspace occupants` | ikarus | the same | Mac, Linux | as your agent program is set | #683 |
| `ikarus workspace remove` | ikarus | the same | Mac, Linux | as your agent program is set | #683 |
| `ikarus workspace repository add` | ikarus | the same | Mac, Linux | as your agent program is set | #683 |
| `ikarus workspace repository status` | ikarus | the same | Mac, Linux | as your agent program is set | #683 |
| `ikarus worktree activate` | app | `orca worktree activate` | Mac, Linux | as your agent program is set | stays |
| `ikarus worktree create` | app | `orca worktree create` | Mac, Linux | as your agent program is set | stays |
| `ikarus worktree current` | app | `orca worktree current` | Mac, Linux | as your agent program is set | stays |
| `ikarus worktree list` | app | `orca worktree list` | Mac, Linux | as your agent program is set | stays |
| `ikarus worktree ps` | app | `orca worktree ps` | Mac, Linux | nobody | stays |
| `ikarus worktree rm` | app | `orca worktree rm` | Mac, Linux | as your agent program is set | stays |
| `ikarus worktree set` | app | `orca worktree set` | Mac, Linux | as your agent program is set | stays |
| `ikarus worktree show` | app | `orca worktree show` | Mac, Linux | as your agent program is set | stays |
