# Ikarus beside Orca

Ikarus is a window app and a server of its own, built from Orca. This page is for the first hour in which both run on one computer. It says what works, what is off, which limits are known and how you go back.

[Overview](../README.md) · [All documentation](README.md) · [Orca and bots](orca.md)

> [!NOTE]
> Everything here was played in a closed Linux container with invented users and a stand-in for the agent program. Nobody has tried it yet on a Mac, with a real phone or with a real agent account.

## What belongs to whom

| | Orca | Ikarus |
|---|---|---|
| Program on Linux | `/opt/Orca` | `/opt/Ikarus` |
| Program on a Mac | `/Applications/Orca.app` | `/Applications/Ikarus.app` |
| Command on Linux | `orca-ide` | `/opt/Ikarus/resources/bin/orca-ide` |
| Command on a Mac | `orca` | `/Applications/Ikarus.app/Contents/Resources/bin/orca` |
| Settings and chats on Linux | `~/.config/orca` | `~/.config/ikarus-desktop` |
| Settings and chats on a Mac | `~/Library/Application Support/orca` | `~/Library/Application Support/ikarus-desktop` |
| Own folder in your home | `~/.orca` | `~/.ikarus` |
| Folders for tasks | `~/orca/workspaces` | `~/ikarus/workspaces` |
| New projects, when you choose no other place | `~/orca/projects` | `~/ikarus/projects` |
| Bots | `~/.orca/bots` | `~/.ikarus/bots` |
| Port for other computers and phones | 6768 | 6868 |

Your projects, the settings of your agent programs and your notes are the same for both. The places on a Mac come from the code and the build of the app, the hour itself was not played on one.

