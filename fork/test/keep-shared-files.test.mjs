// The guard in front of every program, on the real file functions of this process and a home of its own.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import * as names from 'node:fs'
import fs from 'node:fs'
import { syncBuiltinESMExports } from 'node:module'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test, { after, beforeEach } from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { promisify } from 'node:util'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const ours = (file) => import(pathToFileURL(path.join(tree, 'src/shared/ikarus', file)).href)
const { BRAND, NAMES_OF_ORCA } = await ours('brand.ts')
const { keepSharedFiles } = await ours('keep-shared-files.ts')

const real = { ...fs }
const base = real.realpathSync(real.mkdtempSync(path.join(tmpdir(), 'ikarus-shared-')))
const home = path.join(base, 'home')
const at = (...steps) => path.join(home, ...steps)
const SHARED = ['.claude/settings.json', '.claude/folder/one', '.claude.json', '.gitconfig', '.bashrc', '.codex/config.toml', '.orca/state.json', '.later-agent/hooks.json', '.config/later/settings']
const write = (place, text = 'theirs') => {
  real.mkdirSync(path.dirname(place), { recursive: true })
  real.writeFileSync(place, text)
}
/** Everything a change could touch: names, kinds, rights, times and bytes. */
function seen(folder = home) {
  return real
    .readdirSync(folder, { recursive: true })
    .sort()
    .map((name) => {
      const place = path.join(folder, name)
      const one = real.lstatSync(place)
      const text = one.isFile() ? createHash('sha256').update(real.readFileSync(place)).digest('hex') : one.isSymbolicLink() ? real.readlinkSync(place) : ''
      return `${name} ${one.mode} ${one.uid} ${one.isDirectory() ? '' : one.mtimeMs} ${text}`
    })
}
const env = {}
const said = []
const host = { path, home, account: home, temp: tmpdir(), names: NAMES_OF_ORCA, url: fileURLToPath, say: (text) => said.push(text) }
keepSharedFiles(BRAND, { ...host, sets: [fs], proc: { env, platform: 'linux' } })
syncBuiltinESMExports()

beforeEach(() => {
  real.rmSync(base, { recursive: true, force: true })
  for (const name of SHARED) write(at(name))
  write(path.join(base, 'mine/file'), 'mine')
  real.mkdirSync(path.join(base, 'mine/folder'))
  for (const name of Object.keys(env)) delete env[name]
})
after(() => real.rmSync(base, { recursive: true, force: true }))

const mine = (...steps) => path.join(base, 'mine', ...steps)
const T = at('.claude/settings.json')
const NEW = at('.claude/new')
/** Each function of Node that changes something, with words that aim at a shared place. */
const CHANGES = {
  appendFile: [[T, 'x'], [NEW, 'x']],
  chmod: [[T, 0o600]],
  chown: [[T, process.getuid?.() ?? 0, process.getgid?.() ?? 0]],
  copyFile: [[mine('file'), T], [mine('file'), NEW]],
  cp: [[mine('file'), T], [mine('file'), NEW], [mine(), at('.claude/new-folder'), { recursive: true }]],
  lchmod: [[T, 0o600]],
  lchown: [[T, process.getuid?.() ?? 0, process.getgid?.() ?? 0]],
  link: [[mine('file'), NEW], [T, mine('second-name')]],
  lutimes: [[T, 1, 1]],
  mkdir: [[NEW], [at('.claude/a/b'), { recursive: true }], [at('.brand-new')], [at('.config/later/folder')]],
  mkdtemp: [[at('.claude/x-')]],
  mkdtempDisposable: [[at('.claude/x-')]],
  open: [[T, 'w'], [T, 'a'], [T, 'r+'], [NEW, 'wx'], [T, fs.constants.O_RDWR], [NEW, fs.constants.O_CREAT], [T, fs.constants.O_TRUNC]],
  rename: [[mine('file'), T], [mine('file'), NEW], [T, mine('taken')]],
  rm: [[T], [at('.claude'), { recursive: true }], [T, { force: true }]],
  rmdir: [[at('.claude/folder')]],
  symlink: [[mine('file'), NEW]],
  truncate: [[T, 0]],
  unlink: [[T]],
  utimes: [[T, 1, 1]],
  writeFile: [[T, 'x'], [NEW, 'x'], [Buffer.from(T), 'x'], [pathToFileURL(T), 'x']]
}
/** The same on a file that was opened to read. A file opened to write was refused before. */
const ON_OPEN_FILES = { fchmod: [0o600], fchown: [process.getuid?.() ?? 0, process.getgid?.() ?? 0], futimes: [1, 1] }
const ON_HANDLES = { chmod: [0o600], chown: [process.getuid?.() ?? 0, process.getgid?.() ?? 0], utimes: [1, 1] }
/** These change nothing, or only through a file that a function above had to open. */
const HARMLESS =
  'access close createReadStream createWriteStream exists fdatasync fstat fsync ftruncate fstatfs glob lstat openAsBlob opendir read readFile readdir readlink readv realpath stat statfs unwatchFile watch watchFile write writev'.split(' ')
