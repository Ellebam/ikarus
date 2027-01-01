# Bring a release of Orca into this repository

Two commands copy one untouched release of Orca into this repository and prove later that it is still the same. Nothing of the release runs, no hook, no script and no file rule.

[Overview](../README.md) · [All documentation](README.md) · [Orca and bots](orca.md)

> [!NOTE]
> No release is in this repository yet. The commands were tried with a real release in a throwaway copy.

## Where the files are

| Place | What it holds |
|---|---|
| Branch `orca-releases` | One commit for the release, with exactly its files |
| Folder `orca/` | The same files on the branch where you ran the import |
| `orca.lock` | The release, its tag, commit, tree and date, and our commit on the branch |

The tag and the history of Orca stay outside, so a tag of Orca never starts a release of Ikarus.

## Import

Start on a task branch without open changes.

```sh
ikarus fork import v1.4.329
git commit -m "Bring Orca v1.4.329 in"
ikarus fork verify
```

The import pushes nothing. Push the branch `orca-releases` together with your commit, because `verify` needs both. Never open a pull request from that branch, and look into `.github/workflows` of the release first. GitHub would start its workflows from there, those for pull requests and those for a push to any branch. Inside the folder `orca/` it starts none. `--from <folder or https address>` reads another source than the public Orca repository. Give it to `verify` too.

The import stops before it changes anything when the release holds a part of another repository, a link that could leave the release, a control character in a name, or two names of files or folders that differ only in upper and lower case. It also stops when `orca/` is there already. A newer release over an older one is not built yet.

## Verify

`ikarus fork verify` asks the source again and compares the tag, the branch, the folder in the last commit and each file on the disk. It reads bytes, rights and links itself, because Git hides a changed line end when a rule of the release allows it. It names up to 20 differences. Files in `orca/` that Git does not track, such as a build result, are not looked at.

A worker's checkout lacks the instruction files of other tools, such as `.claude`, because the launcher delivers its own. `verify` counts them and compares them in Git only. Any other missing file is an error.

## What our own checks do with the folder

| Check | The folder `orca/` at the top |
|---|---|
| `ikarus quality` | Read in full, also in older commits |
| The watch over workers | Read in full, up to 250,000 files |
| Freeze, gate and delivery | Read in full |
| `task lint:shell` | Left out, the scripts are not ours |
| The build of `ikarus` and the mark `-dirty` in its version | Left out, the folder is no part of the program |
