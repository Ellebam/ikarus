# Needs you

See everything that waits for you in one list of the desktop app and answer the questions of the board there. The app is not in a release yet.

[Overview](../README.md) · [All documentation](README.md) · [Decision board](board.md)

**Needs you** stands in the side list of the main window, or in the narrow bar at its left edge when you turned that on. The list has three parts, and a part without an entry is not shown.

| Part | What stands there |
|---|---|
| Questions | The open questions of the [board](board.md), the oldest first |
| Agents and bots | Agents that ask you something, wait at a permission, must be restarted or failed unseen, questions of bots, and people who ask for access to a bot. Who waits longest stands first |
| Suggestions | Questions whose title starts with `Suggestion:`, because nobody waits for these |

A worker that another agent started is in the list too, because at a permission only you can help it. When a computer does not answer, the list names it. What waits there is missing until it is back.

## Answer a question

Open a question, choose an option, write your own words or do both, then press **Send answer**. `Saved.` appears only after the board stored your answer. Any other text says that it was not saved, or that no clear reply came. In that case you can send again, because the board takes only one answer.

A screen that just opened takes a click, Enter, Space or Tab only after 0.6 seconds without one, and the same holds after each result and each picture that arrives. So whoever goes on clicking or holds a key down answers, opens and approves nothing else. Each press that comes too early starts this time again.

Your draft stays while you look at another question. When a question has pictures, you can send only after you have seen each of them.

A question with an [OpenDIL document](board-data.md#opendil-documents) cannot be answered in the app. It shows a link to the board page instead. The same link appears in the list when the board does not know the app yet. [Allowed origins](board-data.md#allowed-origins) says how the app names itself and where it takes the address of the board from.

## Open a question by its number

The link `ikarus://question/<number>` opens one question. It carries a number and nothing else, so it can neither choose nor send an answer.

Tests cover the link, but no link from the system itself has opened the installed app yet. Try one on a Mac and one on Linux in the first hour of the app.

## Compare the workers

The app hears from each agent what it is doing. To find out whether that is as reliable as `ikarus worker status`, the app compares both five minutes after its start and then each hour. It writes one line to `ikarus-workers.jsonl` in its data folder on this computer. The comparison changes no agent, and the list "Needs you" does not show it.

| Field | Meaning |
|---|---|
| `compared` | How many folders with an agent were compared, for each tool |
| `moved` | How many were left out because the agent changed its state meanwhile |
| `differences` | Tool, folder and what the app and `ikarus worker status` say. `quiet` is an agent that works but gave no sign for 15 minutes |
| `missed` | Why there was no comparison |

At 1 MiB the file moves to `ikarus-workers.jsonl.old`, which replaces the older one.