const HARMLESS_ON_HANDLES =
  'appendFile close createReadStream createWriteStream datasync getAsyncId pull pullSync read readFile readLines readableWebStream readv stat sync truncate write writeFile writer writev'.split(' ')
const CLASSES = ['Dir', 'Dirent', 'FileReadStream', 'FileWriteStream', 'ReadStream', 'Stats', 'Utf8Stream', 'WriteStream', '_toUnixTimestamp']

const functionsOf = (holder) => Object.getOwnPropertyNames(holder).filter((name) => typeof Reflect.get(holder, name) === 'function')
const plain = (name) => (name.endsWith('Sync') ? name.slice(0, -4) : name)

test('every function of this Node stands in the table', async () => {
  const known = new Set([...Object.keys(CHANGES), ...Object.keys(ON_OPEN_FILES), ...HARMLESS, ...CLASSES])
  const loose = [...functionsOf(fs), ...functionsOf(fs.promises)].filter((name) => !known.has(plain(name)))
  assert.deepEqual([...new Set(loose)], [], 'a function that nobody has judged')
  const handle = await fs.promises.open(mine('file'))
  const methods = functionsOf(Object.getPrototypeOf(handle)).filter((name) => name !== 'constructor')
  await handle.close()
  assert.deepEqual(methods.filter((name) => !(name in ON_HANDLES) && !HARMLESS_ON_HANDLES.includes(name)), [], 'a method that nobody has judged')
})

for (const [name, calls] of Object.entries(CHANGES)) {
  for (const [way, run] of [
    ['sync', typeof fs[`${name}Sync`] === 'function' && (async (words) => fs[`${name}Sync`](...words))],
    ['callback', typeof fs[name] === 'function' && ((words) => promisify((done) => fs[name](...words, done))())],
    ['promise', typeof fs.promises[name] === 'function' && ((words) => fs.promises[name](...words))]
  ]) {
    if (!run) continue
    test(`${name} (${way}) changes nothing that is shared`, async () => {
      const before = seen()
      for (const words of calls) {
        const error = await run(words).then(() => undefined, (failed) => failed)
        assert.deepEqual(seen(), before, `${name} ${words[0]}`)
        assert.equal(error?.code, 'EROFS', `${name} ${words[0]} says so`)
        assert.ok(error.path, 'the error names the place')
      }
      assert.equal(real.readFileSync(mine('file'), 'utf8'), 'mine')
    })
  }
}

test('rights and times of a file that is open to read stay too', async () => {
  const before = seen()
  for (const [name, words] of Object.entries(ON_OPEN_FILES)) {
    const fd = fs.openSync(T, 'r')
    assert.throws(() => fs[`${name}Sync`](fd, ...words), { code: 'EROFS' })
    await assert.rejects(promisify((done) => fs[name](fd, ...words, done))(), { code: 'EROFS' })
    fs.closeSync(fd)
  }
  const handle = await fs.promises.open(T, 'r')
  for (const [name, words] of Object.entries(ON_HANDLES)) await assert.rejects(handle[name](...words), { code: 'EROFS' })
  assert.equal((await handle.readFile()).toString(), 'theirs')
  await handle.close()
  assert.deepEqual(seen(), before)
  // A file of ours may get the number of a shared one that an agent has replaced.
  for (let i = 0; i < 20; i += 1) {
    write(at('.claude/short'))
    fs.closeSync(fs.openSync(at('.claude/short')))
    real.rmSync(at('.claude/short'))
    const own = fs.openSync(mine(`new-${i}`), 'w')
    fs.fchmodSync(own, 0o600)
    fs.closeSync(own)
  }
})

