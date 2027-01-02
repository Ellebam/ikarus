# Phone app

Build our own iPhone app from a release of Orca and try it in the simulator. Nothing is in TestFlight or the App Store yet.

[Overview](../README.md) · [All documentation](README.md) · [Orca import](orca-import.md)

Our phone app is the one of Orca with our changes. The release lies unchanged in the folder `orca/`. `fork/fetch.sh` copies it into a new folder and puts our changes in there, because a build writes into its folder. Nothing may be changed in `orca/` itself. The phone part of our changes lies in `fork/own/mobile/ikarus/`, `fork/seam/phone/` and `fork/phone/`.

## Three builds

| Build | Name | Id | Link word | For |
|---|---|---|---|---|
| `dev` | Ikarus Dev | `ae.ikarus.mobile.dev` | `ikarus-dev` | trying a change, the only one that pairs with a test server or a server on the same computer |
| `staging` | Ikarus Staging | `ae.ikarus.mobile.staging` | `ikarus-staging` | testers in TestFlight |
| `prod` | Ikarus | `ae.ikarus.mobile` | `ikarus` | the App Store |

All three fit on one phone beside the app of Orca. Their facts stand in `fork/own/mobile/ikarus/builds.json`. A build without a name stops, so nobody ships the wrong one by accident.

## Build for the simulator

```sh
fork/fetch.sh <new folder>
fork/phone/build.sh <new folder> staging
```

The last command needs a Mac with Xcode and CocoaPods, but no key and no account. At the end `fork/phone/look.mjs` looks into the finished app and stops when its id, name, icon, link word or a question for a right is not ours, or when the app does not say what it was made of. The entry `IkarusSource` in its `Info.plist` names the release, its tree, our commit and our changes. The build also stops when the disk is nearly full.

The search for the name of Orca in all other texts of the app comes with a later change. Until then the app still shows it in places.

## Change the picture

Replace `fork/icon/icon.svg` and run `fork/icon/render.sh` and `fork/phone/icon.sh`. Both need Chrome. Keep the background on one line with `id="background"`. The phone leaves it out, because each build has a colour of its own in its `icon.json`.

## Tests

```sh
corepack enable
(cd <new folder>/mobile && pnpm install --frozen-lockfile --ignore-scripts)
IKARUS_TREE=<new folder> node --test "fork/phone/test/*.test.mjs"
node fork/phone/test/faults.mjs <new folder>
```

The last command plants one fault after the other and fails when a test does not see it. On a pull request that changes the phone app or what it is built from, the job `fork-phone` runs these tests on Linux. They need Node 24 and Python 3, but no Mac. `corepack` comes with Node 24 and takes the version of pnpm that the release names, but only inside its folder. A finished app is only looked into where it is built.
