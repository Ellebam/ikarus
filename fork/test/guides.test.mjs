// The guides, on small invented pages and on the real ones: node --test fork/test/guides.test.mjs
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const SITE = 'orca/docs/site/content/docs'
const page = (title, text) => `---\ntitle: ${title}\n---\n\n${text}\n`
const fresh = () => {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-guides-'))
  after(() => rmSync(root, { recursive: true }))
  return root
}

/** A repository with two pages of the makers, one menu and what the test adds. */
function world(files = {}, settings = {}) {
  const root = fresh()
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  put('fork/brand.json', readFileSync(join(fork, 'brand.json')))
  cpSync(join(fork, 'guides.mjs'), join(root, 'fork/guides.mjs'))
  put('fork/words.json', JSON.stringify({ stay: [{ text: 'Orca Cloud', reason: 'A service of the makers.' }] }))
  put('fork/guides/guides.json', JSON.stringify({ leave: {}, edits: [], docs: [], after: 'first', stay: [], together: [], ...settings }))
  put(`${SITE}/meta.json`, '{"title":"Docs","pages":["---Start---","first","second"]}')
  put(`${SITE}/first.mdx`, page('First', 'Hello.'))
  put(`${SITE}/second.mdx`, page('Second', 'See [the first](/docs/first).'))
  for (const [path, text] of Object.entries(files)) put(path, text)
  const out = join(root, 'out')
  const run = () => spawnSync(process.execPath, [join(root, 'fork/guides.mjs'), out], { encoding: 'utf8' })
  const read = (path) => readFileSync(join(out, path), 'utf8')
  return { root, out, put, run, read }
}
const built = (files, settings) => {
  const w = world(files, settings)
  const result = w.run()
  assert.equal(result.status, 0, result.stderr)
  return w
}
const refused = (message, files, settings) => {
  const w = world(files, settings)
  const result = w.run()
  assert.equal(result.status, 1, result.stdout)
  assert.match(result.stderr, message)
  assert.equal(existsSync(w.out), false, 'a refused build writes nothing')
}
/** Every file below a folder with its bytes and its time. */
const seen = (root) => readdirSync(root, { recursive: true, withFileTypes: true }).filter((one) => one.isFile()).map((one) => join(one.parentPath, one.name)).sort()
  .map((path) => `${path} ${statSync(path).mtimeMs} ${readFileSync(path, 'base64')}`)

test('our page wins, our block stands in front, and a second run changes nothing', () => {
  const w = world({
    'fork/guides/pages/first.mdx': page('Ours', 'Our words.'),
    'fork/guides/blocks/second.mdx': '<Callout title="Not yet">Wait.</Callout>\n',
    [`${SITE}/second.mdx`]: "---\ntitle: Second\n---\n\nimport { ImagePlaceholder } from '@/components/docs/prose'\n\nTheirs.\n\n<ImagePlaceholder\n  src=\"/docs/a.mp4\"\n  caption=\"Their app\"\n/>\n"
  })
  const before = seen(join(w.root, 'orca'))
  assert.match(w.run().stdout, /\b3 written, 0 removed/)
  assert.equal(w.read('first.mdx'), page('Ours', 'Our words.'))
  assert.equal(w.read('second.mdx'), "---\ntitle: Second\n---\n\nimport { Callout } from '@/components/docs/prose'\n\n<Callout title=\"Not yet\">Wait.</Callout>\n\nTheirs.\n")
  const once = seen(w.out)
  assert.match(w.run().stdout, /\b0 written, 0 removed/)
  assert.deepEqual(seen(w.out), once)
  assert.deepEqual(seen(join(w.root, 'orca')), before, 'the pages of the makers stay untouched')
})