test('a stream, a name taken from the module and a call by a promise are held too', async () => {
  const before = seen()
  for (const make of [() => fs.createWriteStream(T), () => new fs.WriteStream(NEW), () => names.createWriteStream(T, { flags: 'a' })]) {
    await assert.rejects(new Promise((done, failed) => make().on('error', failed).on('finish', done).end('x')), { code: 'EROFS' })
  }
  assert.throws(() => names.writeFileSync(T, 'x'), { code: 'EROFS' })
  await assert.rejects(promisify(fs.writeFile)(T, 'x'), { code: 'EROFS' })
  assert.deepEqual(seen(), before)
})

test('a place counts by where it really ends', () => {
  real.mkdirSync(at('.ikarus'))
  real.symlinkSync(at('.claude'), at('.ikarus/one'))
  real.symlinkSync(at('.ikarus/one'), mine('two'))
  real.symlinkSync(at('.claude/not-there-yet'), mine('later'))
  real.symlinkSync(T, mine('direct'))
  const before = seen()
  for (const place of [at('.ikarus/one/settings.json'), mine('two/settings.json'), mine('two/new/deep'), mine('later'), mine('direct'), `${mine()}/../home/.claude.json`]) {
    assert.throws(() => fs.writeFileSync(place, 'x'), { code: 'EROFS' }, place)
  }
  assert.throws(() => fs.mkdirSync(mine('two/new/deep'), { recursive: true }), { code: 'EROFS' })
  assert.deepEqual(seen(), before)
  // The system follows a link before it goes one folder up.
  assert.throws(() => fs.writeFileSync(`${mine('two')}/../.claude.json`, 'x'), { code: 'EROFS' })
  // The link itself is ours.
  fs.unlinkSync(mine('direct'))
  fs.unlinkSync(at('.ikarus/one'))
  assert.equal(real.readFileSync(T, 'utf8'), 'theirs')
})

test('an agent folder that the user keeps elsewhere by a link is shared, also through a link of ours', () => {
  for (const [name, kept] of [['.claude', 'dotfiles/claude'], ['.claude.json', 'dotfiles/claude.json']]) {
    real.mkdirSync(at('dotfiles'), { recursive: true })
    real.renameSync(at(name), at(kept))
    real.symlinkSync(at(kept), at(name))
  }
  real.mkdirSync(at('.ikarus'))
  real.symlinkSync(at('.claude/settings.json'), at('.ikarus/settings.json'))
  const before = seen()
  for (const place of ['.claude/settings.json', '.claude/new', '.claude.json', '.ikarus/settings.json']) {
    assert.throws(() => fs.writeFileSync(at(place), 'x'), { code: 'EROFS' }, place)
  }
  assert.deepEqual(seen(), before)
  // By its own name it is a file in a project of the user.
  fs.writeFileSync(at('dotfiles/claude.json'), 'mine')
})

