# Testing Ikarus

From a complete checkout with a current `origin/HEAD`, follow [developer setup](../CONTRIBUTING.md#set-up). Configure [owner-only identifier patterns](context-layer.md#private-identifier-patterns) outside the checkout. Use a fresh checkout for testing a change to the launcher's own managed files. Keep the existing worktree and all other sessions intact.

## Which command

| Command | What it checks |
|---|---|
| `task lint` | ShellCheck, Rust formatting, Clippy, dependency edges and the asset inventory |
| `task quality` | The built command, private identifiers, outgoing Git history, instructions, renders and sandbox |
| `task test:portable` | All tests of `cargo test --locked --workspace`, including integration and adversarial tests. On Linux with an x86-64 processor `cargo-nextest` runs them from one pool of threads, each in its own process. The task loads its fixed version into `target/nextest` once and checks its sum before every use. On Linux the test homes go to `/run/user/<uid>` instead of the shared `/tmp`. If that folder is missing or open to others, it says so and uses `/tmp`. On Linux it [waits for a place](#the-queue-of-full-tests) first |
| `task host:test` | Approval client, local services, browser views and dashboard against the built binary |
| `task check` | All four groups above |
| `task check:all` | The same gate plus the reviewed backup, push and escape mutations |
| `task test:live` | Three paid openings per host from an exact commit in a [private test home](testing-sessions.md#run-real-session-qa) after approval |
| `task test:job` | One whole job in a workspace of a repository, from start to clean-up, with stand-ins for the app, the agents and GitHub. Each round ends every command at its next outside call and repeats it, until no call is left. On Linux with an x86-64 processor and `strace` it also ends each command before every file that it deletes or puts in place by a rename. Git and the other programs that a command calls run to their end. That takes about half an hour there. `JOB_THREADS=8` plays 8 rounds at the same time instead of 4. The full tests play six of these rounds |

For a quick check run `cargo test --locked -p slop --test session`. Use the [Rust drills](testing-rust.md) to check update, rollback, private overlays, sandbox faults and individual mutations. A passing mutation run prints `intact passed, caught backup, push and escape`.

## Our own pages in the desktop app

The pages that Ikarus adds to the desktop app stand in `fork/own/src/renderer/src/ikarus`. The tests in `fork/pages` open them in a browser without a window, so the app does not start. The first page is the screen that answers a question of the board. Its test answers each kind of question by option, by own words and by both in light and dark, sends the answers to the real board program with invented questions and reads there what arrived. The second page is the list [Needs you](needs-you.md). Its test answers a question of the real board from the list, opens one by a link, goes on clicking and pressing keys after an answer, shows invented agents, bots and access requests, and loads two pages at the same time. Both tests also look at each example at 390 and 1440 pixels for parts that are cut off, covered or too small to tap. The [pages workflow](../.github/workflows/fork-pages.yml) runs it for each change in `fork/` and `orca/`.

To run it yourself, make a copy with `fork/fetch.sh <new folder>`, install the packages of the release and its browser there as that workflow does, and build the board with `cargo build --locked -p slop --bin slop`.

```sh
npm --prefix host ci --ignore-scripts
IKARUS_TEST_BINARY="$PWD/target/debug/slop" IKARUS_TREE=<new folder> node --test --test-force-exit "fork/pages/*.test.mjs"
```

`IKARUS_TREE=<folder of the release> node --test fork/notices/*.test.mjs` lets two computers report questions to our [server for notices](phone-notices.md#check-it) with a stand-in for Apple. Build `cloud/apps/push` in that folder first.

`IKARUS_TREE=<folder of the release> node --test fork/test/workers-compared.test.mjs` checks the [comparison of the workers](needs-you.md#compare-the-workers) with invented agents. It needs no browser.

`IKARUS_PICTURES=<folder>` also keeps a picture of each example. A new page gets a file `<page>.fixture.tsx` with one example for each state.

## Workstation and CI boundaries

Before publication, run the [six first replies](testing-sessions.md#six-first-replies-before-release) from the Mac through the local release command. CI uses offline fixtures for agent startup.

The [check workflow](../.github/workflows/check.yml) runs lint, quality and host jobs. On a push to `main` its lint job runs only ShellCheck, because the build job of the candidate workflow runs the Rust commands there. CI uses synthetic patterns. Run the real private scan before committing. Each Node host test file in `task host:test` runs in its own process group with an external 360-second limit so a hanging test fails fast, terminates its child processes and names its file. Keep each browser file below 240 seconds in CI and split a slower one. The orbit page test ends itself after 240 seconds and names the step it was in. The [candidate workflow](../.github/workflows/slop.yml) reports the required tests result after the Linux and macOS workspace suites, including the follow-up suite on a hotfix and the unset `TMPDIR` and short `PATH` check on macOS. It also checks licenses, advisories, static build, setup, main and pull request attestations and installer refusals. See [environment boundaries](testing-environments.md).

When GitHub drops the `mac` job because no machine is free, a local Mac can replace it. The script [mac-local.sh](../.github/scripts/mac-local.sh) does this for one finished head of `main` or of an open pull request of this repository, never for a fork, a draft, a tag or a hotfix. One dropped job is enough. After it use either the local Mac or one `ikarus ci rerun`, never both at once, because a build that changes during the local run gets no status. GitHub tests the change again on `main` after the merge. Install a reviewed copy of it on the Mac and never run it from the tested change.

1. The script needs `gh` with your login, `git`, `jq` and `perl` in its `PATH`. Set `MAC_LOCAL_STATE` to a private folder and `MAC_LOCAL_FREE` to the full path of your own program. That program runs its arguments and keeps the Mac for them, or ends with 75 while the Mac is busy. After a hard kill it must remove its own dead lock, because the script cannot do that.
2. Let a timer run `mac-local.sh look` every five minutes. It starts no test. It ends with 0 only when `mac-local.sh seen` has news. `run <sha>` names a head that the Mac may test now. `wait <sha> <reason>` comes once when a dropped job is an hour old and still cannot start.
3. Read the change, then run `mac-local.sh run <sha>`. When `cargo`, `rustc`, `rustdoc`, `node` or `npm` is not in the `PATH` of the test, it names the missing program, ends with 69 and starts nothing. It merges the head with `main` in a scratch clone and runs [mac-job.sh](../.github/scripts/mac-job.sh), the same commands as on GitHub. Only one head runs at a time, and the script refuses a second start. Never delete the file `lock` in `MAC_LOCAL_STATE`. Only when all commands pass and `main`, the head and the build are still the same, it sets the commit status `mac-local` and reruns the `tests` job. GitHub cannot tie a status to its state, so a change in the moment between that check and the status is not seen. It deletes the clone and keeps the log. The tested code runs with the rights of your user, so nothing but your reading protects the Mac from it. A red run is not offered again. To decline a head, create the empty file `<sha>.red` in `MAC_LOCAL_STATE`.

| Reason | Meaning |
|---|---|
| `busy` | The Mac is in use |
| `free-failed` | The program `MAC_LOCAL_FREE` ended with another code than 75 |
| `failed-before` | The job failed on GitHub in one attempt or an older build of the commit, so a green run here would hide a fault |
| `conflict` | The head does not merge with `main` |
| `status-set` | The head already has the status, but the `tests` job is still red |

An old `mac-local` success still counts when the `mac` job of GitHub fails later on the same head and is then dropped.

One run by hand can cover several finished heads. Merge them into one scratch clone and run `mac-job.sh` there with the variables that `mac-local.sh` sets. Then set the status for each head and rerun its `tests` job as the script does. A merge makes a new commit on `main`. When `git diff <combined commit> origin/main` is empty, that commit may get the status too. Otherwise `main` stays red until a run covers it.

## The queue of full tests

On a Mac, all your repositories share one place for `ikarus spine gate` commands with a timeout over 600 seconds. Even a gate marked `SLOP_FULL_TEST_PLACES=1` runs alone. A waiting gate names the running test and starts automatically when the place is free. The wait takes none of the test time. Short gates, nested gates and GitHub jobs skip the queue. Commands you run directly, including `task test:portable`, stay outside it on a Mac.

After a restart the system locks are free. To recover from a killed gate on a Mac, the next gate checks the saved process number, start time and session before ending the test group. If the group leader has exited, it checks the group and session of surviving processes. A process that started a separate group can outlive the gate.

### Linux

The full tests of all your repositories on one Linux computer stand in one queue with two places. `ikarus spine gate` joins it when its `timeout_s` is over 600, and so does `task test:portable`. While it waits, it names the tests that run. The time limit of a gate starts after the wait. If the frozen version changes meanwhile, the gate stops when its turn comes. To freeze again earlier, end the waiting gate first. On GitHub nothing waits. `task test:portable` does not wait either when the program `flock` is missing.

A full test takes both places, so no other one runs beside it. When two full tests of a repository may run at the same time, begin its gate command with `"env", "SLOP_FULL_TEST_PLACES=1"`. It then takes one place.

Wait for the place first and take a build lock of your own after it, as in `sh taskfiles/full-test.sh flock <build lock> task test:portable`. The other way round, a waiting test blocks every short build. A test behind that script or inside a gate that stood in the queue does not wait again. In a gate of 600 seconds or less the wait counts in its time limit.

When a gate was killed, the next gate that gets its place ends the test it left behind. When that test cannot be ended, the gate stops with its number and starts nothing beside it. Until then `task test:portable` refuses to start. Neither that nor the time limit ends a part of the test in a process group of its own, for example below `timeout` or in `cargo-nextest`, which gives each test one. The next gate also does not find a test whose first process has already ended or whose gate was killed in the first milliseconds of the test. The lock files are `full-test*.lock` in `~/.local/state/slop`. Never delete them.

## The diff check and readable handoff

Follow [session evidence](testing-sessions.md#the-diff-check-and-readable-handoff) and [delivery proof](testing-rust.md#prove-a-delivery).

## Test files and cleanup

Put command tests in the [binary crate](../crates/slop/tests). Reuse [isolated homes](../crates/slop-testkit) and synthetic local peers. Keep the Git identity local, use private temporary directories and restore files you changed. Never reuse live token stores or service sockets.

## Run real session QA

See [session testing](testing-sessions.md#run-real-session-qa).

## Evidence and diagnosis

Keep the command, exit result and first actionable diagnostic. See [failure handling](testing-sessions.md#evidence-and-diagnosis).

## Automatic post-plan workflow checks

Check the [proof and review flow](testing-rust.md#prove-a-delivery).

## Issue claim fixtures

Run `cargo test --locked -p slop --test session_launch claims::` to check claim and delivery behavior against local peers.
