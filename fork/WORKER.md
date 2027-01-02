# Add something to Ikarus

This page is for everyone who adds a page, a call, a command, a setting or a background job to the app. Read [how Orca comes in](../docs/orca-import.md) first if you do not know the folder `orca/`.

## How our changes work

Nobody changes a file in `orca/`. Each build takes a copy of the release and puts our changes into it.

- **Our own files** lie in `own/`, at the path they get in the app. Each one stands in a folder named `ikarus`, so it never meets a file of Orca.
- **A change to a file of Orca** is one small JSON file, called a seam. It lies in a folder of `seam/` named after your piece. It names the file, one line in it, the text that takes the place of that line, a reason and a test. The text usually repeats the line and adds ours.
- **A test** lies in `test/` and is written first.

Keep a seam down to one line that calls our own file, and hang it on a line that stands only once in its file. After a new release every seam whose line is gone stops the build, so few and small seams make the next release cheap. Somebody then runs `fit.mjs`, which names each change that lost its line. It can follow a moved file only when the new file holds all our changes of the old one. [See whether our changes fit another release](../docs/orca-import.md#see-whether-our-changes-fit-another-release) has the command.

The words `%name%`, `%id%`, `%link%`, `%data%`, `%port%`, `%user%` and `%home%` in a text are filled from `brand.json`. Never write the name of the app by hand.

```json
{
  "file": "src/main/runtime/parts/runtime-subscriptions.ts",
  "line": "parts.threads.start()",
  "text": [
    "parts.threads.start()",
    "startOurJob(() => parts.host.inputs.store?.getSettings())"
  ],
  "reason": "Our job starts with the host.",
  "test": "fork/test/our-job.test.mjs"
}
```

## Where each piece goes

First read Orca's own recipe, it says more than this page. The table names the line that a seam can hold on to. A file that uses something of ours also needs a seam at one of its imports.

| Piece | File of Orca | Line | What our seam adds after it |
| --- | --- | --- | --- |
| Call | `src/main/runtime/rpc/methods/lazy-host-rpc-method-groups.ts` | `export const LAZY_HOST_RPC_METHOD_GROUPS = [` | A group with the first word of our calls |
| Call, its answer | `src/shared/rpc-contract/rpc-result-by-method.ts` | `AgentActivityRpcResults &` | Our type of the answers |
| Command | `src/cli/dispatch/handler-group-manifest.ts` | `...HOST_HANDLER_GROUPS,` | Our group of handlers |
| Command, its help | `src/cli/specs/index.ts` | `...TERMINAL_DAEMON_COMMAND_SPECS,` | Our list of commands |
| Command, its first word | `src/main/startup/cli-launch/cli-command-names.ts` | `'terminal',` | The word |
| Setting, its type | `src/shared/settings/global-settings-base.ts` | `PluginSystemSettings &` | Our type with an optional key |
| Setting of the host | `src/shared/settings/host-owned-settings.ts` | `const HOST_OWNED_SETTINGS = {` | `ourKey: hostSwitch(false),` |
| Job | `src/main/runtime/parts/runtime-subscriptions.ts` | `parts.threads.start()` | The start of our job |
| Page, its entry | `src/renderer/src/components/settings/navigation/build-settings-navigation-metadata.ts` | `...buildRemoteSettingsSections(options, runtimeEnvironmentsSearchEntry, t),` | Our section with id, title, icon and search words |
| Page, its place | `src/renderer/src/components/settings/navigation/settings-pages.ts` | `const SETTINGS_PAGES: readonly SettingsPageDefinition[] = [` | A page with our section as its member |
| Page, its content | `src/renderer/src/components/settings/page/settings-lazy-section-groups.tsx` | `{m.renderPluginsSettingsSection(context)}` | Our function that draws the section |

- **Call.** See [adding an RPC method](../orca/docs/ARCHITECTURE.md#adding-an-rpc-method). Say for each call whether a phone or a teammate may use it, and refuse both unless the order says otherwise. Two lists of Orca must be made again after it, see below.
- **Command.** See [adding a CLI command](../orca/docs/ARCHITECTURE.md#adding-a-cli-command). A command asks the host with a call and holds no logic of its own. It is not a command of the program `ikarus`.
- **Setting.** See [settings](../orca/src/shared/settings/README.md). Ask first which computer needs the value. A job or an agent runs on the host, and that can be another computer than the one with the window. Such a setting belongs to the host and needs both rows. Nothing saved must mean that Ikarus works as before.
- **Job.** Start one timer for the whole process, read the setting in each round and call `unref()`, so it never keeps the app open. Then a switch counts at once and nobody has to restart.
- **Page.** See the [style guide](../orca/docs/STYLEGUIDE.md). Build it from the parts in `src/renderer/src/components/settings`. Our section belongs to no group of Orca, so the window draws it with the group `advanced`. The line in the last row stands there.

## Which rules count

The pages in `orca/` are written for its makers. We take from them how code is built: where new code goes, how the window reads its store, the style guide, and that a piece works on each system and with a host on another computer.

We do not take their rule to add no test by default. Each change of ours has a test that was red without it. Their steps for a commit, a review and a pull request do not count here either, [ours](../CONTRIBUTING.md#what-a-pull-request-needs) do.

## Try it

Never build or start Orca inside `orca/`. Its packages run programs of other makers while they install, so use a container. This needs Docker and a commit of your work. Run it at the top of the repository.

```sh
git clone --depth 1 "file://$PWD" <new folder>
docker run -dit --name ikarus-try node:24.24.0-trixie
docker cp <new folder> ikarus-try:/ikarus
docker exec -it -w /ikarus ikarus-try bash
```

Then in the container:

```sh
chown -R root /ikarus
apt-get update && apt-get install -y jq
corepack enable
fork/fetch.sh /orca
fork/names.sh /orca
IKARUS_TREE=/orca node --test "fork/test/*.test.mjs"
```

- The first line is there because Git refuses a folder of another user.
- `fetch.sh` copies the release, puts the changes in and writes down what the copy is made of. It names each change whose line is missing and then changes nothing.
- `names.sh` installs the packages of Orca, changes the name and checks languages and types. Each step prints its exit code. The full output stays in a folder `/tmp/build-logs.` with a random ending.
- The last line runs our tests. Without `IKARUS_TREE` many of them cannot find their files. Six need a Mac and are skipped. The whole block takes about three minutes.
- After a change or a fault run `docker cp fork ikarus-try:/ikarus/` outside, and the last three commands again with another folder than `/orca`. A file that you deleted stays in the container until you delete it there too. `docker rm -f ikarus-try` takes the container away.
- Two lists of Orca are generated from all calls. After the first call of ours the types are red until they are made again. The change that brings this call adds `step lists node config/scripts/plugin-authoring/rpc-catalog/generate-rpc-params-catalog.mjs` after the step `dependencies` in `names.sh`, and the same command to each other build.
- `node fork/made.mjs <folder>` puts our changes into an untouched release and makes Orca's generated files again. Run it only in a closed container without network and keys and follow [the steps](../docs/orca-import.md#put-our-changes-in-and-make-files-again).
- A green type check is no proof. Use the new piece once in a built program. `linux/run.sh` builds the server in a container and runs each case of `linux/service.mjs` in it, so a call, a command, a setting of the host or a job gets a case there and its name in the list of `run.sh`. A page gets examples and a test in `pages/`, which [opens it in a browser](../docs/testing.md#our-own-pages-in-the-desktop-app) without a window. Whether its button leads there shows only in [the app](../docs/mac-app.md).

## Before you hand over

- The steps of `names.sh` and our tests are green. A fault that you planted turned your test red once.
- `ikarus fork check` is green. It looks for secrets, private words, licences and the name of Orca. The private list on a computer fits one release at a time, so a check against another release can name old findings.
- The pull request says what you used for real and what you did not.