test('what is only for Windows goes, and what is also for Linux stays', () => {
  const w = built({
    [`${SITE}/first.mdx`]: page('First', [
      'Press `Ctrl-K` on Windows / Linux. Then go on. On Windows, press something else.', '',
      '| System | Place |', '| --- | --- |', '| **Windows** | There |', '| Linux | Here |', '',
      '- **Windows:** a file', '  and its second line', '- Linux has one too', '',
      'In PowerShell:', '', '```powershell', 'Get-Thing', '```', '',
      '## Windows hosts', '', 'Much about them.', '', '### More', '', 'Still them.', '', '## Multiple windows', '', 'Two at once.'
    ].join('\n'))
  })
  assert.equal(w.read('first.mdx'), page('First', [
    'Press `Ctrl-K` on Linux. Then go on.', '', '| System | Place |', '| --- | --- |', '| Linux | Here |', '', '- Linux has one too', '',
    '## Multiple windows', '', 'Two at once.'
  ].join('\n')))
  for (const [from, to] of [
    ['It works on macOS, Linux and Windows.', 'It works on macOS and Linux.'],
    ['Look in the folder (on Windows, in another one).', 'Look in the folder.'],
    ['It waits; on Windows, it asks.', 'It waits.'],
    ['Save it with `Ctrl-S` (Windows /\nLinux).', 'Save it with `Ctrl-S` (Linux).'],
    // What comes after a sentence can speak of it, so it goes only from the end.
    ['On Windows, a key does it. It is the quick way. Go on.', 'On Windows, a key does it. It is the quick way. Go on.'],
    ['It sleeps. Windows PCs and old Linux systems wake up.', 'It sleeps. Windows PCs and old Linux systems wake up.'],
    ['Go on. On Windows, quote it:\n\n```text\n"a b"\n```', 'Go on. On Windows, quote it:\n\n```text\n"a b"\n```'],
    ['Ask for macOS, or a Windows path.', 'Ask for macOS, or a Windows path.'],
    ['```bash\n# Linux\nrun\n# PowerShell\n$env:A | run\n```', '```bash\n# Linux\nrun\n```']
  ]) assert.equal(built({ [`${SITE}/first.mdx`]: page('First', from) }).read('first.mdx'), page('First', to))
})

test('code stays as it is, also a line that looks like a heading', () => {
  const plain = page('First', '```bash\n# Windows\nrun it\n\n\n- Windows\n| a |\n```\n\nEnd.')
  assert.equal(built({ [`${SITE}/first.mdx`]: plain }).read('first.mdx'), plain)
})