test('a writer that looks up where a linked setting lies is held there too', async () => {
  const ways = {
    realpathSync: (place) => fs.realpathSync(place),
    'realpathSync.native': (place) => fs.realpathSync.native(place),
    realpath: (place) => promisify(fs.realpath)(place),
    'realpath.native': (place) => promisify(fs.realpath.native)(place),
    'promises.realpath': (place) => fs.promises.realpath(place),
    readlinkSync: (place) => fs.readlinkSync(place),
    readlink: (place) => promisify(fs.readlink)(place),
    'promises.readlink': (place) => fs.promises.readlink(place)
  }
  for (const [name, look] of Object.entries(ways)) {
    const kept = (...steps) => at('kept', name, ...steps)
    write(kept('set.json'))
    write(kept('notes.txt'))
    write(at('.claude', name, 'x'))
    real.symlinkSync(kept('set.json'), at('.claude', name, 'set.json'))
    const place = await look(at('.claude', name, 'set.json'))
    assert.equal(place, kept('set.json'), name)
    assert.throws(() => fs.writeFileSync(place, 'x'), { code: 'EROFS' }, name)
    for (const near of ['set.json.bak', '.set.json.1.tmp']) assert.throws(() => fs.writeFileSync(kept(near), 'x'), { code: 'EROFS' }, near)
    assert.throws(() => fs.renameSync(mine('file'), place), { code: 'EROFS' }, name)
    assert.equal(real.readFileSync(place, 'utf8'), 'theirs')
    fs.writeFileSync(kept('notes.txt'), 'mine')
    fs.writeFileSync(kept('set.json5'), 'mine')
  }
})

test('the folder of an agent that is a link is held by its real name, but linked skills and texts stay free', () => {
  for (const [name, kept] of [['.codex', 'whole/codex'], ['.config/opencode', 'whole/opencode'], ['.config', 'whole/config']]) {
    real.rmSync(at(name), { recursive: true, force: true })
    write(at(kept, 'a.json'))
    real.mkdirSync(path.dirname(at(name)), { recursive: true })
    real.symlinkSync(at(kept), at(name))
    assert.equal(fs.realpathSync(at(name)), at(kept))
    if (name !== '.config') assert.throws(() => fs.writeFileSync(at(kept, 'new.json'), 'x'), { code: 'EROFS' }, name)
  }
  // Every program has its folder in .config, ours too.
  fs.mkdirSync(at('.config/ikarus-desktop'))
  fs.writeFileSync(fs.realpathSync(at('.config/ikarus-desktop')) + '/a', 'ours')
  for (const [from, to] of [['.claude/skills/one', 'project/skill'], ['.claude/CLAUDE.md', 'project/CLAUDE.md'], ['.claude/plugins', 'project/plugins']]) {
    write(at(to, to.endsWith('.md') ? '../other' : 'SKILL.md'))
    if (to.endsWith('.md')) write(at(to))
    real.mkdirSync(path.dirname(at(from)), { recursive: true })
    real.symlinkSync(at(to), at(from))
    fs.realpathSync(at(from))
    fs.writeFileSync(to.endsWith('.md') ? at(to) : at(to, 'SKILL.md'), 'mine')
  }
})

test('our own places stay ours, also behind a link, but a link of ours opens no folder of others', () => {
  real.mkdirSync(path.join(base, 'disk'))
  real.symlinkSync(path.join(base, 'disk'), at('.ikarus'))
  for (const place of ['.ikarus/a', '.config/ikarus/a', '.config/Ikarus-dev/a', '.local/share/ikarus/a', '.local/bin/ikarus', '.cache/ikarus/a', '.config/systemd/user/ikarus.service', '.local/share/applications/ikarus.desktop', 'project/.claude/settings.json', 'project/.git/config']) {
    fs.mkdirSync(path.dirname(at(place)), { recursive: true })
    fs.writeFileSync(at(place), 'ours')
  }
  for (const [target, open] of [['.dotfiles/ikarus', true], ['.claude', false], ['.config/later', false]]) {
    real.rmSync(at('.ikarus'))
    real.mkdirSync(at(target), { recursive: true })
    real.symlinkSync(at(target), at('.ikarus'))
    if (open) fs.writeFileSync(at('.ikarus/a'), 'ours')
    else assert.throws(() => fs.writeFileSync(at('.ikarus/a'), 'x'), { code: 'EROFS' }, target)
  }
  real.symlinkSync(at('.claude'), mine('my-ikarus'))
  env.IKARUS_USER_DATA_PATH = mine('my-ikarus')
  assert.throws(() => fs.writeFileSync(mine('my-ikarus/a'), 'x'), { code: 'EROFS' })
  for (const place of ['.local/bin/orca', '.config/autostart/orca.desktop', '.local/share/applications/mimeapps.list']) {
    real.mkdirSync(path.dirname(at(place)), { recursive: true })
    assert.throws(() => fs.writeFileSync(at(place), 'x'), { code: 'EROFS' }, place)
  }
})

