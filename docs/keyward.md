# Keyward, a keeper for passwords

Keyward is a separate macOS program that uses passwords for your agents without showing them. An agent can push to your Git server or read a ticket, and never sees the key or the token. Only you can open the keeper, with `sudo`. It is a first version. Ikarus does not install it or need it.

It consists of one program, one small library for plugins and two plugins, `ssh` for Git and `web` for requests to a server.

## How it works

A hidden service account owns the passwords. The service runs all the time and gives a password only to a plugin, for one action that you allowed. You need no second admin account, no second computer and no password manager.

Each password lies in an area, such as `work` or `home`. A use case says what a password is for. The level of the area says how often you are asked.

| Level | What agents can do |
|---|---|
| `ask` | Each use waits for your yes. This is the start. |
| `free` | Uses that fit a use case work without a question. |
| `admin` | Agents can also add passwords, replace values and set use cases in this area. Only for a time. |

The encrypted passwords and their key lie on two volumes. A program with Full Disk Access may read the encrypted passwords from a Time Machine snapshot, but the snapshot does not hold the key. The key lies in a closed folder on the start-up volume, which Time Machine does not copy. FileVault does not cover that volume, but the key alone opens nothing.

## Install and remove

Build the keeper and its two plugins with `cargo build --release -p keyward -p keyward-ssh -p keyward-web`. Then run the following commands from the login that will use the keeper.

```sh
shasum -a 256 target/release/keyward
sudo mkdir -m 755 /Library/keyward-new
sudo cp target/release/keyward /Library/keyward-new
shasum -a 256 /Library/keyward-new/keyward
sudo /Library/keyward-new/keyward install
sudo keyward plugin add target/release/keyward-ssh
sudo keyward plugin add target/release/keyward-web
sudo rm -r /Library/keyward-new
```

Go on after the second checksum only when it equals the first one and the one that the builder named to you. An agent in your login can exchange a file in the build folder at any moment, but not the copy. The installation refuses a program in a folder that others than root can change. A plugin needs no copy, because the command shows the checksum of exactly the file that it adds.

The installation takes itself back when the service does not answer, when your login can read the key, or when the volume with the key has snapshots. The keeper repeats the last two checks at each start and in `keyward status`. Then it only warns. It never deletes or locks anything by itself.

`sudo keyward uninstall` lists what will be lost and deletes the keeper with all passwords after you type yes.

A macOS update can remove the key, because it may rewrite the start-up volume. The keeper then says so, makes no new key and deletes nothing, but nobody can open the stored passwords any more. Keep every password at its provider or in another safe place too.

## Daily use

Everything that opens the keeper needs `sudo`. The command makes `sudo` forget your password at its start and at its end, so no agent can use the usual minutes after it.

```sh
sudo keyward add github --area work < key-file
sudo keyward allow github ssh --change host=github.com fingerprint=SHA256:...
sudo keyward level work free
keyward status
```

Take the fingerprint from the website of your provider. Without `<`, `add` asks for the value and hides what you type.

| Command | What it does |
|---|---|
| `add`, `remove`, `restore` | Store or replace a value, delete a password, go back to the value before |
| `allow`, `deny` | Set a use case, remove all use cases of a password |
| `level` | Set an area to `ask` or `free` |
| `grant work,home free 2h` | Give more access for at most 24 hours, for some areas or for `all` |
| `keep` | Keep the use cases that a password got during Admin |
| `yes`, `no` | Answer the question with this number |
| `ask`, `end` | For agents, ask you for more access, or end it early. A question ends after 24 hours |
| `status`, `review`, `log` | For everybody, show the state, what learning saw and what happened. Never a value |

At the end of Admin the use cases from before come back. `status` shows the new ones and marks every password of the area for renewal, because an agent could have pointed it at another server. During Admin an agent can also set the first use case of a password that you added and never decided about.

A time ends by the running clock or by the date, whichever comes first. If the date goes back by more than two minutes, all temporary access ends.

## Git and SSH

The `ssh` plugin works as an SSH agent for one password. Name its socket in your SSH settings.

```
Host github.com
    IdentityAgent /Library/Keyward/run/ssh-github.sock
```

It signs a login only after the server has proven its host key, and only for the user in the use case (`git`, unless you set `user=`). It refuses forwarded agents and every other signature. Each login counts as a change, because nobody can see what it does later. That is why the use case needs `--change`.

## Web services and MCP servers

The `web` plugin adds a token to requests for one server and path.

```sh
sudo keyward allow tickets web host=tickets.example.com path=/rest/api
keyward open tickets --env JIRA_URL={url} --env JIRA_TOKEN={token} -- my-mcp-server
```

The program gets a local address and a password that works only for this start. The real token never reaches it. Settings are `host`, `port`, `path`, `auth=bearer` or `auth=basic:USER`, and `ca` with the text of a certificate authority of your own. Without `--change` only `GET`, `HEAD` and `OPTIONS` without a body pass. The plugin asks for whole answers and never for a part of one, and it refuses headers with an underscore or about forwarding. The plugin follows no redirect and stops an answer that contains the token.

## Start with learning

You can begin as with an env file and tighten step by step.

1. Store your passwords in an area and run `sudo keyward learn work 7d`.
2. Start programs with `keyward run --env GITHUB_TOKEN=github -- my-program`. They get the value itself. The keeper notes the program, a known subcommand, the name of the password and a count. It never notes other arguments, because they can contain secrets.
3. Look at `keyward review work`. It names the plugin that fits each program.
4. Set a use case with `allow`. From then on this password is no longer handed out.

Learning ends after at most 14 days. Then every open password waits for your decision. `sudo keyward allow NAME value` marks a password that must stay handed out, and `status` shows it clearly. Renew passwords after learning, because programs have seen them.

## Plugins and updates

A plugin is one program. `sudo keyward plugin add FILE` shows its checksum before it adds it. The system closes the stored passwords, the key and the sockets to every plugin. A plugin still sees the password for each action, so add only plugins that you trust.

If you write a plugin, use the library `keyward-plugin`. It holds what a plugin and the keeper say to each other and needs no part of the keeper. The keeper passes the connection of the caller on to it. On macOS a caller that closes only its sending side counts as gone, and a question that still waits for you ends. A client must keep both sides open until it has its answer.

`sudo keyward update FILE` accepts only a newer version with a valid signature. If the new version does not start, the previous one returns by itself. `sudo keyward update --back` returns later. A keeper without a public key for updates refuses them all.

## Known limits

- SSH cannot limit a repository, only the server and the user. Use one deploy key for each repository when this matters.
- Only Ed25519 keys without a passphrase work for now.
- The `web` plugin finds a token in an answer as plain text and in the form of a Basic login. A server that sends it back in another encoding is not noticed.
- Every program in your login can read the one-time password of a running `open` and use the same access. The keeper separates your login from the passwords, not agents from each other.
- Learning and `value` give the password itself away. The names in `review` come from the callers and prove nothing.
- An agent can put another program named `keyward` in your `PATH`. Type `sudo /usr/local/bin/keyward` when you are unsure.
- A program that already runs as root can read everything.
- `sudo` remembers your password for a moment while the command runs. `sudo -k keyward ...` closes this gap too.
- Your login can restart the service. That ends what is running and takes about ten seconds, but opens nothing.
- The tests restart the service, not the whole computer.
- A plugin that hangs while it describes itself holds up `plugin add`, `plugin remove` and the start of the service, because this reading has no time limit.
- The log grows slowly and is never cut.
