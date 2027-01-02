# Set up a computer and its home folder

## One command for everything

After the [first install](releases.md#install-or-update-from-a-release) run this in any folder. You need no clone of Ikarus.

```sh
ikarus onboard
```

It sets up what it can, goes on past a part that it cannot do and ends with one counted list, `Only you can do this`. Each entry is one sentence with the command or the place, for example a sign-in or a missing program. It asks for no secret and prints none. Do the list, then run the command again. You can repeat it at any time. A second run changes no file, and a run that was stopped goes on.

On an empty home it writes these files.

| File | What it gives |
|---|---|
| `~/.config/ikarus/config.toml` | the name and the groups of this computer |
| `~/.claude/CLAUDE.md` | rules for Claude |
| `~/.claude/settings.json` | permissions and hooks for Claude |
| `~/.claude/notes-after-compaction.sh` | the hook that gives Claude its notes back |
| `~/.codex/AGENTS.md` | rules for Codex |
| `~/.codex/config.toml` | settings for Codex |
| `~/.codex/hooks.json` | hooks for Codex |
| `~/.codex/rules/permissions.rules` | permissions for Codex |
| `~/.gemini/AGENTS.md` | rules for Antigravity |
| `~/.gemini/config/hooks.json` | hooks for Antigravity |
| `~/.gemini/antigravity-cli/settings.json` | permissions for Antigravity |
| `~/.config/opencode/permission.json` | permissions for OpenCode |

- **Your files stay.** A file that you or another program changed is never overwritten, and a timer that you changed stays as it is. In a file that other programs share, such as the hooks of Codex, the command adds the part of Ikarus and leaves the rest alone. When you changed that part, the file stays too. The list names each file and shows the command that takes the change over. Nothing is written through a link. If `~/.claude` is a link, the other tools are set up and the list names it. If your home folder, `~/.config`, `~/.local` or a folder of Ikarus in them is a link, the command stops and names the real folder.
- **The name of this computer** stands in `[computer]` in `config.toml`. When `host` or `hosts.json` exists beside it, that file wins. The command writes the table only when none of the three files exists, otherwise the list shows what to add. `ikarus doctor` shows the name and the file it came from. Change the name only before you add bots. The groups are `agent_hosts` for a computer that runs agents and `bots` for the one that runs the bots and the weekly jobs.
- **Timers** need Linux with systemd. On a Mac run `ikarus node units`. A new timer is set up only when it can work. The meter waits until Orca runs, the two weekly jobs wait for [their settings files](#optional-weekly-sessions). A timer that is already there stays. One that you switched off or masked stays off, and the list shows the command that switches it on again.
- **Bots** are optional. The command asks once if you want them. Without a person at the keyboard it takes none and says so. The answer no is the line `bots = false` below `[features]` in `config.toml`. Then `ikarus mail send` without a manager tells a worker to put its question or result in its own chat, and nobody reads the notice of the worker watch that a pull request is merged, because you gave that order yourself. When such a worker stops, [its card in the app](host-meter.md#without-bots) turns unread and says why. An answer that is neither yes nor no comes back once, and without a clear answer nothing is saved. Add a bot at any time with `ikarus onboard --bot Dispatcher my-project`, where the second word names its planets. Each of them has to be [declared](context-layer.md#onboard-a-project) before. A computer with a bot gets no question and no line.
- **The server of the app** is left alone until you set it up, see [below](#the-server-of-the-app-on-linux). After that the command keeps it running and its memory limit in place. A service that you switched off stays off.
- **Notes.** The command asks once where they should live, and makes the folder or takes yours without a change. See [where the notes live](vault-version-control.md#where-the-vault-lives).

## The server of the app on Linux

There is no release of the app yet. With a server package that you built or got from a person you trust, this sets the server up as a service of your login. It needs systemd and a terminal outside of Orca and Ikarus, for example a login over SSH.

```bash
ikarus onboard --step service --from ./orca-server-linux-x64.tar.gz --checksum <sha256>
```

- **The same command updates.** It starts the new version. Open terminals go on, and so do agents at work in a chat. Only an agent that is just starting, or that the server had to start beside its terminals, would end with the old server. Then the command waits up to 15 seconds, and after that it refuses, names the chat and changes nothing. It also refuses when the server does not say whether an agent works. Each refusal names the command with which you go on all the same, and says that the work of that moment is lost. To go back, run it with the older package. A package with another checksum and a package of Orca are refused. The package has no signature yet, so get the checksum from the person who built it.
- **Without a package it checks and repairs.** `ikarus onboard --step service` changes nothing when all is right. It starts a service again that failed too often.
- **Memory.** The server, its terminals and its agents together take at most a quarter of the memory, but the limit is never below 1.6 GB, because the server and one agent need about 1.2 GB. At the limit the system stops agents and programs in terminals before the server. With less than 2.7 GB of memory the command says so and sets nothing up. To try it there all the same, first write the file `~/.config/systemd/user/ikarus.slice` yourself, with the line `[Slice]` and below it a line such as `MemoryMax=1300M`. An older limit of a quarter that is too small is made larger by the next run. To change it, edit `MemoryMax` in `~/.config/systemd/user/ikarus.slice` and run `systemctl --user daemon-reload`. Open terminals stay. On a computer with many agents at work the limit can be too small, so look with `systemctl --user status ikarus.slice`.
- **After you sign out** the server goes on only with `sudo loginctl enable-linger "$USER"`. The command tells you when that is missing and never changes it.
- **Port 6868** is the only one for other computers. When another program has it, the command and `journalctl --user -u ikarus-serve` say so, and the server takes it as soon as it is free.
- **Your own settings** for the service go into a file in `~/.config/systemd/user/ikarus-serve.service.d/`. When you changed `ikarus-serve.service` itself, each command refuses, names the file and changes nothing. Move your lines into a file in that folder, each below the heading of its part such as `[Service]`, and delete the changed file. After a later change in that folder run `systemctl --user daemon-reload` and `systemctl --user restart ikarus-serve`. Open terminals stay.
- **Take it away** with `ikarus onboard --step service-off`. It refuses while a terminal is open, while an agent works in a chat or waits there for your answer, and when the server does not say whether one does, which can be so in the first seconds after its start. The refusal names the chat. Wait until the agent is done. When it hangs, run `systemctl --user stop ikarus.slice` and then the command again. That ends the agents and all terminals of Ikarus, and what they do at that moment is lost. Your data stays, and so do your files in `ikarus-serve.service.d` and a memory limit that you changed.
- **Damaged program.** The same package does not repair files that you changed or deleted in the program folder. Delete the folder `~/.local/share/ikarus-server` and set the service up again. Your data is not in there.
- **A new version that does not start** stays chosen. Run the command with the older package.
- **One run at a time.** When two start at the same moment, one of them ends with an unclear message. Run it again.
- **A killed run** can leave up to 280 MB, which the next update removes.
- **The server died during an update.** The next start connects your open terminals again. When it cannot tell which helper program has them, it changes nothing, and `journalctl --user -u ikarus-serve` names each one and says why. Their programs run on, and each start of the server looks again.

The program lives in `~/.local/share/ikarus-server`. Orca can run beside it in the same login, nothing of it changes. Which commands agents can use there stands in [Commands of the app on Linux](app-commands.md).

## The single files

These files give every agent on this computer the Ikarus rules, permissions and hooks. `~/.local/bin/slop --version` must work first, because the hooks need that program and commands can be refused without it. The hooks call it by its name `~/.local/bin/ikarus`. When another program has that name, the installation says so and the hooks keep `~/.local/bin/slop`. The guards of Codex and agy also ask `~/.local/bin/slop` when `~/.local/bin/ikarus` is gone, for example after you go back to a version before 1.2.0. Run `slop install` from `~/.local/share/slop/current` then, so the hooks of that version are back. After a source build, do the [First install](releases.md#install-or-update-from-a-release) with your own file.

Run the commands in any folder. Only in a rendered checkout of Ikarus they take the files of that checkout. On a first install the preview often offers a merge for `.claude/settings.json`, because Claude Code has already written that file. That is normal, and your own settings stay. Use the `--adopt` command from the preview. A plain install skips that file. If the preview asks for `chmod go-w`, run it on the named file in your home folder, for example `chmod go-w ~/.claude/settings.json`. On Ubuntu your group can change new files, and the install refuses that.

## The settings folder

Your own settings for Ikarus are in `~/.config/ikarus`. A computer that has only `~/.config/slop` keeps using that folder. There, read `~/.config/slop` wherever a guide says `~/.config/ikarus`, and do not create the new folder beside it. As soon as `~/.config/ikarus` exists, only that folder counts and `ikarus doctor` reports that both exist. Versions before 1.2.0 read only `~/.config/slop`, so rename the folder only when no worker runs one of them. The folder `~/.config/slopmeister` is a different one and stays.

## Preview and install

Use the [two-host trial](releases.md#try-a-fix-before-release) for binary fixes. Merge and validate each fix on both hosts before publishing a batch. Binary rollback leaves home entries alone. Preview them again before restoring any settings.

Use a verified release. Check the target home and review the intended files before installing.

Outside a source checkout, if your overlay has a [bot manifest](orca.md#bots), run `ikarus install --diff` to preview the combined built-in and private planets. Preview, install, `ikarus install drift` and `ikarus doctor` can save and reuse a private copy under `~/.local/share/slop/dist/<hash>/`. Preview leaves installed settings unchanged. Keep copies that supply linked bot skills. Deleting them breaks those links. `ikarus update` refreshes existing bot folders' delivered skill links from the newly selected release while leaving local files, own skills and unreviewed roster edits untouched. If `paths.skills` is configured in `config.toml`, bot links continue pointing to that custom directory.

To install from [matching sources](testing-rust.md#stage-the-rust-workspace), render and preview from the checkout root.

```sh
ikarus render
ikarus render --check
task home:diff
ikarus install --diff .claude/CLAUDE.md .codex/AGENTS.md
```

The preview keeps one line per pending action. For `bot.json` and `settings.json`, indented lines show added, modified and removed fields after any merge. For example, a change to `release` alone shows the new digest and, if the installed file still matches the install record, the old digest. The preview hides old digests from edited or untracked manifests. Permission lists show added and removed rules. `ikarus install --diff --json` includes the same lines in `message`.

The preview shows only known field names, selected settings, digests and recognized public rules. It marks other data as `[redacted]`. Invalid global tool settings stop the merge. If a replacement can proceed but the old JSON cannot be compared, the preview reports that the summary is unavailable. It marks truncation after 512 detail lines across files. Review hidden changes locally before approval. Select fewer files to narrow a long preview.

If the preview shows only plain install, merge or link actions, use `ikarus install` with the same selection after approval. For example, run `ikarus install .claude/CLAUDE.md .codex/AGENTS.md` for the selection above. When the preview offers `--adopt`, use `ikarus install --adopt <digest>` with the same selection only after reviewing the replacements and merges. Repeat the preview if the files change.

With a release installed, `ikarus install --diff .local/bin/op` previews the Rust [1Password wrapper](1password-access.md). A full install or `ikarus install .local/bin/op` links a missing entry to the active release. For the original Python launcher, review the preview and run `ikarus install --adopt <digest> .local/bin/op` to back it up and replace it. Other files and links stay in place with `preserve foreign`. Use `ikarus install --rollback .local/bin/op` to restore the previous launcher or undo a new link.

A full `slop install` or `slop install .local/bin/ikarus` links `~/.local/bin/ikarus` to the active release. It leaves any other file or link there untouched and prints `preserve foreign`. Debian and Ubuntu have a Scheme compiler package with the same name. `slop doctor` warns you when another `ikarus` comes first in `PATH`. Run `slop install --rollback .local/bin/ikarus` to undo a new link. Hooks that call this name then give no notice until the next full `slop install`, which sets the link again. The guards keep working.

Use `task home:install` only for an approved full installation. It checks the render and then does the same as `ikarus install --all`. Review the [permissions](permissions.md) and [bot definitions](orca.md#bots) separately.

After editing `bots.toml`, refresh all local bot profiles. Every profile records the hash of the whole roster. Run `ikarus install --diff` and review each changed `.orca/bots/<folder>/.slop/bot.json`. To refresh just these files, pass their paths to the preview and then to `ikarus install`. Check the registered name and host against the roster. A [settings change in Orca](orca.md#switch-a-bot-or-restore-its-defaults) needs no refresh. A stale roster, a changed identity or an edited profile blocks bot access to 1Password.

Repeat the preview and run `ikarus install drift` and `ikarus doctor`. Preserve existing edits, backups and private files. Review any adoption request against the live content. Stop on unsafe paths or changed ownership. Use `ikarus install --rollback <managed-path>` only after confirming the prior content and the replacement target. Never print live settings or saved approvals.

Use `ikarus install clean` to preview retired files. Apply only an approved cleanup with `ikarus install clean --apply`. Changed, linked or referenced wrappers need separate review. Leave running sessions on their pinned releases.

## Refresh a copied private overlay

Use a trusted local Git checkout with the complete private overlay under `slop/`, including `bots.toml` and the jobs it names. Use a reviewed full commit ID. A linked checkout stays under Git control and cannot use this command.

```sh
ikarus render --overlay /path/to/private-checkout --revision <full-commit-id>
```

The command reads committed data only, checks and renders it privately, then switches `~/.config/ikarus/overlay` and records the commit in `overlay.source` beside it. It accepts regular Markdown, JSON and TOML files without execute bits, up to 1,024 files and 16 MiB in total. It leaves public output and installed profiles alone. Review `ikarus install --diff` outside the checkout before installing. If the roster changed, refresh profiles as above.

Run `ikarus render --rollback` to swap back to the prior copy and revision. Repeating the same refresh keeps that backup. Each new switch saves the previous files in a private `overlay-backup-*` directory. The `overlay.previous` file identifies the latest backup and checksums. If either copy changed, save your edits separately and restore the expected files before retrying. After interruption, check both copies and their revision markers before any further changes. After rollback, preview and install again if you applied the newer files.

### When a worker still uses an older version

An ordinary restart of a worker runs the stored version that started it. That version reads today's overlay (the private settings). If it cannot read the overlay, the worker cannot restart this way. Before `ikarus render --overlay` and `ikarus render --rollback` write anything, they check each stored version that a worker on this host still uses. They ask if it can read the new overlay and still finds the planets of its workers. If a version can read the live overlay but not the new one, the command stops and changes nothing. It names the version, its workers and the file. For `bots.toml`, it also names the line. Fix the overlay, or restart those workers with `--redispatch --upgrade`, and run the command again.

A version that already cannot read the live overlay stops nothing. The output names that version, the reason and its workers. When a version has more than three workers, the output gives their number and three names. The same applies when a stored version is gone, has changed or cannot answer. A worker whose folder is gone counts as finished, so the check skips it.

`ikarus install` never stops for this reason. A restart reads the live overlay directly, also when it is a linked checkout, so an install takes no restart away. `ikarus install` only tells you which versions already cannot read the overlay, for example after a linked checkout moved. `ikarus install --diff` and `ikarus install --rollback` do not ask. In versions up to 1.2.0, a skill name in `bots.toml` that the version does not know stops a worker from restarting. Later versions restart the worker. An install still refuses such a name.

## macOS job logs

Before enabling or updating generated jobs such as `ikarus-meter`, `ikarus-weekly` and `ikarus-starlog`, check that `~/Library/Logs` is a real directory you own and can write to. Other users must not be able to change its contents. Prepare two regular files per job, for example `ikarus-weekly.out` for output and `ikarus-weekly.err` for errors. Only your account should be able to read or write them. Stop if a path uses a link or has unexpected ownership or permissions.

`ikarus node units --check` compares the job definitions. Activation does not validate the log destinations. Check both files after the first run.

## Jobs with an old name

Up to version 1.2.0 the names of the jobs started with `slop-`, and the recap was called `slop-glean`. `ikarus doctor` and `ikarus node units --check` name each old job that is still there. Run `ikarus node units` once to change over. It loads the new job first and takes the old one away after that. A server that runs all the time stops for a moment, because two of them cannot share one address. If the change stops half way, run the command again.

- If you gave an old job its own settings, for example in `slop-weekly.service.d`, the command changes nothing and tells you the new name for that folder. Rename the folder and run it again.
- Your old schedule files `glean.json` and `glean-paused` keep working. A pause marker is the only pause that stays. A job that you only stopped or disabled starts again.
- If you switched a job off with `systemctl mask`, the command changes nothing and names the link. Remove the link and run it again.
- An old job that is switched off in your settings has no new job that replaces it. `ikarus node units --check` names it. Stop and remove it as the [host meter guide](host-meter.md#uninstall-and-rollback) shows for one job.
- The old log files stay in `~/Library/Logs`. Delete them when you no longer need them.
- Version 1.2.0 does not know the new jobs. Before you go back to it, stop and remove them as the [host meter guide](host-meter.md#uninstall-and-rollback) shows for one job. If you have `starlog.json` or `starlog-paused`, rename them to `glean.json` and `glean-paused`, because 1.2.0 reads only these. Otherwise a paused recap starts again. Then run `ikarus node units` with the old version.

## Optional weekly sessions

On macOS, check the [job logs](#macos-job-logs) before setup or updates. Use `ikarus node schedule weekly` for updates or `ikarus node schedule starlog` for a recap. The old word `glean` still works. These commands can start workers. Each requires an owner-only file in `~/.config/ikarus/` named `weekly.json` or `starlog.json`. Files in `~/.config/slopmeister/` still work when the first folder has none. Use absolute directories and a declared planet.

```json
{"checkout":"/Users/demo/dev/ikarus","repository":"/Users/demo/dev/shop","plot":"example-app"}
```

Without its file the job ends with an error that names the file. To pause it, create a matching `weekly-paused` or `starlog-paused` marker under `~/.config/ikarus/` or `~/.config/slopmeister/`. Check managed services with `ikarus node units --check`. Review [weekly sessions](weekly-sessions.md) before enabling a schedule.