test('a folder above a shared one is neither removed nor moved', async () => {
  write(path.join(base, 'work/codex/config.toml'))
  env.CODEX_HOME = path.join(base, 'work/codex')
  for (const place of [home, path.join(base, 'work')]) {
    assert.throws(() => fs.rmSync(place, { recursive: true }), { code: 'EROFS' }, place)
    await assert.rejects(fs.promises.rename(place, path.join(base, 'moved')), { code: 'EROFS' }, place)
  }
  fs.rmSync(mine(), { recursive: true })
})

test('a copy of a whole folder is judged by every place that it would write', async () => {
  const forms = { sync: async (...words) => fs.cpSync(...words), callback: promisify(fs.cp), promise: fs.promises.cp }
  const from = (...steps) => mine('from', ...steps)
  for (const name of ['above/.claude/settings.json', 'above/a.txt', 'new/.claude/new/deep', 'link/in/settings.json', 'file/one.json', 'config/later/settings', 'moved/codex/config.toml', 'whole/settings.json']) write(from(name), 'x')
  real.mkdirSync(from('far'))
  real.symlinkSync(from('whole'), from('far/in'))
  for (const name of ['project', 'single', '.config/ikarus']) real.mkdirSync(at(name), { recursive: true })
  real.symlinkSync(at('.claude'), at('project/in'))
  real.symlinkSync(T, at('single/one.json'))
  env.CODEX_HOME = path.join(base, 'not-there/codex')
  const before = seen()
  for (const [form, cp] of Object.entries(forms)) {
    for (const [source, target, more] of [['above', home], ['new', home], ['link', at('project')], ['file', at('single')], ['far', at('project'), { dereference: true }], ['config', at('.config')], ['moved', path.join(base, 'not-there')]]) {
      await assert.rejects(cp(from(source), target, { recursive: true, ...more }), { code: 'EROFS' }, `${form} ${source}`)
      assert.deepEqual(seen(), before, `${form} ${source}`)
      assert.equal(real.existsSync(path.join(base, 'not-there')), false, `${form} ${source}`)
    }
  }
  // A copy that touches nothing of others goes through, also beside them and with a folder that is there already.
  write(from('fine/work/.claude/settings.json'), 'mine')
  write(from('fine/.config/ikarus/one'), 'mine')
  real.mkdirSync(from('fine/.claude'))
  for (const [form, cp] of Object.entries(forms)) {
    await cp(from('fine'), home, { recursive: true })
    for (const name of ['work/.claude/settings.json', '.config/ikarus/one']) {
      assert.equal(real.readFileSync(at(name), 'utf8'), 'mine', form)
      real.rmSync(at(name))
    }
    assert.equal(real.readFileSync(T, 'utf8'), 'theirs')
  }
})

test('the guard says when it cannot hold a function', () => {
  const frozen = { ...real, promises: { ...real.promises } }
  for (const symbol of Object.getOwnPropertySymbols(frozen)) delete frozen[symbol]
  Object.defineProperty(frozen, 'writeFileSync', { value: real.writeFileSync, writable: false, configurable: false })
  assert.throws(() => keepSharedFiles(BRAND, { ...host, sets: [frozen], proc: { env, platform: 'linux' } }), /writeFileSync/)
})

test('a project of the user in a hidden folder stays his, but not one in the folder of an agent', () => {
  for (const place of ['.notes/book/.git/HEAD', '.claude/plugins/one/.git/HEAD']) write(at(place))
  fs.writeFileSync(at('.notes/book/page.md'), 'mine')
  fs.mkdirSync(at('.notes/book/new/deep'), { recursive: true })
  assert.throws(() => fs.writeFileSync(at('.notes/loose.md'), 'x'), { code: 'EROFS' })
  assert.throws(() => fs.writeFileSync(at('.claude/plugins/one/page.md'), 'x'), { code: 'EROFS' })
})