On a Linux computer without a window, set the server up as [the guide](home-install.md#the-server-of-the-app-on-linux) says. Its program lies in `~/.local/share/ikarus-server` and its command is `~/.local/share/ikarus-server/current/bin/orca-ide`. Everything else in the table stays the same.

The command line program `ikarus` is something else. Its settings lie in `~/.config/ikarus`, and it stays when you take the app away.

## Start it

1. Start Ikarus. Orca may run already or start later, both orders work. A new Ikarus opens with a few welcome steps. Go through them or choose "Set up later", both are fine.
2. Look at "Agent status hooks" under Settings → Agents in Ikarus, on each computer, and switch it on when it is off. The welcome steps decide how it stands. It is on after you chose "Terminal" there, and off after "Chat UI" or "Set up later". Without it a worker that waits for your answer while Ikarus starts again is not woken by the answer. Ikarus brings a hook of its own for Claude. It hears other programs through the scripts of Orca when Orca has set them up, so leave the switch on in Orca as well. The switch changes no file of Orca and no settings of your agents. When you switch it on, Ikarus can show "Couldn't turn on live status for" and the names of some programs in red. That is expected, because Ikarus does not change settings that other apps use too, so do not try again. A click on "Agent status hooks" opens the list of programs. One that is off there shows only what it reports in its terminal, and the list says why.
3. Add your project under its folder, on each computer.
4. Connect from the Mac, not the other way. The app does not stop you from connecting the other way. Ikarus has keys of its own and knows none of the computers that Orca knows.
   - In Ikarus on the Linux computer open Settings → Remote hosts → Share, choose "Create link" and copy the access link, not the browser link.
   - In Ikarus on the Mac open Settings → Remote hosts → Add server, choose "Paste access link" and paste it. Before you connect, look at the address under "Link destination". It must end with 6868.

Both apps take a code of the other one without a warning, because it begins with `orca://` in both. An address that ends with 6768 belongs to Orca. If you connected it already, remove the entry in its menu with "Remove…". Then take the link back with "Revoke" in the app that made it, under Settings → Remote hosts → Manage → Active links. The list says for each link when it was made and when it was last used. Take the one from a moment ago, because "Revoke" on another one ends the connection that was made with it. When you hit the wrong one, make a new link there and connect that computer again.

Ikarus waits for other computers and phones on one private address, by default the Tailscale address of the computer. Without Tailscale it waits nowhere until you start it with `IKARUS_BIND_ADDRESS` set to the private address of the computer. It refuses public addresses. The app names the command `orca serve` in some places. For Ikarus use the command from the table above.

## What works

- Both window apps and both servers at the same time, on two paired computers.
- Tasks for an agent on the other computer, with a question, your answer and the result, in both apps side by side. Ask an agent for it, that is the better way. You can also start one yourself as shown below.
- Notes. An agent in Ikarus finds, writes and saves them with `ikarus mainframe`. To see a folder of notes in the app, add it as a plain folder. When its folder is hidden, type the path and click "Open". Its history lies somewhere else, so it is no Git project for the app.
- Chats with bots, and automations that start at a time.
- GitHub through your own `gh`, Linear with your own key and Google with your own client.
- Bots in Telegram and Feishu or Lark. They talk to these services without a server in between. For Telegram choose "Use a BotFather token instead". Messages in a group there can also start an automation.

Type these lines in a terminal of Ikarus. Only there the short name `orca-ide` means Ikarus, and on a Mac it is `orca`. `<computer>` is the name from the list under Settings → Remote hosts, and `<project>` the name of the project on that computer.

```bash
orca-ide orchestration worker-start --on <computer> --repo name:<project> --worktree new-top-level --name <folder> --agent claude --spec "<what to do>"
orca-ide orchestration check
orca-ide orchestration reply --id <message> --body "<your answer>"
```

The second line shows the question with its id, and later the result. The third one answers it. Answer soon. A terminal without an agent counts as somebody who stopped, so the worker hears that nobody answered and may decide by itself. Your answer still reaches it. You can also read "Worker stopped without reporting" although the good result is on its way, so look at the worker before you stop it. Orca does both as well.

For a terminal in the project choose Thread options → Show → Workspaces above the list at the side, and then click the project. Once two computers are connected, a project that is on both stands there twice, and the small icon tells you the computer. A terminal that you open on the home screen can then also land on the other computer.

## What is off

Ikarus calls no server of the makers of Orca. What needs one does not work.

- Bots in Slack, GitHub, Linear, Discord and Teams.
- Webhooks, and automations that start with an event in one of these services. For GitHub, Ikarus asks `gh` each minute for news in the projects that a rule names. It only writes down what it would have started and starts nothing.
- Sharing of bots, skills and pages.
- Sign-in to Orca, its relay, and notices to the phone while the app is not open.
- The setup of a Telegram bot with one tap.
- Updates of the app, lists of plugins from the makers and news about versions. A look for updates says "No update yet". The settings then show "Check failed" with "Retry", and the bar at the bottom "1 update needs attention". That is expected, and there is nothing to repair.
- Updates of agent programs. Update them in Orca or by hand.

The full list of calls is in [`fork/calls.json`](../fork/calls.json).

Some things that Orca starts by itself wait in Ikarus until you switch them on.

- The plugin system. Themes and languages that come as plugins wait for it too.
- The secrets of a project in chats. Terminals of the project get them either way, as in Orca.
- "Download JSON schemas" in the settings of the editor, which asks other companies which entries a settings file may have.

[What Orca switches on and Ikarus leaves off](orca-import.md#what-orca-switches-on-and-ikarus-leaves-off) has the whole list.

## Known limits

- **Shared hidden folders.** Ikarus refuses to change files in folders such as `~/.claude`, also when you edit them yourself. It cannot tell there whether you or the program writes. A copy of a whole folder is refused when one place in it is shared. Your agents may write there as before. In the editor you then read only "Failed to save the file", and the file counts as not saved when you quit. Choose "Don't Save" then.
- **Trust for a new folder.** Ikarus cannot write into the settings of Claude that a new folder is trusted, also when "Automatically trust folders for agents" is on. An agent can then ask at its start whether it may trust the folder, and it waits until you answer in its terminal. Nobody has seen yet how often a real agent asks.
- **Neighbours of linked settings.** When your settings are links into a project, a file beside them with a longer name, such as `settings.json.example`, stays refused until the next start. So does the former target after you remove the link.
- **Settings behind a link.** Nothing holds you back when you rename or remove a whole project folder that holds such linked settings. The same goes for linked settings in a folder of Ikarus, and for a home whose path has a folder named `skills`.
- **The button that removes the app.** While Orca is on the computer, use the steps under [Go back](#go-back) instead of "Uninstall Ikarus" under Settings → General → Advanced. The button wants to take the status hooks out of the settings of your agents. Those belong to Orca, so Ikarus refuses it and the button ends with errors. It changes nothing of Orca. It does end the terminals of Ikarus on that computer, and no new one opens there until you start Ikarus again. It also switches "Agent status hooks" off in Ikarus, so switch it on again when you stay.
- **Terminals.** Ikarus counts the terminals of Orca when it looks how busy the computer is. Orca does not count those of Ikarus.
- **The list "Needs you".** A question that a task asks through `orca-ide` does not stand in [this list](needs-you.md). On the computer where the task runs, its row at the side says "Needs you", and a click opens the agent. On the other computer only `orca-ide orchestration check` shows the question. Without a [board](board.md) the list says "The board is not reachable", which is right.
- **Open before you share.** Ikarus listens on its private address from its start, also while the settings say "Not shared". Other computers in that private network can then open its web page. In the container `/api/health`, `/api/status` and `/ws` answered 404 to a caller without a key. Nobody has tried more than these three.
- **Links.** The app reads one kind of link, `ikarus://question/<number>` for a question on your [board](needs-you.md#open-a-question-by-its-number). No link from the system itself has opened the installed app yet.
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
| One of the two apps | The other app and the other computer go on. Terminals and agents stay alive, and an open question waits. Answer it when the app is back. Before that the command ends with an error such as `remote_runtime_unavailable` and warns that a new command could apply the answer twice. An app that is off took nothing, so give the same answer once more when it is back. In the container an app answered again after 3 to 26 seconds, depending on how busy the computer was. |
| The computer | All terminals and agents end, in both apps. A task that ran there does not go on by itself, so start it again. In the container both apps reached the other computer again after 10 to 52 seconds. |

## Go back

First save your work, because the way back removes all of these.

- `~/ikarus/workspaces` holds the folders for tasks. Commit or copy what you want to keep. The branches stay in your projects.
- `~/ikarus/projects` holds each project that you made or cloned in Ikarus without choosing another place. The whole project lies there, so move it out of this folder.
- `~/.ikarus/threads` holds work without a project. A terminal that you open on the home screen can work in a folder of its own there, also when a project is chosen.
- `~/.ikarus/bots` holds one folder for each bot that you made in Ikarus. `SOUL.md` says who the bot is, `MEMORY.md` and the folder `memory` hold what it remembers. Copy the folder when you want to keep these texts. The list of your bots, their tasks and their chats lie with the settings of Ikarus and are lost, and so are all other chats in Ikarus. Bots in Orca stay as they are.

Do this on each computer that has Ikarus. The steps show the places on Linux. What is different on a Mac stands [below them](#go-back-on-a-mac).

1. Switch off "Agent status hooks" under Settings → Agents in Ikarus. Leave it on in Orca. Ikarus shows "Couldn't remove CLI hooks" in red, because they belong to Orca. That is expected.
2. Quit Ikarus with File → "Exit" in the "…" menu at the top left, or close its window. Nobody has tried "Quit Completely…" in the same menu here. When it says that work is still running, choose "Close". Then stop its server if you started one by hand. If you set the server up as a service with `ikarus onboard`, close its terminals and run `ikarus onboard --step service-off` in a terminal outside of Orca and Ikarus. It refuses while a terminal of Ikarus is open, and it takes the program of the server away too. If you made the service with the command of the app, run `/opt/Ikarus/resources/bin/orca-ide serve service uninstall` instead.
3. Look at what still runs. The terminals of Ikarus live on after the app.

   ```bash
   pgrep -u "$(id -un)" -af '/opt/Ikarus/'
   ```

4. End it. Each terminal and agent in Ikarus ends with it, and nothing of Orca does.

   ```bash
   pkill -u "$(id -un)" -f '/opt/Ikarus/'
   ```

5. Remove the package if you installed one, as `sudo apt remove ikarus-desktop` or `sudo dnf remove ikarus-desktop`.
6. Look first what lies in the folders of Ikarus. "No such file or directory" is fine here.

   ```bash
   ls -la ~/ikarus ~/ikarus/projects ~/ikarus/workspaces ~/.ikarus ~/.ikarus/bots ~/.config/ikarus-desktop ~/.cache/ikarus-desktop ~/.local/share/ikarus-desktop
   find ~/.ikarus/threads -maxdepth 3
   ls -ld "/tmp/.ikarus-daemon-$(id -u)" "/tmp/ikarus-clipboard-files-$(id -u)" /tmp/ikarus-jcode
   ```

   Remove only what you know. When something in `~/ikarus` is not from the app, leave that folder and remove only `~/ikarus/workspaces` and `~/ikarus/projects`. Keep the names as they stand here. The command line program `ikarus` keeps files with similar names in `/tmp`. When several people use the computer, `/tmp/ikarus-jcode` can belong to another one. Then "Permission denied" is right and you leave it.

   ```bash
   rm -rf ~/.config/ikarus-desktop ~/.cache/ikarus-desktop ~/.local/share/ikarus-desktop ~/.ikarus ~/ikarus
   rm -rf "/tmp/.ikarus-daemon-$(id -u)" "/tmp/ikarus-clipboard-files-$(id -u)" /tmp/ikarus-jcode
   ```

7. Tell Git that the folders are gone, in the folder of each project. Ikarus locks a folder that it makes ready for a new task, and Git keeps a locked one in its list without a word. The first line takes these locks off. It may say "is not locked" for others, which is fine.

   ```bash
   git worktree list --porcelain | sed -n "s|^worktree \(.*/ikarus/workspaces/.*\)|\1|p" | while read -r folder; do git worktree unlock "$folder"; done
   git worktree prune
   ```

8. Look at Orca. It answers, its computers are still paired and its chats are there.

On a computer where you unpacked the server into a folder by hand, put that folder in the place of `/opt/Ikarus/` in steps 3 and 4, and remove it at the end.

### Go back on a Mac

Nobody has played this on a real Mac yet. Save your work first as above. Steps 1, 7 and 8 are the same.

In step 2 choose "Quit Ikarus", because closing the window does not end an app there. `ikarus onboard` sets up no service for the server on a Mac, so there is none to take away. Only somebody who typed `serve service install` has one. This line shows it, and it says nothing when there is none.

```bash
ls ~/Library/LaunchAgents | grep '^ae.ikarus.desktop.serve'
```

When it names a file, take the service away while the app is still there.

```bash
/Applications/Ikarus.app/Contents/Resources/bin/orca serve service uninstall
```

For steps 3 and 4 use these lines.

```bash
pgrep -u "$(id -un)" -fl '/Applications/Ikarus.app/'
pkill -u "$(id -un)" -f '/Applications/Ikarus.app/'
```

For steps 5 and 6 look first what lies in the folders. Remove only what you know.

```bash
ls -la ~/ikarus ~/ikarus/projects ~/ikarus/workspaces ~/.ikarus ~/.ikarus/bots ~/Library/"Application Support"/ikarus-desktop
find ~/.ikarus/threads -maxdepth 3
```

Capitals usually do not count in names on a Mac, so a folder `~/Ikarus` of your own is the same folder as `~/ikarus`. When you have one, leave `~/ikarus` out of the last line and remove only `~/ikarus/workspaces` and `~/ikarus/projects`.

```bash
rm -rf /Applications/Ikarus.app
rm -rf ~/Library/"Application Support"/ikarus-desktop ~/.ikarus ~/ikarus
```

The Mac can keep small files of the app in other folders below `~/Library`, such as its window places. They do no harm to Orca.
