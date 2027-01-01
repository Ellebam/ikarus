# Account service for our own relay

`ikarus-account` decides which people and computers may use a relay of our own. The unchanged command, server and relay of Orca sign in there as they do at Orca.

[Overview](../README.md) · [All documentation](README.md) · [Bring a release of Orca in](orca-import.md)

> [!NOTE]
> The service runs nowhere yet and nothing in Ikarus starts it. It was proved in a closed container with invented people, computers and phones.

## How a computer gets in

1. You run `orca-ide auth login` on the computer. It shows a code and a link.
2. You open the link in your private network, type the code and see which computer asks, from which address and since when.
3. You tap yes. The computer is signed in, and its phones reach it over the relay.

With a [second proof](#a-second-proof) the page asks for one more thing after the yes. You give your mail address, type the code from the mail, and only then the computer is signed in.

The link alone names no request, so nobody can send you a link that only needs a yes. Confirm only a code that you read on your own screen.

## Who gets in

An account has a number of its own. Names lead to it, and each account is allowed or not. Everybody else is refused, and no password is kept anywhere.

```sh
ikarus-account --data <folder> connect <name>
ikarus-account --data <folder> allow <account>
ikarus-account --data <folder> remove <account>
ikarus-account --data <folder> disconnect <name>
ikarus-account --data <folder> show
```

`connect` takes the name under which the private network knows the person, makes an account and prints its number. A new account may do nothing until you `allow` it. With `--account <account>` the name leads to an account that is there already. With `--issuer <address>` it is the number of a person at a sign-in service. It opens nothing alone, and the [second proof](#a-second-proof) asks for it. A mail address at such a service never decides which account it is.

`<account>` is the number, or a name in the private network that leads to it. `show` lists each account with its names, its computers and their dates. Times are in UTC.

The accounts are read in every call, so the commands work while the service runs. `remove` ends every sign-in of the account at once. `allow` brings the same account back, but each computer needs a new tap. `disconnect` only takes the name away. Computers that are signed in stay, so use `remove` when somebody has to be out.

When a name or a sign-in fell into the hands of another person, run `remove` first. Then `disconnect` what was lost, `connect` the new one with `--account <account>` and run `allow`. Each computer needs a new tap.

## Start it

```sh
ikarus-account --data <folder> serve --sockets <folder> --issuer https://<open name> --page https://<private name>
```

The service opens no network port. It answers on three sockets, and each lies in a folder of its own inside the folder for the sockets.

| Folder | Who may reach it | What it answers |
|---|---|---|
| `open/` | The front on the internet | The calls of the computers. It must put the address of the caller into `X-Client-Address` and overwrite what came in. |
| `private/` | The front on the private network | The page for the tap. It must put the name of the person into `Tailscale-User-Login` and overwrite what came in. |
| `relay/` | The relay | Only the public key, at `/jwks` |

Make each folder before the start. It belongs to the user of the service, has mode `0750` and a group of its own, and each front is in its own group only. The service refuses to start when other users can reach a folder. Whoever reaches `private/` can confirm a sign-in, so never put the open front or the relay into that group. Each front must forward the host name unchanged.

The data folder belongs to the service alone, with mode `0700`. It holds the database, the signing key and a lock for the one service that may run there. The service makes them on its first start. Passes and codes lie in the database as hashes only, and the log holds none of them.

On the computers, `ORCA_CLOUD_API_URL` names the open address, `ORCA_CLOUD_AUTH_URL` the private one and `ORCA_RELAY_URL` the relay.

## A second proof

Without this part the private network alone says who somebody is. With a project at Supabase the page also asks the project, and both must lead to the same account. Otherwise it refuses and says so.

```sh
ikarus-account --data <folder> serve ... --project https://<project>.supabase.co --project-key sb_publishable_<rest>
```

The page sends the mail address to the project, which mails a code. The service gives the code back and gets a pass for it. It takes the pass only with a good signature of a key of this project (ES256), from this project, for signed-in people and before its end. Then it compares the accounts, lets the yes count and signs the person out at the project, there on all devices. So nothing of this sign-in lives on, neither in the browser nor in the service. Mail address, code and pass are in no log and in no database.

The service calls this one address and no other. It takes only the public key of the project, which is no secret, and refuses every other key. Without `--project` it calls nobody. `--project-ca <file>` is for a test with certificates of its own.

When the project does not answer, the page says "try later" and nobody new gets in. Computers that are signed in do not notice.

### What the project needs

| What | Where | Why |
|---|---|---|
| Its address, `https://<project>.supabase.co` | `--project` | The one address that the service calls |
| Its publishable key, `sb_publishable_…` | `--project-key` | The project answers only with it. The secret key never leaves the project. |
| Signing keys of the kind ES256 in use | In the project, JWT signing keys | The service refuses passes that are signed with the old shared secret. |
| Sign-ups switched off | In the project, sign-in settings | Nobody makes an account there alone. |
| The word `{{ .Token }}` in the mail template for a magic link | In the project, mail templates | Otherwise the mail has a link and no code. |
| A mail server of your own, later | In the project, mail settings | The built-in one sends two mails an hour, and only to members of the project's team. |

### Let the first person in

The service never makes a person at the project. Do it once for each person, in this order.

1. Make the person in the project, under its users, with the mail address confirmed. The project shows a number, the User UID.
2. Run `connect <name>` with the name in the private network. It prints the account.
3. Run `connect <User UID> --issuer https://<project>.supabase.co/auth/v1 --account <account>`.
4. Run `allow <account>`.

When step 3 is missing, the page refuses after the code and shows the number that is not connected. Compare it with the one in the project before you connect it.

## What ends when

| What | How long |
|---|---|
| Request with its code | 10 minutes, one answer |
| Access pass | 1 hour |
| Relay pass | 5 minutes |
| Sign-in | 30 days after its last renewal. Orca renews a running computer by itself. |
| Old renewal pass after a lost answer | 5 minutes, as long as nobody used the new pass |

An older renewal pass ends the whole sign-in, because then two sides hold it. This works until 30 days after the end of that pass. The real computer needs a new tap too.

A sign-in belongs to the one computer that you confirmed. When its pass comes from a computer with another key, the sign-in ends. A computer that lost its own key therefore needs a new tap as well.

After a sign-out or `remove` every pass is refused at once. A running Orca notices and hangs up within seconds (measured 15). A changed computer that ignores it can hold an open connection until its last relay pass ends and one minute more (measured 6 minutes). New connections need a new relay pass and are refused.

## Limits

Every call on the open side first takes one of the 300 places of its address, before anything else is looked at. Only a call with a good pass gives its place back, as long as its sign-in is inside its own limit.

| What | Limit |
|---|---|
| Calls without a good pass, for each address | 300 a minute |
| Calls with a good pass, for each sign-in | 20 renewals and 40 others a minute |
| Questions of a computer whether you tapped, for each request | 40 a minute |
| Requests for a sign-in, for each address | 5 open and 20 in 10 minutes |
| Requests for a sign-in, for all addresses | 1000 open, and 10,000 with the ended ones, in 10 minutes |
| Wrong codes, for each person | 10 in 15 minutes |
| Mails with a code, for each account | 2 an hour, and the page says when to try again |
| Mails with a code, for each request | 2 |
| Wrong codes from a mail, for each request | 3, then the request ends |
| Calls to the project | 8 at the same time, each ends after 8 seconds |
| Connections | 256 on the open side, 32 on each of the other two, one call for each |

An IPv6 network of 64 bits counts as one address. When the database is locked, full or broken, the service lets nobody in and answers that it is not available. Computers stay signed in and try again.

The open side and the private page each have their own places at the database, so a crowd outside cannot keep you from the page.

The page gives the same answer for every mail address, whether the project knows it or not. Only a very slow mail server could give a hint, because the answer then takes longer than 2 seconds. A restart of the service forgets the limits of people and requests.

Clocks may differ by a few minutes. Keep the clock of the relay right, because a phone that is paired for the first time compares it with its own.

## What the front and the server must do

The service sees only what the front hands on. Before it stands on the internet, its front must meet the first four of these conditions, and its server the last two.

- **Few connections for each address.** A silent caller keeps one of the 256 places for up to 10 seconds, and for 10 more with a slow body. The front must allow each address only a few connections at a time.
- **Whole calls only.** It takes in the complete call, at most 16 KB, before it opens a connection to the service. It opens a new connection for each call.
- **Limits for larger networks.** Who owns many IPv6 networks of 64 bits counts as many addresses here, and 200 of them can fill the 1000 open places. Nobody new can sign in then, and computers that are signed in do not notice. The front should count a network of 48 bits together.
- **Room on the disk.** Strangers can fill up to about 350 MB with requests. The service uses this room again later. Keep 1 GB free for the data folder.
- **A restart by itself.** One thread works on the database. When it falls over, the service goes on answering but refuses everybody until it is started again. The server must ask the private page from time to time and restart the service when it answers 503 for more than a minute. It must ask only `GET /`, because other pages also answer 503 when the project is away. Only one service runs in a data folder. A second start ends at once and says so, and a crash blocks nothing.
- **One address out.** With a project, the server should let the service call only the address of the project, with a rule of its own. The service calls no other, and that is tested. The rule on the server is not, because there is no server yet.

## When the signing key was stolen

There is one key. Whoever holds it can write a relay pass for any account, but cannot sign in, renew or confirm anything with it.

1. Stop the service.
2. Delete `signing-key.der` in the data folder.
3. Start the service, which makes a new key.
4. Restart the relay, which otherwise trusts the old key for up to 10 minutes, and for up to 30 when it cannot reach the service.

Passes of the old key are refused from then on. Computers stay signed in and come back by themselves, in the test after 16 seconds. Until then no phone reaches them over the relay.

When the database was stolen too, run `remove` and `allow` for each account and tap once for each computer. The hashes cannot be turned back into passes, but the database names people, computers and addresses.

## Left out

Signing in through the button in the window of Orca, which needs another way through the browser. Use the command instead. Taking away a single phone, backup and the setup on a server are separate work.

## Prove it

On Linux with Docker, `crates/slop-account/proof/run.sh` runs every part with the release of Orca that [brand.json](../fork/brand.json) names. Orca and the packages are fetched while the image is built. Only then the network is off, and every part runs in a container without any. Keys are made for each run. `run.sh <part>` runs one part, such as `round`, `cross` or `kill:renewal`. A plus sign, as in `+round`, runs it with the second proof against an invented project in the same container. Nothing there has met a real project yet. `run.sh linger:deaf` measures how long an open connection lives on, which takes some minutes. The crate's own tests run without Docker.

```sh
cargo test --locked -p slop-account
```
