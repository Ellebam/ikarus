# The app for the Mac

Ikarus for the Mac is built from a public release of Orca and our own changes in `fork/`. One workflow at GitHub does it, `.github/workflows/fork-mac.yml`. Nobody gets the built app yet.

[Overview](../README.md) · [All documentation](README.md) · [Bring a release of Orca into this repository](orca-import.md)

## What runs when

| Start | What runs |
|---|---|
| Pull request that changes the app | The checks on Linux, then the build, a trial signature and the starts on throwaway Macs |
| Pull request that changes only tests, pages or the programs for the phone and for a Linux server | The checks on Linux |
| Pull request from outside | The checks on Linux, after a yes |
| Merge to `main` | The checks on Linux |
| Start by hand | Everything |

A start by hand is `gh workflow run fork-mac.yml --ref <branch>`. It signs with the trial certificate. With `-f sign=real` on `main` it takes the real key, and with `-f release=1.2.3` it also tries a release. Nothing gets public without `-f public=true`.

## The jobs

| Job | What it does |
|---|---|
| `scope` | Says whether the change needs a Mac |
| `names` | Puts our name and our pictures in and runs the checks of the release |
| `common` | Builds the part that is the same on every computer, on Linux |
| `mac` | Builds the helpers for the Mac and packs the app, without a signature |
| `sign-trial` | Signs the app with a certificate that it makes and throws away, and looks at each signature |
| `sign` | Signs with the real key and lets Apple check the app. Only for a start by hand from `main`, and a person says yes each time |
| `try` | Starts the signed app with the outside closed and opens a terminal |
| `beside` | Starts two builds after each other beside the untouched Orca and writes down what the Mac asks |
| `release` | Packs the app, lets GitHub prove where it comes from and keeps the release a draft until all files are there |
| `clean-up` | Deletes what the jobs handed to each other |

## When a run stops

| The log says | What to do |
|---|---|
| A word of the makers is undecided | Put it into `fork/words.json`, either as a change or as a word that stays, with a reason |
| A picture is new or has moved | Say in `fork/pictures.mjs` what it shows |
| A file is not in `fork/handover.json` | Look at what made the file. Add it to the list only when the app needs it |
| A program is not in `fork/mac/sign.json` | Look at what made it. Add it with the rights it needs, before the program that holds it |
| A build is gone or changed on its way | Start the whole run again. One job alone cannot go on, because the builds are deleted after each run |

## Change the icon

The sun in the app is a placeholder. The final icon is not chosen yet, and only the owner of the project chooses it. Put no other drawing in before that.

After that choice, change `icon.svg` or `mark.svg` in `fork/icon`, run `fork/icon/render.sh` and commit all files of the folder. The phone app uses the same drawing.

## What goes from job to job

The builds go through the cache of GitHub and not through a download that anybody can take. Each job names the checksum of what it gives, and the next one compares it before it opens anything. `fork/handover.json` lists every file by its place and its kind, and each program by its full name.
