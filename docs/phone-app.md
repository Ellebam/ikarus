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

The last command needs a Mac with Xcode and CocoaPods, but no key and no account. At the end `fork/phone/look.mjs` looks into the finished app and stops when its id, name, icon, link word or a question for a right is not ours, when the code holds an address of the makers outside the thanks, when the licences are missing, or when the app does not say what it was made of. The entry `IkarusSource` in its `Info.plist` names the release, its tree, our commit and our changes. The build also stops when the disk is nearly full.

## Build for testers

The job `phone-upload` at GitHub builds `staging` for a real phone in the cloud of Expo. A person starts it by hand, and it runs only on `main`. It puts our changes, our name and our pictures into the release, runs our tests, sends only the folders that the phone app needs, fetches the finished app and looks into it in the same way as the build on a Mac. Without the tick at `upload` it ends there and needs no key of Apple. With the tick it also gives the app to our own team in TestFlight. Then the program of Expo sends the key for uploads to Expo, because the upload runs on their computers. Nobody has started it yet.

## Our name in every text

The build runs `fork/names.mjs` and `fork/pictures.mjs` over the phone app too, and then `fork/phone/look.mjs` reads every text out of the finished app, also the ten languages that lie packed in its code and the sentences in its program. A text that still names Orca or its makers stops the build. Three things may: the thanks, the page with the licences and the sentence on privacy that says the makers get nothing. What else stays is in `fork/words.json` with its reason, for example a mark that both apps look for in a chat, or the name of a service that belongs to the makers. Names of files and commands in small letters stay as well, such as `orca.yaml` in a project.

## The board

Under Settings, Board the app shows the open questions of your board and sends your answers. Enter the address of the board once. It has to start with `https://`, only the dev build also takes a board on the same computer. The address stays on the phone until you remove it there. The screen belongs to the app itself, and a page that a computer brings can neither read that address nor ask for the board.

The app reads and answers with the same two files as the app on the Mac, `board-answer.ts` and `board-client.ts` in `fork/own/src/shared/ikarus/`. It names itself `https://app.ikarus.invalid`, so the board has to know that name before it answers, see [board data routes](board-data.md#allowed-origins). Only the board says that an answer is saved. Before it sends, the app looks whether the board answers. When it does not, nothing was sent and the app says so. When no clear reply comes back after sending, the app says that too. Both times it keeps what was typed. A question with a drawing or pictures is listed, but the app does not answer it, because it cannot show them yet. It opens the page of the board instead.

A tap on a notice about a question opens that question. The notice names it in its data, under `orca.notificationId`, as `ikarus-question:<number>:<key>`, and `fork/own/mobile/ikarus/question-notice.ts` is the only place that reads it. The app first asks the board. When no open question has the number, nothing opens. When the board does not answer, the board screen says why and opens the question once the board answers. The number gives no right to anything, because the question and its answer still go only through the board. No notices arrive yet, see below.

## What stays closed

- The app calls no address of the makers of Orca. A guard stands before all other code of the app, and staging and prod do not call a test server either. An answer that sends the app on to another address ends the call, because nobody could look at that address first. `XMLHttpRequest` is closed for the same reason.
- It trusts no page that the makers signed, so a computer cannot bring a newer Home of theirs.
- It looks for no update, sends no report about a crash or a connection, and gets no notices yet. The three switches are in `fork/own/mobile/ikarus/closed.ts`. Notices wait for a server and a key, see [Notices on the phone](phone-notices.md).
- Before the first computer is paired, the app says that chats stay on the computers and that the agents there send them to their makers.

The page about privacy and the words at the first pairing stand in `fork/own/mobile/ikarus/privacy.ts`. Both are drafts until the owner has read them, before the first upload. Change them together with the code, because each sentence has to stay true. The build writes the page with the licences from the packages, libraries and fonts that it uses, and stops when one has no licence. The thanks to the makers of Orca stand under About.

## Still owed

- The owner reads the two texts about privacy before the first upload to Apple.
- With the first upload, the computers write `ikarus://pair` into codes for phones, in `src/shared/remote-runtime/pairing/pairing.ts`. Codes between computers keep `orca://pair`, because older computers read nothing else. A test has to show that only codes for phones change. Until then, scan or paste the code inside the app, because a tapped link opens the app of Orca.
- On the same day, the phone page of the Mac app leads to our test app instead of our releases, and "Not available yet" goes away. Both stand in `fork/seam/links`.
- "We get nothing" and "Ikarus has no relay today" on that page change on the day a relay or an account of ours comes.
- The texts of our own pages are only in English.

## Change the picture

Replace `fork/icon/icon.svg` and run `fork/icon/render.sh` and `fork/phone/icon.sh`. Both need Chrome. Keep the background on one line with `id="background"`. The phone leaves it out, because each build has a colour of its own in its `icon.json`.

## Tests

```sh
corepack enable
(cd <new folder>/mobile && pnpm install --frozen-lockfile --ignore-scripts)
IKARUS_TREE=<new folder> node --test "fork/phone/test/*.test.mjs"
node fork/phone/test/faults.mjs <new folder>
```

Take another folder for this than for a build: this install leaves out files that the build needs, and a build changes the names that the tests look for. The last command plants one fault after the other and fails when a test does not see it. On a pull request that changes the phone app or what it is built from, the job `fork-phone` runs these tests on Linux, and then puts our name and our pictures in. The tests need Node 24 and Python 3, but no Mac. `corepack` comes with Node 24 and takes the version of pnpm that the release names, but only inside its folder. A finished app is only looked into where it is built.
