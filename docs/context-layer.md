# Find the project's knowledge

The vault holds your project memory in a folder of Markdown notes on your computer. A planet, the set of rules for one project, tells each agent where to look. An agent reads its project's notes before it works. When a task closes, the agent updates and commits the notes the task touched, so the next agent starts with more.

[Overview](../README.md) · [All documentation](README.md) · [Planet composition](plot-shape.md)

## One name, one entry point

A launchable planet uses one name for its declaration, working rules and vault entry point:

| Place | Holds |
|---|---|
| plot.toml in its [planet directory](../assets/plots/) | Task source, optional source history, repository capability, agent commit permission and resources. |
| A directory under [plots/](../assets/plots/) | Working rules and the context pointer. |
| `fields/<name>/CONTEXT.md` in the vault | An index of the project's knowledge. |

The vault folder convention applies to our own projects too. A small project may need only its context note. A larger one uses the vault's field skeleton for its record, conventions, tickets and projects.

The [launcher Git policy](launcher.md#git-in-a-prepared-worktree) owns agent commit and shipping authority.

A planet without a repository omits that section and supplies its vault context and session rules. A freeform planet may also declare a repository without changing its workflow or vault task source. `target.repository.default` names the local checkout for a repo-less area task; a different source repository can still be passed explicitly. `--directory` chooses a Git-free session for any planet, and planets without a default keep that route when no repository is passed. Where a vault is set up, repository workers and directory sessions both receive its file grant and shared vault skills, regardless of task source. Without a vault, a launch grants none and the session works from its repository and documents. A `SLOPMEISTER_VAULT` that names a missing folder, or a link at `~/.slopmeister/vault` that points nowhere, still stops the launch. Ikarus owns their configuration. The vault owns knowledge and document conventions, routed through `_system/guidelines/README.md`. It receives no rendered configuration. A worker in either kind of workspace can follow a planned task or work freeform. See the [session walkthrough](session-walkthrough.md#what-the-worker-receives).

## Follow pointers before searching

```mermaid
flowchart LR
    L["Planet context pointer"] --> C["Vault context note"]
    C --> N["Exact note or section"]
    C -. "No answer" .-> S["Search, then open"]
```

The [code base](../assets/plots/code/plot.md) owns the read-first instruction and search fallback. Each planet's `target.md` names its context path. Planet policy can precede that pointer. The [inject middle planet](../assets/plots/inject/target.md) passes that point through, adding its vault-ownership rules.

- Planets composed on the inject template also read every note in the vault's `conventions/` folder when it exists. Their [conventions fragment](../assets/plots/inject/conventions.md) owns this and the bloat-report duty.
- Freeform planets compose on the [freeform base](../assets/plots/freeform/plot.md), which owns their discovery instructions and workflow whether the worker uses a repository worktree or a directory.
- Project-specific planet rules may keep task state and implementation outcomes in their tracker, and product documentation in the repository or tracker. The vault holds the operator's own record.
- A repository planet may have its own context index pointing to repository files. It must not copy vault facts. The inject template keeps context in the vault.

The normal route takes two opens, the context index and the note it names. Copying those notes into a summary creates another place for facts to drift. The [renderer tests](../crates/slop/tests/setup.rs) pin one correct context path per code planet and preserve each template's rules independently of source history.

## Search the notes

`ikarus mainframe search <words>` finds a note by words in one question. Each line of the answer names a note, the line in it, its date and the text there, and the best note stands first. A newer date decides between equally good notes.

```sh
ikarus mainframe search Rechnung greenhouse
ikarus mainframe search --field garden ladder
```

Upper case, umlauts and parts of a word make no difference, so `rechnung` also finds `Steuerrechnung`. A whole word counts more than a part of one. A short word that is part of many others, such as `art`, can therefore bring notes that you did not mean. Give a second word then.

- **Your own planet and the shared notes.** The search reads `fields/<planet>`, `knowledge` and `_system`. The planet comes from the record that the launcher left in the workspace. Words, options and variables cannot name another one.
- **One more project of the operator.** `--field <name>` adds a field from the second column of the table directly below the heading `## Own projects` in `fields/_INDEX.md`. The table has the head `| Field | ID |` with more columns if you like, and a bar at both ends of each line. The same ID in any other table closes the field, and a fenced code block, a comment, also one of Obsidian between `%%`, or a line that starts with HTML closes all of them. Every other field is closed. A closed field, one that is not listed and one that does not exist get the same refusal. Without a readable index note every field but your own is closed.
- **Bots.** In its own home a bot finds the shared notes and those of its planet. With several planets it names one for each question, such as `--field shop`, because the notes of two clients never stand in one answer. Without a name it gets the shared notes and a line that says how to name one. `--field` also opens a project of the operator. A bot that the [bot list](orca.md#how-bots-are-built-and-installed) marks with `search_all_planets = true` can name every planet, which is each name with a `plots/<name>/plot.toml` in your private settings and a folder of notes. The planets come from the private record `.slop/bot.json` that `ikarus install` writes, so install after each change of the list. Until then each bot gets only the shared notes, and so does one that the list no longer names for this computer. The answer says so and names the command. An edited record opens only the shared notes too, until the named command puts it back. A record of an older release names no planets and opens only the shared notes too.
- **No planet.** From a folder that no launcher prepared, only the shared notes are searched, and the answer says so.
- **Left out.** Links, hidden files and the folders `_archived` and `retros` are never searched.

This keeps a worker's search inside its task. It is no wall, because an agent that changes into the workspace of another planet or the home of another bot asks as that one, and a program of the same login can read the files anyway.

The [vault settings](vault-version-control.md#search-and-off-switch) name the way to turn the notes off.

## Write the context note

Use the [example vault](../examples/vault/) as a starting point, or an existing template owned by your vault. Keep the context note short and use the shape below.

| Part | What to write |
|---|---|
| Opening paragraph | What the project is. |
| Routing table | Six rows in order, listed below. Each names an exact note or retrieval query and says what it answers. Write `none` when nothing applies. |
| Repositories | Location, machine access, how to run and how to test each repository: short default local and live test routes (or pointers to their owners), known limits and last-worked date (`YYYY-MM-DD`). Say when there is no repository. |
| Closing reminder | This is an index. Facts owned by other notes stay in those notes. |

The routing rows are:

1. Stack and environments
2. Services
3. Working rules
4. Open work and current state
5. Decisions
6. History

A folder is not an exact pointer. Empty cells leave the reader guessing. Repository facts are the index's only standalone facts because no other vault note owns them.

## Onboard a project

1. Your own projects stay in your private overlay, never in the public checkout. Declare one there with the name you want to read. That name gives the folder `my-app`, and `plot.toml` keeps the [display name](plot-shape.md#display-name) when its spelling differs from the folder. For another folder run `ikarus plots declare <folder> "<name>"`. The command asks for the task source and whether the project has a repository, then for the commit permission. Review the exact TOML and type literal `yes` to write it. On a computer that has only `~/.config/slop`, use [that folder](home-install.md#the-settings-folder) in the commands.

   ```sh
   (umask 077; mkdir -p ~/.config/ikarus/overlay/plots)
   cd ~/.config/ikarus/overlay
   ikarus plots declare "My App"
   ```

2. Write `plots/my-app/target.md`. A declared planet needs no other fragment. Name the project and where its knowledge is, for example "The project of this session is `my-app`. Read the README of its repository first." With a vault, name its context note as the [example](../assets/plots/example-app/target.md) does. More options are in the [planet shape](plot-shape.md).
3. For a repository planet, keep `slots.none = true` when it has no stack, or declare resources in the same TOML file following [slots](slots.md#the-definition).
4. Where a vault is set up, create `fields/<name>/CONTEXT.md` with the shape above before the first dispatch. Without a vault, skip steps 4 to 7. Keep repository facts in the repository and route to them from the note.
5. For a client planet, add an owning note for accounts, access routes and open questions under the vault's documentation conventions. Credentials stay in the password manager.
6. Add the field's row to the vault's field index at `fields/_INDEX.md`.
7. When the field has its own task list, create `To-Do/<name>.md` with a `## Active` and a `## Done` section and add its row to `To-Do/README.md`. The file name is the key the `vault-todos` helper accepts, and no code changes.
8. Check it from your home folder with `cd ~ && ikarus plots show my-app`, which prints `inject` for a repository planet. This needs the [installed program](releases.md#install-or-update-from-a-release), as does a launch. `ikarus plots list` there shows shipped and own projects together.

The [launcher procedure](../assets/skills/launch-agent/SKILL.md) covers the first launch. New tickets and projects inside a planet's area use its vault skeleton and current context.

## Private identifier patterns

`ikarus quality` can reject local private identifiers before they enter a commit. Keep the patterns outside the repository in an owner-only regular file. The file must belong to the current user, be readable by that user and grant no group or other access. A symlink or a file inside the repository is refused.

Set `SLOPMEISTER_PRIVATE_PATTERNS` to select the file. Without that variable the checker uses `~/.config/slopmeister/private-patterns`. A missing, unreadable, unsafe or invalid file fails the quality check.

Write one regular expression per line. Matching is case-insensitive. Blank lines and lines beginning with `#` are ignored. Supply at least one valid pattern. [The import guide](orca-import.md#check-before-it-goes-public) describes `private-reviewed.toml`, which lies beside this list. Keep actual names and patterns out of repository files, tests and shared logs.

The checker scans file names, tracked and non-ignored untracked content, the Git index and outgoing history from the merge base with `origin/HEAD`. Use a complete clone and scan pull request text with `ikarus quality --pr-text <file>`. The identifier scan is separate from build checks. Stop if the private file cannot be verified.

## Offboard a project

1. Revoke the upstream access token unless another planet still uses it. Agree shared-token revocation with the operator first.
2. Revoke the secret-store service-account token upstream unless another planet still uses it.
3. Remove the profile directory under `~/.config/slopmeister/access/<plot>/`. Remove the protected token file at the profile's absolute `token_file` path unless another profile still uses it.
4. Remove worktrees that hold delivered action copies. Removing a planet does not revoke existing snapshots.
5. Delete or hand back clones as the ownership contract requires.
6. Remove the planet declaration and its roster row.
7. Move the vault field to the archive and repair its entry links.
