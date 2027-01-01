// The names program on a small invented release, and on the real one: IKARUS_TREE=<changed release> node --test fork/test/names.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const real = process.env.IKARUS_TREE && resolve(process.env.IKARUS_TREE)
let parser
try {
  parser = real && dirname(dirname(dirname(createRequire(join(real, 'package.json')).resolve('@babel/parser/package.json'))))
} catch {}
const skip = parser ? false : 'needs IKARUS_TREE with its dependencies'

const WORDS = {
  everywhere: { 'Orca Helper': 'Ikarus Helper' },
  stay: [{ text: 'Orca Cloud', reason: 'a service of the makers' }],
  compared: [{ text: '[Orca: ', reason: 'the phone reads this mark' }],
  alone: { change: {}, stay: {} },
  files: []
}

function world(files, words = {}, packages = 'tree/node_modules') {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-names-'))
  after(() => rmSync(root, { recursive: true }))
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), text)
  }
  for (const file of ['names.mjs', 'brand.json']) {
    mkdirSync(join(root, 'fork'), { recursive: true })
    cpSync(join(fork, file), join(root, 'fork', file))
  }
  put('fork/words.json', JSON.stringify({ ...WORDS, ...words }))
  put('tree/package.json', '{}')
  put('tree/src/base.ts', "export const a = 'Ask Orca Cloud'\nexport const b = `[Orca: ${a}]`\nb.startsWith('[Orca: ')\nexport const c = 'Orca Helper.app'\n")
  mkdirSync(dirname(join(root, packages)), { recursive: true })
  symlinkSync(parser, join(root, packages))
  for (const [path, text] of Object.entries(files)) put(`tree/${path}`, text)
  const run = (...more) => spawnSync(process.execPath, [join(root, 'fork/names.mjs'), join(root, 'tree'), ...more], { encoding: 'utf8' })
  return { run, put, read: (path) => readFileSync(join(root, 'tree', path), 'utf8') }
}
const changed = (files, words) => {
  const w = world(files, words)
  const result = w.run()
  assert.equal(result.status, 0, result.stderr)
  return w
}
const refused = (files, message, words) => {
  const w = world(files, words)
  const before = Object.keys(files).map(w.read)
  const result = w.run()
  assert.equal(result.status, 1, result.stdout)
  assert.match(result.stderr, message)
  assert.deepEqual(Object.keys(files).map(w.read), before, 'a refused run changes no file')
}

test('text that a person reads gets our name', { skip }, () => {
  const w = changed({
    'src/a.tsx': "const x = <p title=\"Orca\">Welcome to Orca</p>\nthrow new Error(`Orca lost ${x}. Start Orca again.`)\nt('auto.a', 'Orca')\n",
    'src/renderer/src/i18n/locales/en.json': '{\n  "Orca": "Open Orca",\n  "b": "Nicht-Orca-Konto"\n}\n',
    'src/renderer/index.html': '<title>Orca</title>\n<!-- Orca -->\n',
    'native/a/main.swift': '// Orca\nlet text = "Allow Orca to help"\n'
  })
  assert.equal(w.read('src/a.tsx'), "const x = <p title=\"Ikarus\">Welcome to Ikarus</p>\nthrow new Error(`Ikarus lost ${x}. Start Ikarus again.`)\nt('auto.a', 'Ikarus')\n")
  assert.equal(w.read('src/renderer/src/i18n/locales/en.json'), '{\n  "Orca": "Open Ikarus",\n  "b": "Nicht-Ikarus-Konto"\n}\n')
  assert.equal(w.read('src/renderer/index.html'), '<title>Ikarus</title>\n<!-- Orca -->\n')
  assert.equal(w.read('native/a/main.swift'), '// Orca\nlet text = "Allow Ikarus to help"\n')
})

test('keys, files, addresses, headers, comments and tests stay as they are', { skip }, () => {
  const text = [
    "import { Orca } from './Orca'",
    '// Orca is here',
    "const map = { 'Orca key': 1, Orca: 2 }",
    "const header = 'X-Orca-Agent-Hook-Token'",
    "const url = 'see https://test.invalid/Orca/a'",
    "const file = 'Orca/a.json'",
    "const env = 'ORCA_HOME and orca.yaml'",
    "type T = 'Orca type'",
    ''
  ].join('\n')
  const w = changed({ 'src/a.ts': text, 'src/a.test.ts': "expect('Hello Orca')\n" })
  assert.equal(w.read('src/a.ts'), text)
  assert.equal(w.read('src/a.test.ts'), "expect('Hello Orca')\n")
})

