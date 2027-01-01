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
| Branch `orca-releases` | One commit for the release, with exactly its files |
| Folder `orca/` | The same files on the branch where you ran the import |
| `orca.lock` | The release, its tag, commit, tree and date, and our commit on the branch |

The tag and the history of Orca stay outside, so a tag of Orca never starts a release of Ikarus.

Our Mac app does not start from `orca/` yet. GitHub builds it from a release it fetches itself, and there is no guide for your own Mac. Never build inside `orca/`, because that changes its files.

## Check before it goes public

Everything in this repository is public, also an older commit. So look at a release first, in a folder outside this repository.

```sh
ikarus fork check <folder with the release>
ikarus fork check
```

The first command reads the whole folder. The second one reads what your branch brings into `orca/`, in the index, in each commit since `main` and on the disk. `task quality` runs it in every pull request. Each finding is one line with the path, the rule and the reason. What was found there is never printed.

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

The check has limits. It knows the shapes of common keys and the usual fields for a name, so a new shape passes. The bare word Orca in code is no finding, because about 10,000 files use it. Pictures count as covered by the licence of the whole release, also logos of other companies. The list of private words exists only on our computers, and the public build has an invented one, so run the check on your computer before the first push. Without that list it says so and fails.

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

The import stops before it changes anything when the release holds a part of another repository, a link that could leave the release, a control character in a name, or two names of files or folders that differ only in upper and lower case. It also stops when `orca/` is there already. A newer release over an older one is not built yet.

## Verify

`verify` needs the branch `orca-releases`. A normal clone has it. After a clone with `--depth 1`, fetch it first, with its name on both sides.

```sh
git fetch origin orca-releases:orca-releases
ikarus fork verify
```

`ikarus fork verify` asks the source again and compares the tag, the branch, the folder in the last commit and each file on the disk. It reads bytes, rights and links itself, because Git hides a changed line end when a rule of the release allows it. It names up to 20 differences. Files in `orca/` that Git does not track, such as a build result, are not looked at.

A worker's checkout lacks the instruction files of other tools, such as `.claude`, because the launcher delivers its own. `verify` counts them and compares them in Git only. Any other missing file is an error.

## What our own checks do with the folder

| Check | The folder `orca/` at the top |
|---|---|
| `ikarus quality` | Read in full, also in older commits, except what an entry allows |
| `ikarus fork check` | Only what the branch changes, also in older commits |
| The watch over workers | Read in full, up to 250,000 files |
| Freeze, gate and delivery | Read in full |
| `task lint:shell` | Left out, the scripts are not ours |
| The build of `ikarus` and the mark `-dirty` in its version | Left out, the folder is no part of the program |
