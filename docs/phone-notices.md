# Notices on the phone

When a question waits on your board, the phone shows "A decision is waiting" and the number of the question. No other words leave your computers. Once the question is answered, the notice goes away.

[Phone app](phone-app.md) · [The board](board.md) · [All documentation](README.md)

> [!NOTE]
> Nothing is sent yet. The server, its address and the key of Apple are still missing, see [What the owner does](#what-the-owner-does). So far only a stand-in for Apple has received a notice, and no real phone.

## What a notice holds

| Part | Example |
|---|---|
| The fixed text | "A decision is waiting" |
| The number | "Question 7" |
| A name for the question | `ikarus-question:7:` and 43 signs made from the secret of the question |

The name is the same on each computer, so two computers give one notice. Nobody can open, answer or find a question with it. What an agent or a terminal writes never goes out, and no setting changes that.

## How it works

1. The app with the window, such as the one on the Mac, looks at your board every 30 seconds and sends the numbers and names of all open questions to our server for notices. It sends nothing while no phone is registered or the board cannot be read.
2. The server tells each phone once about each question, also when several computers report it. A phone that is offline can still get the notice within a day.
3. When a question is missing from the list, the server takes its notice back. Another computer that still reports it keeps the notice. A computer that is silent for 3 minutes counts as asleep and keeps nothing.

The list of questions in the app does not depend on any of this. It stays right when the server is off.

The Linux server of Ikarus has the sender too, but it does not read the board yet, so it reports nothing.

## Who may use the server

The server takes only computers on its list, `IKARUS_PUSH_COMPUTERS`. An empty list admits nobody. A computer that leaves the list is refused at its next call.

## Switch it off

- On the phone, switch off the notices of Ikarus in the settings of the phone.
- For one computer, take it off the list and restart the server.
- For everybody, stop the server. A build without an address of ours starts no sender.

## What the owner does

Do this when the server of [issue 667](https://github.com/Ellebam/ikarus/issues/667) is there. No agent needs to see the key.

1. Make a key for notices in the Apple developer account. Keep the file, its ten-sign ID and your team ID.
2. Run the server in `cloud/apps/push` of the changed release with the settings below, behind HTTPS.
3. Write the address of the server into `fork/calls.json`, as a row with the word `ours` and the variable `ORCA_PUSH_GATEWAY_URL`.
4. Set `noticesOn` in `fork/own/mobile/ikarus/closed.ts` to `true`. Change the sentences about notices in `privacy.ts` beside it in the same step.
5. Build the apps, pair the phone and put each computer on the list.
6. Lock the phone and post a question. One notice has to come, and it has to go away after the answer.

| Setting | Value |
|---|---|
| `ORCA_PUSH_PUBLIC_URL` | The address of the server, the same as in `fork/calls.json` |
| `ORCA_PUSH_DATA_DIR` | A folder that only the account of the server can read, because it holds the addresses of the phones |
| `ORCA_PUSH_APNS_KEY`, `ORCA_PUSH_APNS_KEY_ID`, `ORCA_PUSH_APPLE_TEAM_ID` | The key of Apple and its two IDs |
| `ORCA_PUSH_TRUSTED_PROXY_HOPS` | `1` behind one proxy. Without a proxy leave it out |
| `IKARUS_PUSH_COMPUTERS` | The name of each computer, with a space between them |

This prints the name of a computer. On Linux the folder is `~/.config/ikarus-desktop`.

```sh
node -e 'const { publicKeyB64 } = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")); console.log(require("crypto").createHash("sha256").update(Buffer.from(publicKeyB64, "base64")).digest("base64url").slice(0, 16))' \
  "$HOME/Library/Application Support/ikarus-desktop/orca-e2ee-keypair.json"
```

## Limits

- A notice stays when the only computer that reported the question goes silent or leaves the list.
- A notice also stays when you unpair the phone from the computer that reported the question first, even if another computer is still paired.
- A question is told once. If it leaves the list and comes back, no second notice comes.
- The app says nothing when the server refuses it or has lost its data. In the log of the proxy, the answer 403 means that a computer is not on the list.
- When the server dies right after Apple took a notice, that notice can come twice. An answered question can also ring once and goes away with the next list.
- A computer can send 300 notices and 300 take-backs in 15 minutes. The rest waits. A list holds at most 200 questions.
- A phone whose address at Apple changes while a question waits can get a second notice.
- The button for a test notice on the phone sends the fixed text of Orca.

## Check it

`fork/notices/` lets two computers report to the real server and a stand-in for Apple. The [notices workflow](../.github/workflows/fork-notices.yml) runs it with the tests of the server. It needs no key, and nothing leaves.