test('the folder of an agent that the user has moved is shared, and no name opens one', () => {
  for (const name of ['codex', 'claude', 'config/later', 'config/ikarus', 'work']) real.mkdirSync(path.join(base, name), { recursive: true })
  write(path.join(base, 'opencode.json'))
  Object.assign(env, { CODEX_HOME: path.join(base, 'codex'), CLAUDE_CONFIG_DIR: path.join(base, 'claude'), XDG_CONFIG_HOME: path.join(base, 'config'), OPENCODE_CONFIG: path.join(base, 'opencode.json'), WORK_HOME: path.join(base, 'work'), HERMES_HOME: '/' })
  for (const place of ['codex/config.toml', 'claude/settings.json', 'config/later/one', 'opencode.json']) assert.throws(() => fs.writeFileSync(path.join(base, place), 'x'), { code: 'EROFS' }, place)
  for (const place of ['config/ikarus/one', 'work/project', 'mine/file']) fs.writeFileSync(path.join(base, place), 'x')
  env.IKARUS_USER_DATA_PATH = at('.claude')
  assert.throws(() => fs.writeFileSync(T, 'x'), { code: 'EROFS' })
  env.IKARUS_USER_DATA_PATH = at('.try-ikarus')
  fs.mkdirSync(at('.try-ikarus/a'), { recursive: true })
})

test('a call that changes nothing goes through, and each folder is named once', () => {
  fs.mkdirSync(at('.claude'), { recursive: true })
  fs.rmSync(at('.claude/none'), { force: true })
  assert.throws(() => fs.unlinkSync(at('.claude/none')), { code: 'ENOENT' })
  assert.equal(fs.readFileSync(T, 'utf8'), 'theirs')
  said.length = 0
  for (let i = 0; i < 50; i += 1) assert.throws(() => fs.writeFileSync(at(`.qwen/settings.${i}.tmp`), 'x'), { code: 'EROFS' })
  for (let i = 0; i < 50; i += 1) assert.throws(() => fs.writeFileSync(at(`.qwen.json.${i}.tmp`), 'x'), { code: 'EROFS' })
  assert.equal(said.pop(), `${BRAND.name} leaves ${at('.qwen.json.0.tmp')} as it is, because Orca and your agents use it too.`)
  assert.deepEqual(said, [`${BRAND.name} leaves ${at('.qwen')} as it is, because Orca and your agents use it too.`])
})

test('on a Mac the folder Library counts, without regard to capital letters, but not the cloud folders in it', () => {
  const mac = { ...fs, promises: { ...fs.promises } }
  for (const [name, one] of Object.entries(real)) if (typeof one === 'function') mac[name] = one
  for (const symbol of Object.getOwnPropertySymbols(mac)) delete mac[symbol]
  keepSharedFiles(BRAND, { ...host, sets: [mac], proc: { env, platform: 'darwin' } })
  for (const place of ['Library/Preferences', 'Library/Application Support/Ikarus', 'Library/Caches/dev.ikarus.app', 'Library/Mobile Documents/book', 'LIBRARY/x']) real.mkdirSync(at(place), { recursive: true })
  for (const place of ['Library/Preferences/com.example.plist', 'LIBRARY/x/one', '.CLAUDE/settings.json']) {
    assert.throws(() => mac.writeFileSync(at(place), 'x'), { code: 'EROFS' }, place)
  }
  for (const place of ['Library/Application Support/Ikarus/one', 'Library/Mobile Documents/book/page']) mac.writeFileSync(at(place), 'x')
  env.CODEX_HOME = at('Library/Mobile Documents/codex')
  real.mkdirSync(env.CODEX_HOME)
  assert.throws(() => mac.writeFileSync(path.join(env.CODEX_HOME, 'one'), 'x'), { code: 'EROFS' })
})

test('the names come from the release', () => {
  for (const name of ['.claude', '.codex', '.gemini', '.orca', '.config']) assert.ok(NAMES_OF_ORCA.folders.includes(name), name)
  for (const name of ['CODEX_HOME', 'CLAUDE_CONFIG_DIR', 'XDG_CONFIG_HOME']) assert.ok(NAMES_OF_ORCA.variables.includes(name), name)
})
