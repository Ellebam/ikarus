# Ikarus beside Orca

Ikarus is a window app and a server of its own, built from Orca. This page is for the first hour in which both run on one computer. It says what works, what is off, which limits are known and how you go back.

[Overview](../README.md) · [All documentation](README.md) · [Orca and bots](orca.md)

> [!NOTE]
> Everything here was played in a closed Linux container with invented users and a stand-in for the agent program. Nobody has tried it yet on a Mac, with a real phone or with a real agent account.

## What belongs to whom

| | Orca | Ikarus |
|---|---|---|
| Program on Linux | `/opt/Orca` | `/opt/Ikarus` |
| Command on Linux | `orca-ide` | `/opt/Ikarus/resources/bin/orca-ide` |
| Settings and chats | `~/.config/orca` | `~/.config/ikarus-desktop` |
| Own folder in your home | `~/.orca` | `~/.ikarus` |
| Folders for tasks | `~/orca/workspaces` | `~/ikarus/workspaces` |
| Port for other computers and phones | 6768 | 6868 |

Your projects, the settings of your agent programs and your notes are the same for both.

The command line program `ikarus` is something else. Its settings lie in `~/.config/ikarus`, and it stays when you take the app away.

## Start it

1. Start Ikarus. Orca may run already or start later, both orders work.
2. Switch on "Agent status hooks" under Settings → Agents in Ikarus, on each computer. In a new Ikarus it is off, and without it a worker that waits for your answer while Ikarus starts again is not woken by the answer. Leave it on in Orca as well, because the scripts belong to Orca and Ikarus hears your agents through them. The switch changes no file of Orca and no settings of your agents.
3. Add your project under its folder.
4. Connect from the Mac, not the other way. Make the code in Ikarus on the Linux computer and paste it into Ikarus on the Mac. Ikarus has keys of its own and knows none of the computers that Orca knows. The code begins with `orca://` in both apps, so paste it into the app that it is for.

Ikarus waits for other computers and phones on one private address, by default the Tailscale address of the computer. It refuses public addresses.

## What works

- Both window apps and both servers at the same time, on two paired computers.
- Tasks for an agent on the other computer, with a question, your answer and the result, in both apps side by side.
- Notes. An agent in Ikarus finds, writes and saves them with `ikarus mainframe`. To see a folder of notes in the app, add it as a plain folder. Its history lies somewhere else, so it is no Git project for the app.
- Chats with bots, and automations that start at a time.
- GitHub through your own `gh`, Linear with your own key and Google with your own client.
- Bots in Telegram and Feishu or Lark. They talk to these services without a server in between. For Telegram choose "Use a BotFather token instead". Messages in a group there can also start an automation.

## What is off

Ikarus calls no server of the makers of Orca. What needs one does not work.

- Bots in Slack, GitHub, Linear, Discord and Teams.
- Webhooks, and automations that start with an event in one of these services.
- Sharing of bots, skills and pages.
- Sign-in to Orca, its relay, and notices to the phone while the app is not open.
- The setup of a Telegram bot with one tap.
- Updates of the app, lists of plugins from the makers and news about versions.
- Updates of agent programs. Update them in Orca or by hand.

The full list of calls is in [`fork/calls.json`](../fork/calls.json).

## Known limits

- **Shared hidden folders.** Ikarus refuses to change files in folders such as `~/.claude`, also when you edit them yourself. It cannot tell there whether you or the program writes. A copy of a whole folder is refused when one place in it is shared. Your agents may write there as before.
- **Neighbours of linked settings.** When your settings are links into a project, a file beside them with a longer name, such as `settings.json.example`, stays refused until the next start. So does the former target after you remove the link.
- **Settings behind a link.** Nothing holds you back when you rename or remove a whole project folder that holds such linked settings. The same goes for linked settings in a folder of Ikarus, and for a home whose path has a folder named `skills`.
- **The button that removes the app.** While Orca is on the computer, use the steps under [Go back](#go-back) instead of the button in the settings of Ikarus. The button wants to take the status hooks out of the settings of your agents. Those belong to Orca, so Ikarus refuses it and the button ends with errors. It changes nothing of Orca.
- **Terminals.** Ikarus counts the terminals of Orca when it looks how busy the computer is. Orca does not count those of Ikarus.
- **Links.** `ikarus://` opens Ikarus, but the app does not read the link yet.
- **Commands for skills.** Ikarus can show a command that installs the skills of Orca from its makers.
- **Pairing by command.** Connect computers in the window of the app. With the command `environment add` while that app is open, the new key can get lost in rare cases, in Orca as well. Then the app says that the other computer no longer accepts this one. Make a new code and connect again.
- **A very busy computer.** Both apps look for the agent before they hand it a task, and they give up when the system needs more than 3 seconds to list its programs. The agent then stands there without a task, and the app names the command that closes it. Close it and start the task again.
- **Speed.** Writing 10,000 files in a project takes about 1.4 s instead of 0.45 s, reading them 0.6 s instead of 0.12 s.
- **Many files.** After 20,000 files that Ikarus has looked at, the oldest open one is no longer held for its rights and times.
- **Small traces.** Reading a database that an agent holds open changes marks in the file that ends with `-shm`, no data. The desktop also touches `~/.cache/dconf/user`.
- **Rare cases.** Three moments are not covered. An agent closes its database just while Ikarus opens it, a link changes between the check and the write, or two names stood for one file before Ikarus started.

## Restart

| What restarts | What happens |
|---|---|
| One of the two apps | The other app and the other computer go on. Terminals and agents stay alive, and an open question can still be answered. In the container an app answered again after 3 to 26 seconds, depending on how busy the computer was. |
| The computer | All terminals and agents end, in both apps. A task that ran there does not go on by itself, so start it again. In the container both apps reached the other computer again after 10 to 52 seconds. |

## Go back

First save your work. Commit or copy what you want to keep from `~/ikarus/workspaces`, because the way back removes that folder. The branches stay in your projects.

1. Switch off "Agent status hooks" under Settings → Agents in Ikarus, on each computer. Leave it on in Orca.
2. Quit Ikarus, and stop its server if you started one. If you set the server up as a service, run `/opt/Ikarus/resources/bin/orca-ide serve service uninstall` first.
3. Look at what still runs. The terminals of Ikarus live on after the app.

   ```bash
   pgrep -u "$(id -un)" -af '/opt/Ikarus/'
   ```

4. End it. Each terminal and agent in Ikarus ends with it, and nothing of Orca does.

   ```bash
   pkill -u "$(id -un)" -f '/opt/Ikarus/'
   ```

5. Remove the package if you installed one, as `sudo apt remove ikarus-desktop` or `sudo dnf remove ikarus-desktop`.
6. Remove the folders of Ikarus. Keep the names as they stand here. The command line program `ikarus` keeps files with similar names in `/tmp`.

   ```bash
   rm -rf ~/.config/ikarus-desktop ~/.cache/ikarus-desktop ~/.local/share/ikarus-desktop ~/.ikarus ~/ikarus
   rm -rf "/tmp/.ikarus-daemon-$(id -u)" "/tmp/ikarus-clipboard-files-$(id -u)" /tmp/ikarus-jcode
   ```

7. Tell Git in each project that the folders are gone.

   ```bash
   git worktree prune
   ```

8. Look at Orca. It answers, its computers are still paired and its chats are there.

On a computer with a server of its own folder, put that folder in the place of `/opt/Ikarus/` in steps 3 and 4, and remove it at the end.