test('a listed text stays, also where it is made, and a name for everywhere changes in each kind of file', { skip }, () => {
  const w = changed({ 'config/pack.mjs': "join(a, 'Orca Helper.app')\n", 'resources/darwin/bin/orca': 'NODE="$C/Orca Helper.app"\n' })
  assert.match(w.read('src/base.ts'), /Ask Orca Cloud[^]*\[Orca: \$[^]*startsWith\('\[Orca: '\)[^]*Ikarus Helper\.app/)
  assert.match(w.read('config/pack.mjs'), /Ikarus Helper\.app/)
  assert.match(w.read('resources/darwin/bin/orca'), /Ikarus Helper\.app/)
})

test('a visible text gets our name beside an escape, in capitals and in the German genitive, and a header in it stays', { skip }, () => {
  const w = changed({
    'src/a.ts': "say('Sorry.\\nOrca stops. Ask \\'Orca\\' again')\nt('auto.a', 'ORCA')\nt('auto.b', 'Send X-Orca-Token to Orca')\n",
    'src/renderer/src/i18n/locales/de.json': '{\n  "a": "In \\"Orca\\" und\\nOrca",\n  "b": "Orcas Server",\n  "c": "ORCA hier",\n  "d": "X-Orca-Token: 1",\n  "e": "ein ws://-Orca-Server",\n  "f": "ORCA_HOME"\n}\n'
  })
  assert.equal(w.read('src/a.ts'), "say('Sorry.\\nIkarus stops. Ask \\'Ikarus\\' again')\nt('auto.a', 'IKARUS')\nt('auto.b', 'Send X-Orca-Token to Ikarus')\n")
  assert.equal(w.read('src/renderer/src/i18n/locales/de.json'), '{\n  "a": "In \\"Ikarus\\" und\\nIkarus",\n  "b": "Ikarus’ Server",\n  "c": "IKARUS hier",\n  "d": "X-Orca-Token: 1",\n  "e": "ein ws://-Ikarus-Server",\n  "f": "ORCA_HOME"\n}\n')
})

test('endings and words that follow the sound of the name fit ours in Turkish and Spanish', { skip }, () => {
  const tr = 'src/renderer/src/i18n/locales/tr.json'
  const es = 'mobile/locales/es.json'
  const endings = { 'yı': 'u', 'nın': 'un', da: 'ta', dan: 'tan', ya: 'a', daki: 'taki', 'sı': 'u', 'sında': 'unda', 'nızın': 'unuzun' }
  for (const [mark, other] of [["'", '’'], ['’', "'"]]) {
    const text = (name, own) => `{ "a": "${Object.entries(endings).map(([from, to]) => `${name}${mark}${own ? to : from} x`).join(', ')}", "b": "${name} Mobile${other}ı" }\n`
    const w = changed({ [tr]: text('Orca', false), [es]: '{ "a": "Git y Orca. Y Orca y tú. Muy Orca y Orcas" }\n'.replace(' y Orcas', '') })
    assert.equal(w.read(tr), text('Ikarus', true))
    assert.equal(w.read(es), '{ "a": "Git e Ikarus. E Ikarus y tú. Muy Ikarus" }\n')
    assert.match(w.run('--check').stdout, /^0 files/, 'a second run finds nothing')
  }
  refused({ [tr]: '{ "a": "Orca\'lar" }\n' }, /tr\.json:1: .*ending/)
  const code = "say('Orca\\'da y Orca')\n"
  assert.equal(changed({ 'src/a.ts': code }).read('src/a.ts'), code.replaceAll('Orca', 'Ikarus'), 'only in files of that language')
})

test('the packages of the phone app alone are enough', { skip }, () => {
  const w = world({ 'src/a.ts': "say('Hello Orca')\n" }, {}, 'tree/mobile/node_modules/.pnpm/node_modules')
  const result = w.run()
  assert.equal(result.status, 0, result.stderr)
  assert.equal(w.read('src/a.ts'), "say('Hello Ikarus')\n")
})

test('a script inside a page is no text', { skip }, () => {
  const page = '<title>Hi</title><script>if (x === "Orca") go()</script><style>/* Orca */</style>\n'
  for (const text of [page, page.replace('<script>', '<SCRIPT>').replace('</script>', '</Script>').replaceAll('style>', 'STYLE>')]) {
    assert.equal(changed({ 'src/a.html': text }).read('src/a.html'), text)
  }
})

test('a file that stays is left whole', { skip }, () => {
  const text = "say('Hello Orca, open Orca Helper.app')\n"
  const w = changed({ 'src/kept/a.ts': text }, { files: [{ path: 'src/kept', reason: 'it has a checksum' }] })
  assert.equal(w.read('src/kept/a.ts'), text)
})

test('a second run changes nothing', { skip }, () => {
  const w = changed({ 'src/a.ts': "say('Hello Orca')\n" })
  const once = w.read('src/a.ts')
  const second = w.run()
  assert.equal(second.status, 0, second.stderr)
  assert.match(second.stdout, /^0 files/)
  assert.equal(w.read('src/a.ts'), once)
  w.put('tree/src/new.ts', "say('Hello Orca')\n")
  const third = w.run()
  assert.equal(third.status, 0, third.stderr)
  assert.match(third.stdout, /^1 files/)
})

test('an undecided word stops and names its place', { skip }, () => {
  refused({ 'src/a.ts': "\nconst name = 'Orca'\n" }, /src\/a\.ts:2: .*stands alone/)
  refused({ 'src/a.ts': "say('Made by Stably')\n" }, /src\/a\.ts:1: .*makers/)
  for (const text of ['STABLY', 'Made by LOVECAST now']) {
    refused({ 'src/a.ts': `say('${text}')\n` }, /src\/a\.ts:1: .*makers/)
    refused({ 'src/renderer/src/i18n/locales/en.json': `{\n  "a": "${text}"\n}\n` }, /en\.json:2: .*makers/)
  }
  for (const text of ['Buy OrcaPlus', 'Ask LovecastAI', 'Buy ORCAPLUS', 'Ask STABLYAI']) refused({ 'src/a.ts': `t('auto.a', '${text}')\n` }, /src\/a\.ts:1: .*new form/)
})

test('a text that programs compare stops until it is listed', { skip }, () => {
  const stop = /src\/a\.ts:\d: .*compared/
  refused({ 'src/a.ts': "if (answer === 'Update Orca now') go()\n" }, stop)
  refused({ 'src/a.ts': 'answer.match(/^Orca left \\d+/)\n' }, stop)
  refused({ 'src/a.ts': "export const MARK = 'Managed by Orca'\n", 'src/b.ts': "import { MARK } from './a'\ntext.includes(MARK)\n" }, stop)
  refused({ 'src/a.ts': "const MARKS = ['Managed by Orca', 'b']\nMARKS.some((m) => text.includes(m)) || MARKS.includes(text)\n" }, stop)
})

test('an entry of the list that nothing uses any more stops too', { skip }, () => {
  refused({}, /Orca Gone: .*take it off/, { stay: [...WORDS.stay, { text: 'Orca Gone', reason: 'r' }] })
  refused({}, /Orca Gone: .*take it off/, { everywhere: { ...WORDS.everywhere, 'Orca Gone': 'Ikarus Gone' } })
})

const forReal = { skip: real ? skip : 'needs IKARUS_TREE' }
const check = (root) => spawnSync(process.execPath, [join(root, 'names.mjs'), real, '--check'], { encoding: 'utf8' })

test('the real release: no undecided word is left', forReal, () => {
  const result = check(fork)
  assert.equal(result.status, 0, result.stderr.slice(0, 4000))
  assert.match(result.stdout, /^0 files/)
})

/** Messages that one program makes and another one reads: where each is made, and where it is read. Either side may be a program of Orca. */
const MESSAGES = {
  'the name of a phone': {
    made: ['mobile/src/host-credentials/mobile-device-label.ts', /return '(Orca[^']*|Ikarus[^']*)'/],
    read: ['src/shared/remote-runtime/pairing/mobile-device-label.ts', /PLACEHOLDER_MOBILE_LABEL = \/(.*)\/i/]
  },
  'the mark of a shortened output': {
    made: ['src/main/native-chat/agent-session-journal/item-lifecycle/journal-payload-bounds.ts', /return `(\\n\[[^`]*output truncated[^`]*)`/],
    read: ['src/shared/native-chat/tools/native-chat-tool-output.ts', /IMPORTED_CUT_OUTPUT = \/(.*)\/$/m]
  }
}
function understood({ made, read }, plant = (text) => text) {
  const find = ([file, pattern]) => pattern.exec(readFileSync(join(real, file), 'utf8'))?.[1] ?? assert.fail(`${file} changed its form`)
  const message = plant(find(made)).replaceAll('\\n', '\n').replace(/\$\{byteLength\}/, '12').replace(/\$\{digest[^}]*\}/, 'ab12')
  return new RegExp(find(read), 'i').test(message) && message.includes('Orca')
}
for (const [what, sides] of Object.entries(MESSAGES)) {
  test(`the real release: ${what} is still understood, and not once it is changed`, forReal, () => {
    assert.ok(understood(sides))
    assert.ok(!understood(sides, (text) => text.replace('Orca', 'Ikarus')), 'the planted fault')
  })
}

test('the real release: a message that is taken off the list stops the build', forReal, () => {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-names-'))
  after(() => rmSync(root, { recursive: true }))
  for (const file of ['names.mjs', 'brand.json']) cpSync(join(fork, file), join(root, file))
  const words = JSON.parse(readFileSync(join(fork, 'words.json'), 'utf8'))
  writeFileSync(join(root, 'words.json'), JSON.stringify({ ...words, compared: words.compared.filter((entry) => entry.text !== 'Orca Mobile') }))
  const result = check(root)
  assert.equal(result.status, 1)
  assert.match(result.stderr, /pairing\/mobile-device-label\.ts:1: this text is compared/)
})
