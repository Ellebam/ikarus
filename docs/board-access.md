# Board access

Much of this guide describes one person's setup, with a decision board that a phone and another computer reach over Tailscale. For a board on one computer, start with [Decision board](board.md).

This page owns who can post, read, answer and remove questions on the [decision board](board.md), and how the board checks each request.

In remote mode, Decisions in the Star Map reaches the same HTTPS address from the operator’s phone or authorized Mac. The phone uses its Tailscale login. The Mac uses its stable Tailscale node ID. Other tagged workstations receive a refusal. Serve sets the login and the connecting peer address and forwards the request over the root-only Unix socket. For a request without a login, the board checks the address with the local Tailscale daemon on every read and submit. The address must belong directly to the configured node. Without a matching device ID, the operator login still permits routine answers.

The service runs under its own locked account, which alone owns the SQLite store. It has no network. Sessions reach it through a second Unix socket that admits the agent account alone and offers post, read, take, withdraw, remove, list and the notifier's two calls. It has no call that stores an answer. A session can list its own Run's questions and their state, never an answer.

The Run and the asking machine's alias together name where a question and its notice go, so two bots of one name on two machines reach only their own questions. This is addressing, not a login. Every session on one machine runs under the same account, so any of them can name another Run and reach its question. A secret per Run would give little protection because the same account could read it.

Decisions in the Star Map shows each question and sends each answer or removal with that question's token, and the board accepts it only from the operator and an allowed origin, see [Board data routes](board-data.md). A login removes from the pinned phone when `operator_phone_device_id` is set, and from any device without that pin. The pinned Mac removes without a login. Every process on that Mac shares its device identity, so an agent process on the Mac can also answer or remove a question through the web socket. The agent socket has no call that removes a question for the operator. The old form routes `/answer/<number>` and `/remove/<number>` are gone and store nothing.

## Pages for long changes

In remote mode, the board shows a Jira or Confluence change that is [too long for the phone](service-actions-native.md#approve-a-long-change) under `/approval/<id>` on its private HTTPS address. It opens no port of its own. The page opens only for the operator's login on the device in `operator_phone_device_id`, and that device must not be the one in `operator_device_id`. The address alone shows nothing, the Mac sees nothing, and a request through Tailscale Funnel, the public way in, gets a refusal. Without a pinned phone the board takes no page.

An answer is a `POST` from the page itself. It carries a random value that only this page holds, and the board accepts it only with its own address as `Origin`. So a link, a preview, a page in a frame or another website never answers. The page forbids frames, scripts, stored copies and passing its address on to other websites.

The agent socket takes a page, tells its answer once and deletes it. Each call needs a random key that only the asking program knows, and the board keeps the SHA-256 of that key. No call reads a page, changes it or answers it. The text is in the memory of the board alone, never in its store, a log or a file name.

These limits remain.

- The board runs under its own locked account from a program that root owns. A program of the agent account cannot read its memory or replace it. Root can, and so can every account that can become root, for example through `sudo` without a password or through Docker. The [approval in Home Assistant](1password-access.md#limits) has the same limit.
- The system can move memory of the board to swap space on the disk.
- On its way to the board on another computer, the request passes through a temporary file without a name on the asking computer. It is gone when the transfer ends, also after a crash.
- The agent account runs the writer. This is a guardrail for programs that go through the writer, as for every other write.

## Local mode

In local mode, the board answers only a request with exactly one `Host` header equal to its own `127.0.0.1:<port>`, and records every answer with the source `local`. It never asks Tailscale. Its agent socket admits the user alone, and only it accepts the `stop` call.

Keep secrets and credentials off the board, screenshots included, and use their existing approved routes. Client text is allowed.
