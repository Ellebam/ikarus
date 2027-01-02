# The guides

The guides explain the app to the people who use it. Most pages come from the makers of Orca, and some are ours. One command makes them all.

```sh
node fork/guides.mjs <folder>
```

The folder must be new, empty or made by this command. The command needs Node and nothing else, and it fetches nothing. Run it again and it writes only what has changed. Do not edit the pages in the folder, because the next run replaces them. Nobody publishes them yet.

## Where a page comes from

| Place | What it is |
| --- | --- |
| `orca/docs/site/content/docs` | The pages of the makers. The command only reads them. |
| `fork/guides/pages` | Our pages. One at the same path takes the place of a page of the makers. |
| `fork/guides/blocks` | A text of ours that stands in front of a page of the makers, under the same path. |
| `docs` | Pages of this folder that `docs` in the list below names. They appear under `ikarus/`. |

Three things are left out. One is nearly all that is only about Windows, because Ikarus has no app for it. Half a sentence on it can stay where the rest is true. The others are the pictures of the makers' app and their introductions in nine other languages.

A sentence or a point that only leads to a page that is left out goes too. It comes back by itself when the page does.

## The list

`fork/guides/guides.json` holds each choice that somebody made, with its reason.

| Key | What stands there |
| --- | --- |
| `leave` | Pages that are left out |
| `edits` | Sentences that change. `from` must stand exactly once in the page of the makers |
| `docs` | Pages of `docs` that come in, and `after` is the page of the menu that they follow |
| `stay` | Places where the old name is right, as a `text` or a pattern in `match`, and with `pages` only on those pages |
| `together` | Words that may follow our name, such as Ikarus CLI |

The names that stay in the app stay here too. They are in `fork/words.json`.

## When the command stops

It names each fault with its page and line and then writes nothing. A fault that only the list brings in is named there.

| What it says | What to do |
| --- | --- |
| `an old name that is not on the list` | Find out what our app calls it. Change the sentence, or put the word on the list with a reason |
| `nobody decided about this name` | Find out whether we have this part. Add the word to `together`, or change the sentence |
| `speaks of Ikarus Cloud` | Change the sentence. There is no such service, and no list allows it |
| `holds … 0 times and not once` | The makers changed the sentence. Read the page again and write the edit anew |
| `no page needs the word` | Take the entry out of the list |
| `leads to …, which is not there` | Repair the link, or say why the page is left out |
| `holds a part that nobody decided about` | The pages of the makers become part of a program, so nothing in them may run. Our own pages are not looked at for this, so look yourself. Put the text into backticks that open and close on one line, or cut it. Only `Callout`, a line break, a `span` with an `id` and links to `/docs`, `#` and `https://` may stand there. Lines from Windows are refused too |
| `has a name that no page can have` | Use only letters, digits, `-` and `_` in the name |
| `needs from, to and reason`, `without a reason` | Fill in what is missing. An empty `to` cuts the sentence |
| `does not end in .mdx` | Give our page or block the ending `.mdx` |
| `was not made by this program, and a page needs its place` | Move that file out of the folder |
| `is no folder` | Name a folder, not a file or a link that leads nowhere |
| `is not empty and was not made by this program` | Name another folder |

A new release of Orca can bring new pages and new words. Then the command stops until somebody has decided about each of them.
