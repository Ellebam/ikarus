# Commands of the app on Linux

Agents ask the app through `orca-ide`. This page shows which of its commands the server answers on a Linux computer where no window runs. Set the server up as [the guide](home-install.md#the-server-of-the-app-on-linux) says.

Agents on Linux used the 79 commands of the table between 2 December 2026 and 1 January 2027. `ikarus meter census --used` counts them. Each was asked in a closed container on made-up data, by the agent of a made-up bot. **Yes** means the server did it. **Not shown** means it gave a fitting answer, but the made-up data could not take it further.

| Command | Answered | Remark |
| --- | --- | --- |
| `status` | yes |  |
| `agent-context` | yes | the command answers by itself and asks no server |
| `skills list` | yes | the command answers by itself and asks no server |
| `skills get` | yes | the command answers by itself and asks no server |
| `host list` | yes | the command answers by itself and asks no server |
| `host name` | yes |  |
| `account list` | yes |  |
| `auth status` | yes |  |
| `pair devices` | yes |  |
| `mcp list` | yes |  |
| `environment list` | yes | the command answers by itself and asks no server |
| `environment show` | yes | the command answers by itself and asks no server |
| `environment status` | no | servers on other computers are looked after from the app with a window |
| `google status` | yes |  |
| `gmail search` | not shown | needs a Google account, the server asks for one |
| `gmail archive` | not shown | needs a Google account, the server asks for one |
| `linear issue` | not shown | needs a Linear account, the server asks for one |
| `search` | yes | after a person switched the search on |
| `repo add` | yes |  |
| `repo list` | yes |  |
| `project list` | yes |  |
| `project setups` | yes |  |
| `repo hide` | yes |  |
| `project setup-delete` | yes |  |
| `worktree list` | yes |  |
| `worktree ps` | yes |  |
| `terminal create` | yes |  |
| `terminal list` | yes |  |
| `terminal show` | yes |  |
| `terminal send` | yes |  |
| `terminal read` | yes |  |
| `terminal switch` | yes |  |
| `orchestration run-create` | yes |  |
| `orchestration run-use` | yes |  |
| `orchestration run-current` | yes |  |
| `orchestration run-list` | yes |  |
| `orchestration run-show` | yes |  |
| `orchestration ask` | yes |  |
| `orchestration send` | yes |  |
| `orchestration inbox` | yes |  |
| `orchestration check` | yes |  |
| `orchestration reply` | yes |  |
| `orchestration request-show` | yes |  |
| `orchestration task-list` | yes |  |
| `orchestration task-update` | yes |  |
| `orchestration worker-list` | yes |  |
| `bot list` | yes |  |
| `bot chats` | yes |  |
| `bot new-chat` | yes |  |
| `bot connectors` | yes |  |
| `bot asks` | yes |  |
| `bot work list` | yes |  |
| `bot suggest` | not shown | works only in a look-around that the server starts by itself |
| `bot item add` | yes |  |
| `bot item list` | yes |  |
| `bot item show` | yes |  |
| `bot item set` | yes |  |
| `bot item comment` | yes |  |
| `bot item done` | yes |  |
| `agent list` | yes |  |
| `agent show` | yes |  |
| `agent read` | yes |  |
| `automations trigger-options` | yes | the command answers by itself and asks no server |
| `automations create` | yes |  |
| `automations list` | yes |  |
| `automations show` | yes |  |
| `automations edit` | yes |  |
| `automations runs` | yes |  |
| `automations remove` | yes |  |
| `plugin validate` | yes | the command answers by itself and asks no server |
| `plugin check` | yes | the command answers by itself and asks no server |
| `plugin types` | yes | the command answers by itself and asks no server |
| `plugin test` | yes | the command answers by itself and asks no server |
| `plugin list` | no | plugins run only in the app with a window |
| `plugin install` | no | plugins run only in the app with a window |
| `tab list` | no | the browser for agents is part of the window |
| `tab create` | no | the browser for agents is part of the window |
| `tab profile list` | no | the browser for agents is part of the window |
| `terminal close` | yes |  |

Agents used these only on a Mac. Nobody asked the server for them yet.

`account select`, `agent hooks status`, `agent installed`, `agent launch`, `agent models`, `agent send`, `agent wait`, `artifacts list`, `automations run`, `automations watch-pr`, `bot create`, `bot google-setup set`, `bot google-setup show`, `bot google-setup step`, `bot item cancel`, `bot item link`, `bot look-around set`, `bot memory forget`, `bot reply`, `bot set`, `bot tools`, `browser check`, `browser extension list`, `browser fill`, `browser identity get`, `calendar create`, `calendar get`, `calendar list`, `computer capabilities`, `computer click`, `computer get-app-state`, `computer hotkey`, `computer launch-app`, `computer list-apps`, `computer list-windows`, `computer perform-secondary-action`, `computer permissions`, `computer press-key`, `computer scroll`, `computer set-value`, `computer type-text`, `computer wait`, `diagnostics memory`, `docs append`, `docs read`, `drive list`, `drive mkdir`, `drive read`, `drive search`, `drive share`, `drive upload`, `emulator devices`, `emulator list`, `gmail draft`, `gmail label`, `gmail read`, `gmail send`, `google bot`, `google client import`, `google connect`, `google default`, `linear search`, `orchestration brief`, `orchestration deny`, `orchestration dispatch`, `orchestration dispatch-show`, `orchestration gate-create`, `orchestration gate-list`, `orchestration gate-resolve`, `orchestration task-create`, `orchestration worker-read`, `orchestration worker-release`, `orchestration worker-show`, `orchestration worker-start`, `orchestration worker-stop`, `plugin catalog list`, `plugin dev load`, `plugin dev reload`, `plugin dev request`, `plugin dev unload`, `plugin inspect`, `plugin logs`, `plugin restart`, `plugin shot`, `plugin update`, `ports`, `profile state exports`, `repo show`, `serve service status`, `skills install`, `skills installed`, `slack find`, `speech openai-key status`, `terminal-daemon status`, `vm recipe doctor`, `webhooks calls`, `webhooks list`, `webhooks show`, `workspace cleanup preview`, `workspace cleanup report`, `workspace cleanup rules`, `worktree activate`, `worktree create`, `worktree current`, `worktree rm`, `worktree set`, `worktree show`
