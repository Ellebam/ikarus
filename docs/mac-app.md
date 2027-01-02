# The app for the Mac

Ikarus for the Mac is built from the release of Orca in the folder `orca/` and our own changes in `fork/`. Nothing of Orca's source is downloaded for it. One workflow at GitHub does it, `.github/workflows/fork-mac.yml`. Nobody gets the built app yet.

[Overview](../README.md) · [All documentation](README.md) · [Bring a release of Orca into this repository](orca-import.md)

## What runs when

| Start | What runs |
|---|---|
| Pull request that changes the app | The checks on Linux, then the build, a trial signature and the starts on throwaway Macs |
| Pull request that changes only tests, pages or the programs for the phone and for a Linux server | The checks on Linux |
| Pull request from outside | The checks on Linux, after a yes |
| Merge to `main` | The checks on Linux |
| Start by hand | Everything |

A start by hand is `gh workflow run fork-mac.yml --ref <branch>`. It signs with the trial certificate. With `-f sign=real` on `main` it takes the real key, and with `-f release=1.2.3` it also tries a release. No release gets public without `-f public=true`. One thing does also in a try of a release: the proof of GitHub that names the file, its checksum and the commit goes into a public record.

## Build it on your own Mac

You need a Mac with an Apple chip, Xcode with its command line tools, [Node 24](https://nodejs.org/en/download/archive/v24) (newer versions come without `corepack`), Rust from [rustup](https://rustup.rs), 30 GB of free space and a clone with the folder `orca/`. No key and no account.

> [!WARNING]
> The packages of Orca run programs of other makers while they install. GitHub does this on throwaway machines. On your own Mac they run with your rights.

Run this at the top of the repository, in one terminal. The folder in `work` must be new. The brackets and `set -e` stop it at the first line that fails. At GitHub the build takes about 12 minutes.

```sh
work=$HOME/ikarus-build
(
set -e
corepack enable
mkdir "$work"
fork/fetch.sh "$work/common"
fork/fetch.sh "$work/mac"
GITHUB_OUTPUT="$work/common.sums" fork/common.sh "$work/common" "$work/box-common"
. "$work/common.sums"
GITHUB_OUTPUT="$work/app.sums" fork/mac/build.sh "$work/mac" "$work/box-common" "$files" "$list" "$work/box-app"
. "$work/app.sums"
node fork/handover.mjs take app "$work/box-app" "$work/app" "$files" "$list"
)
```

The app is `$work/app/Ikarus.app`. There are two copies of the release because the second half refuses a folder in which the first half was built. Never build inside `orca/`.

Each step of the two build scripts prints its name, its exit code and its time. Its full output is in a file with the name of the step, in a folder `build-logs.` with a random ending. `ls -dt "${TMPDIR%/}"/build-logs.*` lists these folders, the newest first. To try again after a fault, set `work` to another new folder and run the block again. You can delete the old folder.

To open the app:

```sh
open "$work/app/Ikarus.app"
```

To see what the app was made of without a start:

```sh
cat "$work/app/Ikarus.app/Contents/Resources/ikarus-source.json"
```

[What a build was made of](orca-import.md#what-a-build-was-made-of) explains the values. `open` is empty when all changes in `fork/` are committed.

The app has a plain signature without a certificate, so it is for a try on this Mac and not for others.

## The jobs

| Job | What it does |
|---|---|
| `scope` | Says whether the change needs a Mac |
| `names` | Puts our name and our pictures in and runs the checks of the release |
| `common` | Builds the part that is the same on every computer, on Linux |
| `mac-app` | Builds the helpers for the Mac and packs the app, without a signature |
| `sign-trial` | Signs the app with a certificate that it makes and throws away, and looks at each signature |
| `sign-real` | Signs with the real key and lets Apple check the app. Only for a start by hand from `main`, and a person says yes each time |
| `try` | Starts the signed app with the outside closed, opens a terminal and calls the app from there with `ikarus` |
| `beside` | Starts two builds after each other beside the untouched Orca and writes down what the Mac asks. A window for a password is a fault. A pull request gets it only when it changes `fork/mac`, `fork/brand.json` or the workflow |
| `release` | Packs the app, lets GitHub prove where it comes from and keeps the release a draft until all files are there |
| `clean-up` | Deletes what the jobs handed to each other. After a fault the builds stay for one repeat |

## When a run stops

| The log says | What to do |
|---|---|
| A word of the makers is undecided | Put it into `fork/words.json`, either as a change or as a word that stays, with a reason |
| A picture is new or has moved | Say in `fork/pictures.mjs` what it shows |
| A file is not in `fork/handover.json` | Look at what made the file. Add it to the list only when the app needs it |
| A program is not in `fork/mac/sign.json` | Look at what made it. Add it with the rights it needs, before the program that holds it |
| A job was dropped because GitHub had no Mac, or failed by chance | Start the failed jobs again, once. They take the builds of the first try |
| A build is gone or changed on its way | Start the whole run again. The builds are deleted after that one repeat, by the next run of the same branch, after a day, and always when the real key was used |

## When a new release of Orca comes in

`fork/mac/orca.json` names Orca's own app for the Mac, its file and its checksum. It belongs to one release, so each new release changes it. `fork/mac/sign.json` changes only when a program of the app is new or gone, and a person looks at its rights.

## Change the icon

The sun in the app is a placeholder. The final icon is not chosen yet, and only the owner of the project chooses it. Put no other drawing in before that.

After that choice, change `icon.svg` or `mark.svg` in `fork/icon`, run `fork/icon/render.sh` and commit all files of the folder. The phone app uses the same drawing.

## What goes from job to job

The builds go through the cache of GitHub and not through a download that anybody can take. Each job names the checksum of what it gives, and the next one compares it before it opens anything. `fork/handover.json` lists every file by its place and its kind, and each program by its full name.
