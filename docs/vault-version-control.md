# Save and recover vault notes

The vault holds the growing memory of your projects as plain Markdown files on your computer, and you can open them in any editor such as Obsidian. Git tracks each saved change, so you can see what an agent changed and bring back an older note. By default the Git history sits outside the vault at `~/.local/share/slop/cellar.git`. Syncing with Google Drive is optional.

[Overview](../README.md) · [All documentation](README.md) · [Context and ownership](context-layer.md) · [Scheduled history](vault-history-scheduled.md) · [macOS vault history access](vault-history-macos.md)

> [!IMPORTANT]
> Keep Git metadata outside the vault. Never copy a Git directory into a mirror.

## Where the vault lives

`ikarus onboard` asks once where your notes should live and does the rest. Enter takes the folder that it proposes.

- **A new folder.** The proposal is `~/Mainframe`, or `Mainframe` inside `~/My Drive` on a Mac where Google Drive for desktop mirrors that folder. It gets four short notes that tell an agent where to start.
- **A folder that you have.** Name it. Any folder works, also one of Obsidian or a Git repository. Ikarus changes nothing in it.
- **`drive`.** On a Mac this takes the mirrored folder. On Linux nothing changes yet, because [the sign-in to Google Drive](drive-access.md#sync-on-linux) is a step for you. Run the command again afterwards and name the folder.
- **`none`.** This computer then [works without notes](#work-without-notes).

Without a person at the keyboard it takes `~/Mainframe`, or the place in your own settings file, and says so. It never picks the folder of Google Drive without a question. A folder that is in use stays in use and nobody is asked. Two folders that both hold notes stay as they are, and the list at the end names them.

The place stands in `~/.config/ikarus/config.toml`, and `~/.slopmeister/vault`, where agents look, becomes a link to it.

```toml
[paths]
cellar = "/home/you/Mainframe"
```

`ikarus doctor` then asks for `paths.bundle`, a folder for a copy on another disk. Without a second disk that one line stays. Use `ikarus doctor --mainframe examples/vault` for the public example.

### Move the notes

```sh
ikarus mainframe place ~/Notes
```

This makes, takes or moves the folder, and every agent that starts afterwards uses the new place. An agent that already runs keeps the old folder, and the command says so before it moves. Let it save its notes and end it, or start a new one. Ikarus does not start such an agent again in its workspace, because its rights name the old folder.

- **Nothing is deleted.** The old folder stays and the command names it. A real folder at `~/.slopmeister/vault` gets the name `vault.before-<date>` beside it, because the link needs its place. Delete the old folder when you miss nothing.
- **A stop loses nothing.** Run the same command again and it goes on. Notes that were written into the old folder meanwhile come along. A note that changed in both places is named, and the old version stays in the old folder.
- **Two folders with notes are never mixed.** The command stops and says what you can do.
- **A synced folder on Linux is not moved**, and neither is any folder with `cellar.sync = "drive"`. The sync would take the move for deleted notes. Switch it off first.
- **`SLOPMEISTER_VAULT` and `SLOP_CELLAR`** win over the settings. When one of them names another folder, the command stops and names it.

## The history of the notes

The history begins as soon as the folder is there. It lies in `~/.local/share/slop/cellar.git` or the path in `paths.cellar_git`, always outside the notes. A place that would hold the history is refused. Without Git the folder is made all the same, and the next run adds the history.

The history keeps files. Links and other Git repositories inside the folder are not saved. The command that makes the history names them once. Later saves leave new ones out without a word. Without a name in your Git settings the history uses the name Ikarus. All writers share one lock.

## Everyday commands

Run `ikarus mainframe status --porcelain -- note.md` before editing. Commit only named paths with `ikarus mainframe commit "Update notes" -- note.md`. Confirm a clean result. A busy lease returns exit 75. Retry later. Leave another writer's changes untouched.

### A note committed on the other host

With `cellar.sync = "drive"`, run `ikarus mainframe adopt -- note.md` on a change. On every other host, macOS and Linux, compare the note's hash with the one its sender names and commit the note on a match. On mismatch preserve both revisions and compare them before committing.

### Runtime overrides

Use `SLOP_CELLAR` for a temporary choice or configure permanent paths as described below.

### Search and place

`ikarus mainframe search` reads the notes at each question, four files at a time, and keeps no copy of them. A folder `~/.local/state/slop/search/` from an earlier build is no longer used and can be deleted by hand. [Context and ownership](context-layer.md#search-the-notes) says which notes an agent can find.

`ikarus mainframe place` prints the folder that agents use, or that there is none. Agents take `SLOPMEISTER_VAULT`, else `~/.slopmeister/vault`. The commands for the notes take `paths.cellar`. After `ikarus onboard` or a [move](#move-the-notes) both are the same folder. `ikarus doctor` names both when they differ.

## Work without notes

To work without notes on a computer, answer `none` when `ikarus onboard` asks. Later turn them off in `~/.config/ikarus/config.toml` and run `ikarus onboard` again.

```toml
[features]
mainframe = false
```

- A new agent gets no folder for notes and no rule that sends it there. An agent that already runs keeps the rights it started with until it ends.
- `commit`, `adopt`, `init`, `place <folder>`, `todos --apply` and `questions --out` save nothing and end with exit 1. The first two name the files whose text was not saved. Every other command for the notes says in one line that they are off and ends with exit 0.
- The timers of the notes go away. A timer that you changed or stopped yourself stays as it is. On a Mac the jobs stay and do nothing.
- Your notes and their history stay as they are. Remove the line and run `ikarus onboard` again, and everything is as before.

`ikarus mainframe` answers a worker without notes the same way. A single planet goes without notes with `mainframe = false` under `[target]` in its `plot.toml`, see [planet fields](plot-shape.md). Update Ikarus on every computer before you add that line, because an older version refuses the file.

## Scheduled history

See [scheduled vault history](vault-history-scheduled.md).

## Merge a conflict copy

When two hosts commit the same note between two syncs, both commits succeed and the sync puts the older text aside as a [conflict copy](drive-access.md#sync-on-linux). Every `ikarus mainframe` command except `obsidian` and `search` then prints one line per copy on stderr, on each host, until the copy is gone. The line names the note, the copy and `git merge-file --union <note> /dev/null <copy>`. The empty base keeps every line of both versions, so a changed line stands there twice and a deleted line is back. Look at the result, commit the note by name, then remove the copy. If the command fails, for example because the note was moved, keep the copy and merge it by hand.

For a merge without doubled lines take a committed version of the note from before the edits of both files as base instead of `/dev/null` and leave out `--union`. A base that already holds one side's edit makes the merge revert that edit without a mark. When unsure take an older version, which only marks more overlaps. `task vault:lint` also reports numbered copy candidates such as `note (1).md` when `note.md` exists. Compare them and keep both until reviewed. A matching filename is not deletion authority.

## When the job stops

Use the [job diagnostics](vault-history-scheduled.md#when-the-job-stops) before retrying.

## Compare a numbered copy

`task vault:lint` fails on numbered candidates such as `x (1).md` beside `x.md`. A candidate can hold unique content. Compare both files and keep both until the operator decides. These are not bisync conflicts. For duplicates still in Drive, follow [sync recovery](drive-access.md#sync-on-linux).

## Give the applet access

Follow [macOS applet consent](vault-history-macos.md#give-the-applet-access).

## Recover after loss

Use the lost machine's own verified bundle when available. Check a surviving peer bundle before using it, because it can lack commits the lost machine made. Recover with this command.

```text
task vault:init -- --from-bundle <bundle>
```

Without a bundle, `task vault:init` starts a new history for the notes that are there.

`task vault:init` stops with `repository already exists` when the vault's Git directory exists. That directory is `~/.local/share/slop/cellar.git` or the path in `paths.cellar_git`. If it is damaged, move it elsewhere and keep it for diagnosis. To restore from a bundle, also move any notes still in the vault folder to a safe place. `--from-bundle` needs an empty vault folder and otherwise stops with `restore needs an empty folder`. Without `--from-bundle`, the command keeps the notes and starts a new history. The old history does not come back.

## Test mainframe

The Rust command defaults to `~/.slop/cellar` with history in `~/.local/share/slop/cellar.git`. Select notes with `SLOP_CELLAR`. Set `paths.cellar`, `paths.cellar_git` and `paths.bundle` in `~/.config/ikarus/config.toml` for permanent paths. Point `paths.bundle` to a folder that syncs to another machine and give each host its own file name, because every host has its own history. `ikarus doctor` reports a missing setting. Drive mode on macOS uses the synced `Backups` folder without it. To share the legacy lock, use the same external Git directory. If group or others can write there, run `chmod go-w` on that directory first.

Git sync needs an explicit private `origin` and common history. Conflicts stop sync. Set `cellar.sync` to `"none"` for local work or `"drive"` for mirrored files. Give each host a unique `cellar.alias`.

On Linux set `cellar.drive.remote` to the rclone folder and `paths.documents` to the documents mirror. Before initialization run `ikarus mainframe drive-sync --resync` into an empty folder. Preserve any previous copy for [recovery](drive-access.md). Later run `ikarus mainframe drive-sync` without flags. Keep the Git directory outside the mirror.

Run `ikarus mainframe init`. Check `ikarus mainframe status --porcelain -- note.md` before editing, then run `ikarus mainframe commit "Update note" -- note.md`. Retry exit 75 later. For a change from another host follow [the rule above](#a-note-committed-on-the-other-host).

Run `ikarus mainframe sweep` to snapshot notes and refresh the recovery bundle. Test `ikarus mainframe init --from-bundle <bundle>` in a spare home with an empty folder and unused Git directory. Compare `ikarus mainframe log` and restored files. `ikarus mainframe log -- note.md` lists only the commits of that note, also after its deletion. Run `cargo test --locked -p slop-cellar` for disposable examples.
