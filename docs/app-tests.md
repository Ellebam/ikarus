# Orca's own tests against Ikarus

Ikarus is built from a public release of Orca and our changes below `fork/`. Orca brings about 4,000 files with unit tests. This page says how you run them against our changes, and what to do when one is red.

## Run them

You need Docker. The container has no network while the tests run. Of your computer it sees only the folders `orca/`, `fork/` and `app-tests/` of this checkout, and `orca.lock`. When `orca/` is not exactly the release that `orca.lock` names, the build fails.

| I want to… | Command |
|---|---|
| Run what my branch reaches, with files that are not committed yet | `app-tests/run.sh unit --since=origin/main` |
| Run one test file or folder of the release | `app-tests/run.sh unit src/main/keybindings/` |
| Run one of six parts | `app-tests/run.sh unit --shard=1/6` |
| Run all | `app-tests/run.sh unit` |
| See only the untouched release, or only ours | add `--only=base` or `--only=ours` |

Write the options in this order: `--since`, then the others. `--since` takes one commit and chooses the test files itself, so name none beside it. A new file in a folder that git ignores gets into the container, but does not count as changed. The first build loads the packages of the release and takes some minutes, later ones take seconds. `WORKERS` says how many tests run at the same time, 2 by default. After `MINUTES`, 35 by default, the run stops. The last line names the folder with the full logs.

## What counts

Each red file runs again on the untouched release and once more with our changes.

| The run says | What it means for you |
|---|---|
| `RED with our changes and green without them` | Our change broke it, or the test checks something that we changed on purpose |
| `red without our changes too` | Orca's own fault, it does not count |
| `red once and green at the second try` | Chance, it does not count |
| `changed on purpose` | It stands in `app-tests/wanted.json`, and it was green in one more run without the changes that its entry names |
| `BROKEN` | The run itself failed and proves nothing. Read the log it names |

An error that no test caught, such as one in a timer, stands there as `(outside of its tests)` with the file that ran at that time. It counts like a red test.

The command ends with 0 for green, 1 for a red that counts, 2 for a wrong option or commit and 3 for a broken run, also when the build fails. With `--only` nothing is compared, so each red test ends with 1, also a known one.

Green means that no test found a fault. A test that reaches a changed file does not have to check the changed line, so try what you changed in the app too.

## When a test is red

1. Run its file alone with the command above.
2. Look for the change below `fork/` that causes it. When the change is wrong, repair it.
3. When the change is right and the test checks the old state, add it to `app-tests/wanted.json`, as described below. Try it with `app-tests/run.sh unit <test file>`.

Each entry of `app-tests/wanted.json` has these fields:

| Field | What stands there |
|---|---|
| `changes` | The paths below `fork/seam/` that turn the test red. Without all of them it must be green, and with each one alone it must be red |
| `reason` | Never empty. One or two sentences: what the test expects, and what Ikarus does on purpose |
| `guard` | Only when the test protects something, such as data, rights or secrets: the test of ours that guards our own version, or `not guarded yet`. Ask before you add such an entry |
| `tests` | The test files with the full names of their tests, as the run prints them |

An entry does not switch its test off. Each run tries the test once more without the named changes, and there it must be green. With several changes it also tries each one alone, and a change that does not turn the test red has to go. So the test still finds every other fault, but not one inside the named changes. A list with an empty reason, or with a change or test file that does not exist, ends the run with `BROKEN`. When a test is green again with all our changes, the run is red and names the entry as out of date. Take it off then.

## Names of ours in the tests of Orca

Some tests write a folder of Orca by hand, such as `.orca-remote`. `app-tests/names.json` maps these names to ours, in the copies inside the container. So the tests guard the folders of Ikarus too, and a name that we changed in only one of two places turns them red.

Only the name of a folder may be mapped this way. Never map a value, a number, a time limit or an expected refusal. The list holds the number of places and files. When a new release has more or fewer, the run stops with `BROKEN`. Read the new places then, and save the new numbers only when the word still means our folder there.

Orca runs many test files in one process. A test that loads our command also switches on our guard for the files of Orca, and then the next test could not write there. So these test files get a process of their own, by Orca's own word `@orca-isolated-worker` in the copies inside the container. The run finds them by their imports and names them in its log.

Inside the container Ikarus gets the address 127.0.0.1 for other computers. Without one it listens nowhere, and no test of pairing could run.

## At GitHub

The job [app-tests](../.github/workflows/app-tests.yml) runs when something changes below `fork/`, `orca/` or `app-tests/`. It runs the tests that are at most four imports away from a changed file, and those that `app-tests/wanted.json` names for it. A change in a file of our own also brings all tests of that list. A test that only starts a changed program is not found when it does not stand there. When it is not clear what a change reaches, for example after a change of `fork/apply.mjs`, it runs all tests in six parts. Start it by hand for all tests.

Green says nothing about a change that no test reaches. The summary of the job names these files, so try them in the app.

The phone app, the cloud parts and the terminal library of Orca have tests of their own, which this command does not run.
