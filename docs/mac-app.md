# The app for the Mac

Ikarus for the Mac is built from the release of Orca in the folder `orca/` and our own changes in `fork/`. Nothing of Orca's source is downloaded for it. One workflow at GitHub does it, `.github/workflows/fork-mac.yml`. Nobody gets the built app yet.

[Overview](../README.md) · [All documentation](README.md) · [Bring a release of Orca into this repository](orca-import.md)

## What runs when

| Start | What runs |
|---|---|
| Pull request that changes the app | The checks on Linux, then the build, a trial signature and the starts, all on one throwaway Mac |
| Pull request that changes only tests, pages or the programs for the phone and for a Linux server | The checks on Linux |
| Pull request from outside | The checks on Linux, after a yes |
| Merge to `main` | The checks on Linux |
| Start by hand | Everything, each part on a throwaway Mac of its own |

A start by hand is `gh workflow run fork-mac.yml --ref <branch>`. It signs with the trial certificate. With `-f sign=real` on `main` it takes the real key, and with `-f release=1.2.3` it also tries a release. No release gets public without `-f public=true`. One thing does also in a try of a release: the proof of GitHub that names the file, its checksum and the commit goes into a public record.

## Build it on your own Mac

You need a Mac with an Apple chip, Xcode with its command line tools, [Node 24](https://nodejs.org/en/download/archive/v24) (newer versions come without `corepack`), Rust from [rustup](https://rustup.rs), 30 GB of free space and a clone with the folder `orca/`. No key and no account.

> [!WARNING]
> The packages of Orca run programs of other makers while they install. GitHub does this on throwaway machines. On your own Mac they run with your rights. The half for the Mac has no network meanwhile, but it can read your files. The common half runs with a network. With Docker, take `fork/closed.sh` in the place of `fork/common.sh` below, and it has none either.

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
fork/load.sh "$work/mac" "$work/load" aarch64-apple-darwin
node fork/mac/load.mjs "$work/load"
GITHUB_OUTPUT="$work/app.sums" fork/mac/build.sh "$work/mac" "$work/box-common" "$files" "$list" "$work/box-app" "$work/load"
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

## The build has no network

Orca's release is code of others, and its build starts hundreds of programs. None of them can call out, so a bad package cannot fetch more or send anything away.

1. `fork/load.sh` and `fork/mac/load.mjs` load everything while the network is open: the packages, Rust, Electron with its headers, the Node that goes into the app and one tool of the packer. They start no program of the release, and a file counts only with its checksum.
2. `fork/mac/build.sh` starts itself again inside a fence, `fork/mac/shut.sh`. That one first looks that a call goes through outside of the fence and not inside.
3. A program in the fence cannot ask the Mac to start another one outside of it. It also reaches no service of the Mac, because some of them load files, show web pages or start programs for whoever asks. The service for signing keys is closed too, and so is the local network of the Mac.

Swift normally puts a fence around itself, and the Mac refuses a second one inside ours. So `build.sh` switches that one off for the build.

Orca's packer starts the whole app once to fill a cache. That needs more services of the Mac, so `fork/seam/mac/code-cache.json` leaves it out. The app fills this cache itself, and only its first start after each new version takes a little longer.

A program in the fence does not even learn the name of the user. When a step of a later release needs that or another service, it fails, sometimes without a clear reason. Start the step once without the fence to see whether that is the cause, on a Mac without anything of yours. Then leave out what needs the service, as with the cache above. A service cannot be opened alone, because the same way also starts programs outside the fence.

The fence ends with the build. On your own Mac it has limits. It keeps no program from reading or changing your files or from stopping your programs, and a changed file can start something later. Socket files, as Docker has one, work only in the temporary folder of this build and in `/private/tmp/oth-…`, where a check of the release puts one. And what a program of the release leaves on the disk is still there for the steps after it. In the separate jobs the next step is a fresh Mac.

## The jobs

| Job | What it does |
|---|---|
| `scope` | Says whether the change needs a Mac, and stops a start by hand that would do nothing |
| `names` | Puts our name and our pictures in and runs the checks of the release |
| `common` | Builds the part that is the same on every computer, on Linux in a container without a network |
| `mac-app` | Loads what the build needs, then builds the helpers for the Mac and packs the app without a network and without a signature |
| `sign-trial` | Signs the app with a certificate that it makes and throws away, and looks at each signature |
| `sign-real` | Signs with the real key and lets Apple check the app. Only for a start by hand from `main`, and a person says yes each time |
| `try` | Starts the signed app with the outside closed, opens a terminal and calls the app from there with `ikarus` |
| `beside` | Starts two builds after each other beside the untouched Orca and writes down what the Mac asks. A window for a password is a fault. A pull request gets it only when it changes `fork/mac`, `fork/brand.json` or the workflow |
| `one-mac` | Only for a pull request: the steps of `mac-app`, `sign-trial`, `try` and `beside` after each other on one Mac |
| `release` | Packs the app, lets GitHub prove where it comes from and keeps the release a draft until all files are there |
| `clean-up` | Deletes what the jobs handed to each other. After a fault the builds stay until a repeat is green |

GitHub often has no Mac for a quarter of an hour and then drops the job, so a pull request needs only one. That one Mac is not fresh for each part. The workflow moves the folders of the build away before the app starts, so an app that takes a file from there fails. The tools of the build still lie there, the trial signature runs after code of others, and the app does not go through the cache of GitHub. Only the separate jobs show faults of that kind.

## Before each release

A merge to `main` builds nothing for the Mac, so the separate jobs of a release run only when you start them. Do this before each release of the app:

1. Start them on `main` with the trial certificate: `gh workflow run fork-mac.yml --ref main`
2. Wait until all jobs are green. `sign-real`, `one-mac` and `release` are skipped in this run.
3. Start the release from the same commit, as [What runs when](#what-runs-when) shows.

## When a run stops

| The log says | What to do |
|---|---|
| `Stopped:` in the job `scope` | The start by hand did not fit together, and the line says why. Start again with other values |
| A word of the makers is undecided | Put it into `fork/words.json`, either as a change or as a word that stays, with a reason |
| A picture is new or has moved | Say in `fork/pictures.mjs` what it shows |
| A file is not in `fork/handover.json` | Look at what made the file. Add it to the list only when the app needs it |
| A program is not in `fork/mac/sign.json` | Look at what made it. Add it with the rights it needs, before the program that holds it |
| `BROKEN the fence lets …` or `BROKEN the build has a way out` | Nothing was built. Do not go around it. Look at what changed in `fork/mac/shut.sb`, `fork/mac/shut.sh` or in the version of macOS |
| `BROKEN no way out before the fence` | This Mac had no network for a moment, so nothing could be compared. Start again |
| A step of the build fails and its log names an address | The release wants something new from outside. Find out what it is, and add it with its checksum to `fork/mac/load.json` |
| A job was dropped because GitHub had no Mac, or failed by chance | Start the failed jobs again. They take the builds of the first try |
| A build is gone or changed on its way | Start the whole run again. The builds are deleted after a green repeat, and always when the real key was used. A later run deletes what older runs of its branch left, and everything of more than a day. A run that is not over keeps its builds |

## When a new release of Orca comes in

`fork/mac/orca.json` names Orca's own app for the Mac, its file and its checksum. It belongs to one release, so each new release changes it. `fork/mac/load.json` belongs to one version of Electron, and a test says when the release has another one. Take the checksums from the lists of the makers. `fork/mac/sign.json` changes only when a program of the app is new or gone, and a person looks at its rights.

## Change the icon

Only the owner of the project chooses the icon. Its drawings lie in `fork/icon`:

| File | Where it shows |
|---|---|
| `icon.svg` | The icon of the app, from 48 points up |
| `small.svg` | The icon at 32 points and below |
| `light.svg` | The icon on a light ground, which a person can choose in the settings |
| `mark.svg` | The shape of `small.svg` in one colour and as one path, for the menu bar, the welcome and the pages |

After a change run `fork/icon/render.sh` and `fork/phone/icon.sh`, look at the pictures and commit all files that changed. The phone app uses the same drawing. When `small.svg` changes, `mark.svg` needs the same change by hand.

## What goes from job to job

The builds go through the cache of GitHub and not through a download that anybody can take. Each job names the checksum of what it gives. The next one gets the box out of the cache, compares the checksums, and only then takes the files of the app out of the box and uses them. `fork/handover.json` lists every file by its place and its kind, and each program by its full name.
