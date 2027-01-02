# Bring a release of Orca into this repository

Three commands look at a release of Orca, copy it untouched into this repository and prove later that it is still the same. Nothing of the release runs, no hook, no script and no file rule.

[Overview](../README.md) · [All documentation](README.md) · [Orca and bots](orca.md)

> [!NOTE]
> Orca v1.4.329 is in this repository. Its makers are Lovecast Inc. and its licence is [MIT](../orca/LICENSE). [NOTICE](../NOTICE) names what else belongs to others.

> [!IMPORTANT]
> Release 2.0.0 has no `ikarus fork`. Until the next release, [build Ikarus from `main`](../README.md#build-from-source) and run the commands on this page in the same terminal. That build also calls itself 2.0.0, and the commit behind the number tells them apart.

## Where the files are

| Place | What it holds |
|---|---|
| Branch `orca-releases` | One commit for each release, with exactly its files |
| Folder `orca/` | The same files on the branch where you ran the import |
| `orca.lock` | The release, its tag, commit, tree and date, and our commit on the branch |

The tag and the history of Orca stay outside, so a tag of Orca never starts a release of Ikarus.

Every build of ours starts from a copy of `orca/`, as [the page for the Mac](mac-app.md) and [the page for the phone](phone-app.md) show. Never build inside `orca/`, because that changes its files.

## Check before it goes public

Everything in this repository is public, also an older commit. So look at a release first, in a folder outside this repository.

```sh
ikarus fork check <folder with the release>
ikarus fork check
```

The first command reads the whole folder. The second one reads what your branch brings into `orca/`, in the index, in each commit since `main` and on the disk. It compares with `main` and needs the whole history, so after a clone with `--depth 1` run `git fetch --unshallow origin` first. `task quality` runs it in every pull request. Each finding is one line with the path, the rule and the reason. What was found there is never printed.

| Rule | What it looks for |
|---|---|
| `secret` | Keys, tokens, passwords in an address, and packed or very large files that it cannot read |
| `private` | The private words of this computer, the same list that `ikarus quality` reads |
| `licence` | Licences with more conditions than ours, unknown licence texts, and fonts, sounds, patches and copied files without a text that belongs to them |
| `name` | Places where the app calls itself Orca, uses the system names or links of Orca, or names its makers, and pictures that may be its logo |
| `reviewed` | An entry of the lists below whose file is gone or has changed |

A person looks at each finding. A file that may stay as it is gets an entry in `fork/reviewed.toml`, after the yes of the person who decides about this repository.

```toml
[[file]]
path = "src/example.test.ts"
sha256 = "<the 64 characters from shasum -a 256 orca/src/example.test.ts>"
rules = ["secret"]
reason = "An invented token for a test"
```

Entries for the rule `private` never go into that file. It is public, and entries for this rule would say which files match private words. They have the same form and stand in `private-reviewed.toml` beside the list of private words on each computer, by default in `~/.config/slopmeister/`. That file belongs to you alone with mode 0600, lies outside the repository and names no other rule. `fork/reviewed.toml` refuses the rule `private`. A missing file lets nothing through, and a file that others can read is refused. Copy it to a new computer together with the list of private words. A checkout without `orca/` ignores it. Never copy a finding of this rule into a commit, an issue or a pull request.

The path starts inside `orca/`. An entry counts for these bytes at this path and for the rules it names, never for a folder or a kind of file. When the file changes, it is open again. `ikarus quality` reads the same entries for its private words and keys, and only for files in `orca/`. When a branch changes the list, the check reads every file in `orca/` again.

The check has limits. It knows the shapes of common keys and the usual fields for a name, so a new shape passes. The bare word Orca in code is no finding, because about 10,000 files use it. Pictures count as covered by the licence of the whole release, also logos of other companies. Our list of private words exists only on our computers, and the checks at GitHub use an invented one, so run the check on your computer before the first push. Without a list it says so and fails. [Run the tests](../CONTRIBUTING.md#run-the-tests) has the lines that create one with a made-up word.

## Import

Only the maintainers of this repository bring a release in. Start on a task branch without open changes.

```sh
ikarus fork import v1.4.329
git commit -m "Bring Orca v1.4.329 in"
ikarus fork verify
```

The import pushes nothing. `ikarus deliver` sends the branch `orca-releases` together with your branch, both or none, because `verify` needs both. It does so only when your branch brings a new or changed `orca.lock`, and only from this repository. `ikarus deliver --check` shows the commit as `orca_releases` and sends nothing.

Delivery stops when `orca/`, `orca.lock` and the commit are not the same release, or when the commit is not exactly one new commit over the branch on the server. It never replaces or deletes anything there and sends no tag. This push may take 15 minutes, every other one 90 seconds. When the time runs out, the message says what the server has and how to look again before you repeat it.

Never open a pull request from that branch, and look into `.github/workflows` of the release first. GitHub would start its workflows from there, those for pull requests and those for a push to any branch. Inside the folder `orca/` it starts none. `--from <folder or https address>` reads another source than the public Orca repository. Give it to `verify` too.

The import stops before it changes anything when the release holds a part of another repository, a link that could leave the release, a control character in a name, or two names of files or folders that differ only in upper and lower case. It also stops when `orca/` is there already with the same or a newer release.

### A newer release

The same command puts a newer release in the place of the older one. Start on a task branch without open changes.

```sh
ikarus fork import v1.4.330
git commit -m "Bring Orca v1.4.330 in"
ikarus fork verify
```

The branch `orca-releases` gets one new commit on top of the one that `orca.lock` names. The folder `orca/`, `orca.lock` and the release in `fork/brand.json` change together. The names of the release in `fork/brand.json` follow `orca.lock`, so never change one of them by hand. The command does not look whether our changes still fit. See [below](#see-whether-our-changes-fit-another-release) for that.

It stops before it changes anything in these cases.

- `orca/` differs from the older release, in the last commit or on the disk.
- A file lies in `orca/` that is not part of the release, also one that Git ignores, such as a build result. The change of the folder would delete it, so move it away.
- The branch `orca-releases`, here or as the server had it last, does not end with the commit that `orca.lock` names. The message says what to do. When the server is ahead, take the newest main into your branch first.
- `fork/brand.json` and `orca.lock` name different releases.
- `fork/brand.json` or `orca.lock` is a link, may be run as a program, or differs on the disk from the last commit.
- Another worktree stands on the branch `orca-releases`.

It does not ask the source about the older release again. `ikarus fork verify` does that, so run it first when you want to know whether that tag moved.

When a later step fails, the older release comes back with its files, its index and its branch. Two imports at once do no harm, also in two worktrees, because the second one stops. Do not change anything in `orca/` while an import runs.

### Back to the older release

A program that is stopped in the middle cannot clean up, whether by Ctrl-C, by `kill` or because the computer goes off. A folder `.orca-` with a random ending then stays, and the next import names it. The same commands also take back a finished import that you have not committed. Run them at the top of the repository.

```sh
git restore --source=HEAD --staged --worktree orca orca.lock fork/brand.json &&
git clean -ffdxq orca &&
rm -rf .orca-* &&
tip=$(git rev-parse -q --verify refs/heads/orca-releases || echo none) &&
if { git worktree list --porcelain | sed -n 's/^worktree //p' | while read -r tree; do cat "$tree/orca.lock"; done; git grep -h '^import = ' $(git for-each-ref --format='%(refname)' refs/heads refs/remotes) -- orca.lock; } 2>/dev/null | grep "\"$tip\"" >/dev/null; then
  echo "An orca.lock names the end of orca-releases, so the branch stays."
else
  git update-ref refs/heads/orca-releases "$(sed -n 's/^import = "\(.*\)"$/\1/p' orca.lock)"
fi
```

The second command deletes every file in `orca/` that is not part of the release. The last step sets the branch back only when no `orca.lock` in any worktree or branch names its end, because otherwise the release belongs to somebody else. Run this only while no other import runs in any worktree.

When Git says that `index.lock` exists and no other Git runs, delete that file and run all commands again. A stopped import can also leave its copy of the release in the temporary folder of the computer, in a folder whose name starts with `.tmp`.

### Back to no release

When the first import was stopped, `orca.lock` is not in the last commit. Only then use these commands. They follow the same rule for the branch.

```sh
git rm -rfq --cached --sparse --ignore-unmatch orca orca.lock &&
rm -rf orca orca.lock .orca-* &&
tip=$(git rev-parse -q --verify refs/heads/orca-releases || echo none) &&
if { git worktree list --porcelain | sed -n 's/^worktree //p' | while read -r tree; do cat "$tree/orca.lock"; done; git grep -h '^import = ' $(git for-each-ref --format='%(refname)' refs/heads refs/remotes) -- orca.lock; } 2>/dev/null | grep "\"$tip\"" >/dev/null; then
  echo "An orca.lock names the end of orca-releases, so the branch stays."
elif [ "$tip" != none ]; then
  git update-ref -d refs/heads/orca-releases "$tip"
fi
```

## Verify

`verify` needs the branch `orca-releases`. A full clone of this repository has it. A clone with `--depth 1` and a clone of your own fork can lack it, so fetch it first, with its name on both sides.

```sh
git fetch https://github.com/Ellebam/ikarus.git orca-releases:orca-releases
ikarus fork verify
```

`ikarus fork verify` asks the source again and compares the tag, the branch, the folder in the last commit and each file on the disk. It reads bytes, rights and links itself, because Git hides a changed line end when a rule of the release allows it. It names up to 20 differences. Files in `orca/` that Git does not track, such as a build result, are not looked at.

A worker's checkout lacks the instruction files of other tools, such as `.claude`, because the launcher delivers its own. `verify` counts them and compares them in Git only. Any other missing file is an error.

## What a build was made of

`node fork/source.mjs out <new folder>` copies the release as the last commit holds it, never as the files lie on the disk, and fetches nothing. It stops when `orca/`, `orca.lock` and `fork/brand.json` do not name the same release. `node fork/source.mjs values` prints what goes into the build.

| Value | What it is |
|---|---|
| `release`, `releaseCommit` | The release and its commit at the makers |
| `tree` | The Git tree of `orca/`, one number for all its files |
| `commit` | Our commit |
| `changes` | The Git tree of `fork/`, one number for all our changes |
| `open` | Files in `fork/` that were changed or are new and not committed, also those that Git ignores. An official build has none |

| Build | Where it says so |
|---|---|
| Mac app | The window "About Ikarus", and `Contents/Resources/ikarus-source.json` without a start |
| Server | Its log, each time it is ready |
| Phone app | `IkarusSource` in its `Info.plist` |

## See whether our changes fit another release

Our changes to Orca are small files in `fork/seam`, each with one line of Orca and our text for it. They were written for one release. This command says for other releases whether each change still finds its line.

```sh
node fork/fit.mjs <repository with the releases> <release that the list fits> <release...>
```

Nothing of a release runs. The program copies the files that our list names out of Git, tries `fork/apply.mjs` on them, and counts the lines again in the clean release. The first line for each release is one of these three.

| Answer | What it means | What you do |
|---|---|---|
| `fits` | Each change has exactly one place | Nothing |
| `repaired` | A file of Orca has moved with all changes of ours in it | Run it again for this release with `--write`, which puts the new path into `fork/seam`, and read the difference |
| `stops` | A change has no place or more than one, our text stands there already, Orca has a file in a folder named `ikarus` in any spelling, or a path of the release leads out of its folder | Look at each change below the line and give it a new place by hand |

A file counts as moved only when the old one is gone and exactly one new file holds all changes and at least half of the lines of the old one. Tests and files that a program makes are never taken. When one change stops, `--write` writes none of them. The exit code is 1 when a release stops and 2 when the input is wrong, also when the list does not fit the release that you named as its own.

`fits` says that the lines are there. It does not say that the app builds or works, because a line can stay while the code around it changes.

### The releases of December 2026

On 1 January 2027 the 192 changes in 116 files, written for v1.4.329, were tried on all 39 releases from v1.4.288 to v1.4.329. One fits, 38 stop, and the fixed rule repaired none of them. No line of ours stood twice in its own file.

| Release | Answer | Changes without a place | Folders of `fork/seam` with more of them than in the release above |
|---|---|---|---|
| v1.4.329 | fits | 0 | |
| v1.4.328 | stops | 9 | identity, phone, places, port, service, terminal |
| v1.4.327, 326, 324 | stops | 15 | programs, service |
| v1.4.323 | stops | 30 | guard, identity, places, port, shared |
| v1.4.322 | stops | 36 | identity, places, programs, temporary |
| v1.4.321, 320 | stops | 40 | places, port |
| v1.4.319, 318 | stops | 41 | temporary |
| v1.4.317 | stops | 42 | programs |
| v1.4.316 to 313 | stops | 43 | places |
| v1.4.312, 311 | stops | 45 | calls, programs |
| v1.4.310 | stops | 49 | places |
| v1.4.309 | stops | 54 | identity, programs |
| v1.4.308, 307 | stops | 60 | calls, places, port, shared |
| v1.4.306, 305 | stops | 73 | identity, places, service |
| v1.4.304 | stops | 76 | identity, phone |
| v1.4.302 to 297 | stops | 78 | identity |
| v1.4.296, 295 | stops | 79 | temporary |
| v1.4.294, 293 | stops | 80 | guard |
| v1.4.292 | stops | 81 | service |
| v1.4.291, 290, 288 | stops | 85 | port, programs |

An earlier trial with 63 other files found that fixed rules repaired every clash. That holds for the trial only and not for this list.

This table looks back from the newest release, so it also counts places that Orca added during the month. It does not say how often a new release will stop.

For that, lines were drawn by chance from the same files as they stood in each release, as many for each file as we have changes there, and looked up in the next release. With 38 updates and 300 draws for each, about 15 of 38 updates lose at least one place, and about 35 changes lose theirs in the month. This is an estimate and no forecast, and the program for it is not kept here. It leaves out files that moved or went away during the month, because our list only names files of today, and a line drawn by chance may be steadier or less steady than one that we chose.

These files of Orca lose the most in that estimate. The first ten hold about half of all losses. Without our changes in them about 11 of 38 updates would still stop.

| File of Orca | Changes of ours | Expected losses in the month |
|---|---|---|
| `src/main/runtime/rpc/server/runtime-rpc-lifecycle.ts` | 7 | 7.7 |
| `src/shared/remote-runtime/orcad-distribution/local-build-compatibility-contract.json` | 1 | 1.5 |
| `src/shared/remote-runtime/orcad-distribution/local-build-compatibility-contract.ts` | 1 | 1.3 |
| `src/main/window/clipboard/clipboard-remote-file-staging.ts` | 2 | 1.2 |
| `src/main/sqlite/sync-database.ts` | 2 | 1.2 |
| `src/main/daemon/process-scopes/app-provider-owner-scope.ts` | 2 | 1.1 |
| `src/cli/index.ts` | 1 | 0.9 |
| `src/main/agent-cli-update/agent-cli-updater-process.ts` | 2 | 0.9 |
| `src/main/provider-process/provider-process-spawn.ts` | 3 | 0.9 |
| `src/main/daemon/process-scopes/terminal-scopes-runtime.ts` | 2 | 0.7 |

## Put our changes in and make files again

Orca makes some of its files with programs, for example lists of texts and types. When a change of ours touches what such a program reads, the made file is old. This command puts our changes into a release and then runs these programs again.

```sh
node fork/made.mjs <folder of an untouched release with its dependencies>
```

This runs code of the release. Use it only in a closed container without network and keys, and only after the release was read. The folder must be a Git checkout of its own, no subfolder and no linked worktree, without any change. Install the dependencies fresh in the folder itself, and run nothing there before. It can never be the folder `orca/` of this repository.

The program takes every script in `package.json` whose name starts with `generate:` or `sync:`, so a new one of Orca is found by itself. It copies the folder into the temporary folder, runs the scripts there without our changes and throws the copy away. So it needs room for a second copy with all dependencies. Each of the two runs gets an empty home folder and an empty temporary folder, so that no store of one run reaches the other. Then it puts our changes into the folder itself and runs the scripts at least twice and until nothing changes any more. It reads the list again before, because our changes can add a script. The exit code is 0 for `fits`, 1 for `stops` and 2 for a wrong call.

| What happens | What the program does |
|---|---|
| A made file changes only with our changes | It keeps the new file and names it as made again |
| A made file changes in the same way without our changes | Orca forgot to make it again. It leaves the file as Orca ships it and names it |
| A script fails with and without our changes, for example because it needs the network or more than five minutes | It asks the check of Orca for the same file, `verify:` instead of `generate:` or `sync:`. Without such a check, when the check fails, or when the script leaves a file half made, it stops |
| A script fails only with our changes | It stops and gives the reason that the script printed |
| A script changes a file that we change too, or brings back one that we delete | It stops and names the file. Put the finished text into our change, or change what the script reads |
| The files still change after one round more than there are scripts | It stops and names the files |
| A script in the copy writes into the folder itself, or the release holds another repository | It stops and names it |
| A file that Orca forgot to make again does not come back as Orca ships it, for example because a change of ours sets a rule for line ends | It stops and names it |
| Our changes do not fit the release | It stops. `fork/fit.mjs` says where |

After a stop the folder holds a part of the work. Throw it away and begin with a fresh one. When you end the program yourself, a script can go on and the copy stays in the temporary folder, so throw the whole container away.

`fits` has limits, so know them before you trust it.

- Nothing in `node_modules` is looked at. When scripts hand something on through such a place in more than one step and in the wrong order, a file can stay old. Files that Git leaves out stay as the scripts leave them, and the program does not name them.
- Only the home folder and the temporary folder are kept apart. A script that keeps something at another fixed place, also through an absolute link in `node_modules`, or that starts a service that goes on, can still carry something from one run to the other.
- A script that writes the path of its folder or the state of Git into a file gives another text in the copy, so that file counts as made again. Work that a script leaves in the background is ended with the script.
- A script that prints an error but ends with 0 counts as good, and Orca's own check is not asked then. Steps of `package.json` that start with `pre` or `post` do not run, and the variables that npm sets are missing.
- When our change removes a script, the file that it made stays as it is.
- When a made file was old in Orca already, Orca's own check for it can fail afterwards as it does in the untouched release, and a file that is made from it was made from the fresh one.
- Of the rights only the one to run a file counts. What a script changes in Git itself, such as a tag, stays. Empty folders are not named.

## Build without a network

A release is somebody else's code, and its build runs hundreds of programs. They get no network and no secret, so a bad release can neither fetch more nor send anything away. The Linux server, the Mac app and the part that is the same for every computer are built this way. [The Mac app](mac-app.md#the-build-has-no-network) has a fence of its own.

1. `fork/load.sh <release> <folder>` downloads the packages with the network open. It runs no program of the release. pnpm and cargo see only the lists of the packages, because other files of the release, such as `config/pnpmfile.cjs`, can name a program that they would start. Each list holds the checksum of each package. With a Rust target behind the folder it also gets Rust and the crates.
2. For the server, `fork/linux/pins.mjs` downloads the version of Node and the one package that the build would otherwise fetch itself, by the checksums in the release.
3. The network is closed. Each build first tries one call to the outside and stops when it gets through. Then the programs of the release run.

| Build | Command | Needs |
|---|---|---|
| The common part | `fork/closed.sh <release with our changes> <box>` | Docker |
| The server, with its tests | `fork/linux/run.sh` | Docker and the program `ikarus` |

`fork/common.sh` does the same as `fork/closed.sh` without the container, and then the release has a network.

- **"the release names no ..." or "does not say ... the way it did":** the release writes its versions in another place or form. Look at it and change `fork/load.sh` or `fork/linux/pins.mjs`. Nothing was built.
- **A step fails and its log names an address:** a program of the release wants something new from outside. Find out what it is. When the build needs it, fetch it before by a checksum. Never open the network for that step.
- **Electron is missing in the log of `dependencies`:** this is expected. Orca says so and goes on, and neither of the two builds needs it.

Three things stay as they are. The lists come from the release, so a bad package that its makers took in gets into the build, only without a way out. The finished program is not closed, so somebody has to read what changed before it is used. And the container shares the kernel of its computer.

## Pick the places that somebody has to read

`node fork/pick.mjs <repository> <older> <newer> <new file>` compares two releases and writes down each place that can do harm. It reads text through Git and runs nothing of the release. The file holds both commits, each piece with six lines around it and a fingerprint of all of it, so that an answer can name exactly what was read.

It picks a changed line when one of these is true.

- **The file belongs to the build or starts by itself:** build scripts, patches, `package.json`, settings of pnpm, cargo and the packing. Here each changed line counts.
- **The file is a text that agents follow**, such as `AGENTS.md` and everything in Markdown below a folder `skills/`. Agents act on it with the rights of the person, so each changed line counts.
- **The line speaks of something dangerous:** starting programs, the network, running text as code, secrets, rights, sending data, deleting, switching something on, settings for other programs.
- **The line holds characters that nobody sees.** The list shows them as `<U+202E>`.
- **The line takes a program out of a file that is left out**, such as a test.

It also names new links, files that may be started now, and each package that is new, has another version or has other content under the same version. A file that moves out of a left-out place, or into the build, is read as a whole.

It leaves out tests, other documents, lists of texts, pictures, and the checks and jobs that no build of ours starts. It prints how many files that were. Comments, plain imports and lines that only moved are left out too.

- **"Nobody can read this, so the update stops":** a file is no text, a list of packages has another form, or a new line is so long that only a program can have written it (over 1,000 signs in a patch, over 5,000 elsewhere). Mostly that is a patch for a package with its built files. Somebody has to look at it or build it from its source. No list is written.
- **In December 2026:** 18 of 38 updates stop this way, 14 of them by a patch. The others give between nothing and about 380,000 tokens to read, half of them less than 45,000.

The list is a help and no proof. Harm in ordinary words is not found, nor a dangerous line that leaves one file and comes back in another one, nor a program that a style or a picture brings along. Somebody who hides harm on purpose, for example by putting a word together from pieces, gets past the words. Texts for agents that stand inside a program, such as `src/main/bots/turns/bot-preamble.ts`, are picked by the words only.

## What Orca switches on and Ikarus leaves off

The changes for it stand in `fork/seam/off/`, and `fork/test/off.test.mjs` tries each of them in the changed release.

| Thing | In Orca | In Ikarus | How a person switches it on |
|---|---|---|---|
| A chat gets the secrets of its project | Since v1.4.322, without a switch | Off, plain variables still arrive | Settings of the project, below its secrets, "Give project secrets to chats", for all projects of this computer |
| Claude renews its plugins at each start | Since v1.4.322 | Ikarus does not ask for it | Set `FORCE_AUTOUPDATE_PLUGINS` to `1` in the launch settings of Claude |
| The plugin system | On since before December, a saved no was turned into a yes once | Off for a new profile, and a saved choice counts | The switch for plugins in the settings |
| A timer renews the agent programs that the app keeps for itself | On since before December | Off for all of them, `fork/seam/calls/agent-copies.json` | A click on Update |
| The editor asks schemastore.org, and each address that a JSON file names for it, which entries such a file may have | Since v1.4.309 | Off | "Download JSON schemas" in the settings of the editor |
| Suggestions for the next message come from another maker's model | Since v1.4.322, off | Stays off, a test holds it | "Suggest next prompt for other agents" in the settings of the chat |
| Claude deletes files without a question | Since v1.4.326 the app looks whether the user set `CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS`, it never sets it | The same, a test turns red when the app sets it by itself | The user sets it, Ikarus offers nothing |
| An agent allows what a worker asks for | Since v1.4.302 also an agent on a paired computer whose user agreed there | The same, a test turns red when more callers may | "Let coordinators approve worker permissions", off at first. Only a person can allow something for a whole session |
| Agents start with full access | On since before December | On, as in Orca | It is on. Switched off in the set-up with "Yolo mode", or in the settings for agents under "Permissions" |
| The app looks for an update of itself and offers a release of Orca | On since before December | Off. The card says that updates do not come through the app yet, and no button or link about an update leads to Orca | Not possible yet |

English and the ten other languages that come with the app work without plugins. Translations from the community are plugins, so a new profile offers none of them until a person switches the plugin system on, and the page for languages says so.

A profile that was taken over from Orca keeps what it has saved for plugins and forms, because nobody can see in it whether a person or the app said yes. Once the plugin system is on, plugins from a catalog renew themselves, as in Orca, unless a person switches that off on the page for plugins. An update that asks for more rights waits for a person.

The switch for secrets counts for chats only. Terminals of a project, and agents started in them, still get its secrets, as in Orca. This counts for a terminal whoever opens it, a person or an agent. So do not use this switch alone to keep a secret from an agent, and give the project only secrets that its agents may know. With the switch on, a chat gets the secrets from the project settings and never those that only `orca.yaml` names. A chat gets its variables when its agent starts, so a running chat keeps what it has until its agent starts again, also after a person has switched it off.

A server without a window has no switch for the secrets in chats yet, and the app in a browser shows none. Its chats get plain variables only.

## What our own checks do with the folder

| Check | The folder `orca/` at the top |
|---|---|
| `ikarus quality` | Read in full, also in older commits, except what an entry allows |
| `ikarus fork check` | Only what the branch changes, also in older commits |
| The watch over workers | Read in full, up to 250,000 files |
| Freeze, gate and delivery | Read in full |
| `task lint:shell` | Left out, the scripts are not ours |
| The build of `ikarus` and the mark `-dirty` in its version | Left out, the folder is no part of the program |