test('a page that is left out is gone from the menu, and its links lead to no dead end', () => {
  const w = built({}, { leave: { first: 'only for others' }, after: 'second' })
  assert.equal(existsSync(join(w.out, 'first.mdx')), false)
  assert.deepEqual(JSON.parse(w.read('meta.json')).pages, ['---Start---', 'second'])
  assert.match(w.read('second.mdx'), /See the first\./)
  refused(/second\.mdx: leads to \/docs\/nowhere/, { [`${SITE}/second.mdx`]: page('Second', '[Go](/docs/nowhere)') })
  refused(/second\.mdx: leads to \/docs\/first#gone/, { [`${SITE}/second.mdx`]: page('Second', '[Go](/docs/first#gone)') })
  refused(/fork\/guides\/guides\.json: no page is called third/, {}, { leave: { third: 'a typing mistake' } })
})

test('a link is only a link, and a dead one in our pages is never hidden', () => {
  const text = 'Press `[` or `]`. Then read on.\n\n```md\n[Go](/docs/nowhere)\n```\n\nSee [the first](/docs/first).'
  const w = built({ [`${SITE}/second.mdx`]: page('Second', text) }, { leave: { first: 'only for others' }, after: 'second' })
  assert.equal(w.read('second.mdx'), page('Second', text.replace('[the first](/docs/first)', 'the first')))
  refused(/ikarus\/board\.md: leads to \/docs\/first/, { 'docs/board.md': '# Board\n\n[First](/docs/first)\n' }, { leave: { first: 'only for others' }, after: 'second', docs: ['board'] })
})

test('a page of the makers is only text, so a part that we do not know stops the build', () => {
  for (const text of ["import x from './x'", 'export const a = 1', '<Player src="/a" />', 'Text with <Player>.']) refused(/first\.mdx: holds a part that nobody decided about/, { [`${SITE}/first.mdx`]: page('First', `Hello.\n\n${text}`) })
  built({ [`${SITE}/first.mdx`]: page('First', 'Hello `<Player>`.\n\n```js\nimport x from "x"\n```') })
})

test('a changed sentence is changed once, and one that is gone stops the build', () => {
  const edit = { page: 'first', from: 'Hello.', to: 'Good day.', reason: 'It is polite.' }
  assert.match(built({}, { edits: [edit] }).read('first.mdx'), /Good day\./)
  refused(/guides\.json: changes the page first, which is ours or left out/, { 'fork/guides/pages/first.mdx': page('Ours', 'Ours.') }, { edits: [edit] })
  refused(/first\.mdx: holds "Bye\." 0 times/, {}, { edits: [{ ...edit, from: 'Bye.' }] })
})

test('our pages from docs/ come in with a title, and their links still lead somewhere', () => {
  const w = built({
    'docs/board.md': '# The board: "one" page\n\nSee [mail](mail.md#send), [the rules](../assets/rules.md) and [out](https://test.invalid).\n\n<img src="../assets/a.webp">\n',
    'docs/mail.md': '# Mail\n\n## Send\n\n[Back](board.md)\n'
  }, { docs: ['board', 'mail'] })
  assert.equal(w.read('ikarus/board.md'), '---\ntitle: "The board: \\"one\\" page"\n---\n\nSee [mail](/docs/ikarus/mail#send), [the rules](https://github.com/Ellebam/ikarus/blob/main/assets/rules.md) and [out](https://test.invalid).\n\n<img src="https://raw.githubusercontent.com/Ellebam/ikarus/main/assets/a.webp">\n')
  assert.deepEqual(JSON.parse(w.read('meta.json')).pages, ['---Start---', 'first', 'ikarus', 'second'])
  assert.deepEqual(JSON.parse(w.read('ikarus/meta.json')).pages, ['board', 'mail'])
})

test('the pages speak of Ikarus, and our own folders and commands stand in them', () => {
  const w = built({ [`${SITE}/first.mdx`]: page('Install Orca', [
    "Orca's list shows Orca-managed and non-Orca folders. Ask Orca.", '',
    '`orca status` reads `~/.orca/settings.json`, `~/orca/workspaces` and `~/.config/Orca/logs`, on a server `.orca-remote/`. Logs of the Mac: `~/Library/Application Support/Orca/logs`.', '',
    '```bash', 'orca-ide serve', 'x | orca linear connect', '```', '', 'Orca Cloud is off. Open orca://settings or the **Orca CLI**.'
  ].join('\n')) }, { together: ['CLI'] })
  assert.equal(w.read('first.mdx'), page('Install Ikarus', [
    "Ikarus's list shows Ikarus-managed and non-Ikarus folders. Ask Ikarus.", '',
    '`ikarus status` reads `~/.ikarus/settings.json`, `~/ikarus/workspaces` and `~/.config/ikarus-desktop/logs`, on a server `.ikarus-remote/`. Logs of the Mac: `~/Library/Application Support/ikarus-desktop/logs`.', '',
    '```bash', 'ikarus serve', 'x | ikarus linear connect', '```', '', 'Orca Cloud is off. Open ikarus://settings or the **Ikarus CLI**.'
  ].join('\n')))
})

test('the menu gets our name too', () => {
  const w = built({ [`${SITE}/meta.json`]: '{"title":"Orca CLI","pages":["---Use Orca---","first","second"]}' }, { together: ['CLI'] })
  assert.deepEqual(JSON.parse(w.read('meta.json')), { title: 'Ikarus CLI', pages: ['---Use Ikarus---', 'first', 'second'] })
})

test('each other place with an old name is named with its page and line', () => {
  for (const [text, word] of [
    ['Load orca-thing.', 'orca-thing'], ['Set ORCA_HOME.', 'ORCA_HOME'], ['See https://orca.dev/a.', 'https://orca.dev/a'], ['Ask Stably.', 'Stably'],
    ['By Lovecast.', 'Lovecast'], ['Try Orca Teams.', 'Orca Teams'], ['The orcadaemon.', 'orcadaemon'], ['Open `~/.config/orca-old`.', 'orca-old']
  ]) refused(new RegExp(`orca/docs/site/content/docs/first\\.mdx:7: .*${word}`), { [`${SITE}/first.mdx`]: page('First', `Hello.\n\n${text}`) })
  refused(/fork\/guides\/pages\/first\.mdx:5: .*Orca/, { 'fork/guides/pages/first.mdx': page('Ours', 'Orca.') })
  refused(/fork\/guides\/blocks\/first\.mdx:1: .*Orca/, { 'fork/guides/blocks/first.mdx': 'Orca.\n' })
  refused(/docs\/board\.md:3: .*orca-x/, { 'docs/board.md': '# Board\n\nUse orca-x.\n' }, { docs: ['board'] })
  refused(/meta\.json.*Orca Teams/, { [`${SITE}/meta.json`]: '{"title":"Orca Teams","pages":["first","second"]}' })
})

test('a word on the list stays, only where its entry says, and an entry that nothing needs is a fault', () => {
  const both = { [`${SITE}/first.mdx`]: page('First', 'Set ORCA_HOME.') }
  assert.match(built(both, { stay: [{ match: '\\bORCA_[A-Z_]+', reason: 'Programs read it.' }] }).read('first.mdx'), /ORCA_HOME/)
  refused(/first\.mdx:5: .*ORCA_HOME/, both, { stay: [{ text: 'ORCA_HOME', pages: ['second'], reason: 'Programs read it.' }] })
  refused(/guides\.json: no page needs the word ORCA_OLD/, {}, { stay: [{ text: 'ORCA_OLD', reason: 'Programs read it.' }] })
  refused(/guides\.json: the word ORCA_HOME has no reason/, both, { stay: [{ text: 'ORCA_HOME' }] })
})

test('a service that we do not have is always a fault', () => {
  for (const text of ['Ikarus Cloud', 'ikarus cloud', 'Orca\nCloud', "Ikarus's Cloud", '**Ikarus** Cloud', 'Ikarus-Cloud']) {
    refused(/first\.mdx: speaks of Ikarus Cloud/, { [`${SITE}/first.mdx`]: page('First', `Sign in to ${text}.`) }, { together: ['Cloud'], stay: [{ text: 'Ikarus Cloud', reason: 'x' }] })
  }
  refused(/first\.mdx: speaks of Ikarus Cloud/, { 'fork/guides/pages/first.mdx': page('Ours', 'Ikarus Cloud') })
})

test('a link finds the heading that got our name', () => {
  const w = built({ [`${SITE}/first.mdx`]: page('First', '## Run `orca serve`\n\nText.'), [`${SITE}/second.mdx`]: page('Second', '[Run](/docs/first#run-orca-serve)') })
  assert.match(w.read('second.mdx'), /\(\/docs\/first#run-ikarus-serve\)/)
})

test('only its own folder is changed, and an old page of its own goes', () => {
  const w = built()
  w.put('fork/guides/guides.json', JSON.stringify({ leave: { first: 'gone' }, edits: [], docs: [], after: 'second', stay: [], together: [] }))
  assert.match(w.run().stdout, /\b2 written, 1 removed/)
  assert.equal(existsSync(join(w.out, 'first.mdx')), false)

  const foreign = world({ 'out/letter.txt': 'mine' })
  assert.match(foreign.run().stderr, /is not empty and was not made by this program/)
  assert.deepEqual(readdirSync(foreign.out), ['letter.txt'])

  const linked = built()
  const away = fresh()
  rmSync(join(linked.out, 'first.mdx'))
  symlinkSync(join(away, 'target'), join(linked.out, 'first.mdx'))
  assert.match(linked.run().stderr, /holds a link/)
  assert.deepEqual(readdirSync(away), [])

  const listed = built({ 'keep.txt': 'mine' })
  listed.put('out/.ikarus-guides.json', '["../keep.txt"]')
  assert.equal(listed.run().status, 1)
  assert.equal(readFileSync(join(listed.root, 'keep.txt'), 'utf8'), 'mine')
})

test('the real pages are built twice, and nothing in orca/ changes', () => {
  const root = dirname(fork)
  const out = join(fresh(), 'guides')
  const run = () => execFileSync(process.execPath, [join(fork, 'guides.mjs'), out], { encoding: 'utf8' })
  const state = () => seen(join(root, SITE))
  const before = state()
  assert.match(run(), /^[1-9]\d+ pages, /)
  assert.match(run(), /\b0 written, 0 removed/)
  assert.deepEqual(state(), before)
  const watched = readFileSync(join(root, '.github/workflows/fork-mac.yml'), 'utf8').match(/paths: &ours \[(.*)\]/)[1]
  for (const place of ['fork/**', 'orca/**', 'docs/*.md']) assert.ok(watched.includes(`"${place}"`), `a change of ${place} starts this test at GitHub`)
  const { leave, edits, stay } = JSON.parse(readFileSync(join(fork, 'guides/guides.json'), 'utf8'))
  for (const reason of [...Object.values(leave), ...[...edits, ...stay].map((one) => one.reason)]) assert.ok(reason?.trim(), 'each choice has its reason')
})
