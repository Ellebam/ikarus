// An invented release with programs that make files, and an invented set of our changes.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { made } from '../made.mjs'

const LIST = "const fs=require('fs');fs.writeFileSync('list.ts','// '+fs.readFileSync('words.txt','utf8'))"
const COUNT = "const fs=require('fs');fs.writeFileSync('count.ts',String(fs.readFileSync('list.ts','utf8').length))"

function trial(t, { files = {}, scripts = {}, ours }) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'made-')))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const tree = join(root, 'release')
  const all = { 'words.txt': 'one', 'list.ts': '// one', 'count.ts': '6', 'list.js': LIST, 'count.js': COUNT, '.gitignore': 'node_modules\n', ...files }
  // The second program comes first in the list, although it reads what the other one makes.
  all['package.json'] = JSON.stringify({ scripts: { 'generate:count': 'node count.js', 'generate:list': 'node list.js', build: 'exit 9', ...scripts } })
  for (const [name, text] of Object.entries(all)) {
    mkdirSync(dirname(join(tree, name)), { recursive: true })
    writeFileSync(join(tree, name), text)
  }
  const git = (...args) => execFileSync('git', ['-C', tree, '-c', 'user.name=T', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', ...args])
  git('init', '-q')
  git('add', '-A')
  git('commit', '-qm', 'Release')
  const apply = join(root, 'apply.cjs')
  writeFileSync(apply, `const fs=require('fs');process.chdir(process.argv[2]);${ours}`)
  return { tree, read: (name) => readFileSync(join(tree, name), 'utf8'), run: (limit) => made(tree, apply, limit) }
}

test('a file that our change makes old is made again, also through a second program', (t) => {
  const { run, read } = trial(t, { ours: "fs.writeFileSync('words.txt','one two')" })
  assert.deepEqual(run(), { programs: 2, checked: [], old: [], again: ['count.ts', 'list.ts'] })
  assert.equal(read('list.ts'), '// one two')
  assert.equal(read('count.ts'), '10')
  assert.equal(read('words.txt'), 'one two')
})

test('a file that Orca ships too old stays as it is and is named', (t) => {
  const { run, read } = trial(t, { files: { 'count.ts': '5' }, ours: "fs.writeFileSync('other.txt','ours')" })
  assert.deepEqual(run(), { programs: 2, checked: [], old: ['count.ts'], again: [] })
  assert.equal(read('count.ts'), '5')
  assert.equal(read('other.txt'), 'ours')
})

test('a file that is too old in Orca is made again when our change reaches it', (t) => {
  const { run, read } = trial(t, { files: { 'count.ts': '5' }, ours: "fs.writeFileSync('words.txt','one two')" })
  assert.deepEqual(run().again, ['count.ts', 'list.ts'])
  assert.equal(read('count.ts'), '10')
})

test('a change of ours in a made file stops', (t) => {
  const { run } = trial(t, { ours: "fs.appendFileSync('list.ts',' and ours')" })
  assert.throws(run, /change files of ours: list\.ts\. Put the finished text into our change or change what the program reads/)
})

test('a new file that only the programs of Orca leave behind goes away again', (t) => {
  const { run, tree } = trial(t, { scripts: { 'sync:extra': 'echo extra > extra.txt' }, ours: "fs.writeFileSync('other.txt','ours')" })
  assert.deepEqual(run().old, ['extra.txt'])
  assert.equal(existsSync(join(tree, 'extra.txt')), false)
})

test('a program that fails or never ends its changes stops', (t) => {
  assert.throws(trial(t, { scripts: { 'sync:bad': 'exit 3' }, ours: '' }).run, /fails in the untouched release already: sync:bad/)
  assert.throws(trial(t, { scripts: { 'sync:bad': 'exit 3', 'verify:bad': 'exit 1' }, ours: '' }).run, /fails in the untouched release already: sync:bad/)
  const ours = "fs.writeFileSync('words.txt','bad')"
  assert.throws(trial(t, { scripts: { 'sync:bad': '! grep -q bad words.txt' }, ours }).run, /fails with our changes: sync:bad/)
  assert.throws(trial(t, { scripts: { 'sync:bad': '! grep -q bad words.txt', 'verify:bad': 'true' }, ours }).run, /fails with our changes: sync:bad/)
  assert.throws(trial(t, { scripts: { 'sync:more': 'echo more >> more.txt' }, ours: '' }).run, /still change files after 4 rounds: more\.txt/)
})

test('a release with changes or without such programs stops', (t) => {
  const changed = trial(t, { ours: '' })
  writeFileSync(join(changed.tree, 'words.txt'), 'mine')
  assert.throws(changed.run, /has changes already/)
  const none = trial(t, { ours: '', scripts: { 'generate:count': undefined, 'generate:list': undefined } })
  assert.throws(none.run, /names no program/)
})

test('a program that cannot run here counts when its own check is content', (t) => {
  const scripts = { 'generate:far': 'exit 7', 'verify:far': '! grep -q two words.txt' }
  assert.deepEqual(trial(t, { scripts, ours: "fs.writeFileSync('other.txt','ours')" }).run().checked, ['generate:far'])
  assert.throws(trial(t, { scripts, ours: "fs.writeFileSync('words.txt','one two')" }).run, /fails with our changes: generate:far/)
})

test('our changes that do not fit stop with one sentence', (t) => {
  assert.throws(trial(t, { ours: 'process.exit(1)' }).run, /our changes do not fit this release, ask fork\/fit\.mjs/)
})

test('a name that looks like a pattern takes no other file back', (t) => {
  const scripts = { 'sync:far': "printf new > '[ab].txt'" }
  const { run, read } = trial(t, { files: { '[ab].txt': 'old', 'a.txt': 'a' }, scripts, ours: "fs.writeFileSync('a.txt','ours')" })
  assert.deepEqual(run().old, ['[ab].txt'])
  assert.equal(read('[ab].txt'), 'old')
  assert.equal(read('a.txt'), 'ours')
})

test('a program may make a link to a folder, and a changed right counts as a change', (t) => {
  const scripts = { 'sync:link': '[ -L link ] || ln -s . link' }
  assert.deepEqual(trial(t, { scripts, ours: '' }).run().old, ['link'])
  const other = { files: { link: 'x' }, scripts: { 'sync:link': '[ ! -L link ] || ln -sfn list.js link' }, ours: "fs.rmSync('link');fs.symlinkSync('count.js','link')" }
  assert.throws(trial(t, other).run, /change files of ours: link\./)
  const { run } = trial(t, { scripts: { 'sync:right': 'chmod 644 words.txt' }, ours: "fs.writeFileSync('words.txt','two');fs.chmodSync('words.txt',0o755)" })
  assert.throws(run, /change files of ours: words\.txt/)
})

test('only the top folder of its own checkout with a commit is taken', (t) => {
  const { tree } = trial(t, { files: { 'orca/package.json': '{"scripts":{"sync:a":"true"}}' }, ours: '' })
  assert.throws(() => made(join(tree, 'orca')), /must be a Git checkout of its own/)
  const empty = realpathSync(mkdtempSync(join(tmpdir(), 'made-')))
  t.after(() => rmSync(empty, { recursive: true, force: true }))
  execFileSync('git', ['-C', empty, 'init', '-q'])
  assert.throws(() => made(empty), /has no commit/)
})

test('a file that Git leaves out counts too', (t) => {
  // A program that does nothing when its store exists, and one that reads what a later one makes.
  const files = { '.gitignore': 'store\n', 'a.txt': 'one', 'b.txt': 'one' }
  const keep = { 'sync:a': '[ -e store/a ] || { mkdir -p store; cat words.txt > a.txt; touch store/a; }' }
  const first = trial(t, { files, scripts: keep, ours: "fs.writeFileSync('words.txt','two')" })
  assert.deepEqual(first.run().again, ['a.txt', 'list.ts'])
  assert.equal(first.read('a.txt'), 'two')
  const none = trial(t, { scripts: { 'sync:new': 'mkdir -p new/deep; echo x > new/deep/x' }, ours: '' })
  none.run()
  assert.equal(existsSync(join(none.tree, 'new')), false)
  const chain = { 'sync:a': 'mkdir -p store; touch store/n; cat store/n > b.txt', 'sync:b': 'cat words.txt > store/n' }
  const second = trial(t, { files, scripts: chain, ours: "fs.writeFileSync('words.txt','two')" })
  second.run()
  assert.equal(second.read('b.txt'), 'two')
  const ours = "fs.mkdirSync('store');fs.writeFileSync('store/n','ours')"
  assert.throws(trial(t, { files, scripts: chain, ours }).run, /change files of ours: store\/n/)
})

test('the untouched run leaves nothing behind for the run with our changes', (t) => {
  const files = { '.gitignore': 'node_modules\nstore\n', 'a.txt': 'one' }
  const fill = (store) => ({ 'sync:a': `[ -e ${store} ] || { mkdir -p ${store}; cat words.txt > a.txt; }` })
  // A store of the dependencies, one in Git itself and an empty folder.
  for (const store of ['node_modules/.cache/a', '.git/store', 'empty']) {
    const { run, read, tree } = trial(t, { files, scripts: fill(store), ours: "fs.writeFileSync('words.txt','two')" })
    writeFileSync(join(tree, 'store'), 'before')
    run()
    assert.equal(read('a.txt'), 'two', store)
  }
})

test('a folder given through a link is copied, and linked dependencies stop', (t) => {
  const scripts = { 'sync:a': '[ -e node_modules/.cache ] || { mkdir -p node_modules/.cache; cat words.txt > a.txt; }' }
  const { run, read, tree } = trial(t, { files: { 'a.txt': 'one' }, scripts, ours: "fs.writeFileSync('words.txt','two')" })
  renameSync(tree, `${tree}-1`)
  symlinkSync('release-1', tree)
  run()
  assert.equal(read('a.txt'), 'two')
  const linked = trial(t, { files: { '.gitignore': 'node_modules' }, scripts, ours: '' })
  symlinkSync(dirname(linked.tree), join(linked.tree, 'node_modules'))
  assert.throws(linked.run, /node_modules is a link, install the dependencies in the folder itself/)
})

test('each run has its own home and its own temporary folder, and nothing of them stays', (t) => {
  for (const place of ['$HOME', '$TMPDIR', '${XDG_CACHE_HOME:-$HOME}']) {
    const scripts = { 'sync:a': `[ -e "${place}/made-store" ] || { cat words.txt > a.txt; mkdir "${place}/made-store"; }` }
    const { run, read, tree } = trial(t, { files: { 'a.txt': 'one' }, scripts, ours: "fs.writeFileSync('words.txt','two')" })
    const before = { ...process.env }
    const own = join(dirname(tree), 'own')
    mkdirSync(own)
    Object.assign(process.env, { HOME: own, TMPDIR: own, XDG_CACHE_HOME: own })
    try {
      run()
    } finally {
      for (const name of ['HOME', 'TMPDIR', 'XDG_CACHE_HOME']) {
        if (before[name] === undefined) delete process.env[name]
        else process.env[name] = before[name]
      }
    }
    assert.equal(read('a.txt'), 'two', place)
    assert.deepEqual(readdirSync(own), [], place)
  }
})

test('a file that Git leaves out is never taken back', (t) => {
  const scripts = { 'sync:a': 'echo made > built.out; echo made > new.out' }
  const { run, read, tree } = trial(t, { files: { '.gitignore': '*.out\n' }, scripts, ours: '' })
  writeFileSync(join(tree, 'built.out'), 'before')
  assert.deepEqual(run().old, [])
  assert.deepEqual([read('built.out'), read('new.out')], ['made\n', 'made\n'])
})

test('a program that asks Git for its files sees ours', (t) => {
  const scripts = { 'sync:all': "git ls-files '*.md' > all.txt" }
  const files = { 'a.md': 'a', 'b.md': 'b', 'all.txt': 'a.md\nb.md\n' }
  const { run, read, tree } = trial(t, { files, scripts, ours: "fs.rmSync('a.md');fs.writeFileSync('c.md','c')" })
  assert.deepEqual(run().again, ['all.txt'])
  assert.equal(read('all.txt'), 'b.md\nc.md\n')
  const state = execFileSync('git', ['-C', tree, 'status', '--porcelain'], { encoding: 'utf8' })
  assert.equal(state, ' D a.md\n M all.txt\n?? c.md\n')
})

test('a change that Git does not see counts too', (t) => {
  const files = { '.gitattributes': '* text=auto\n', 'a.txt': 'a\n' }
  const ends = { 'sync:ends': "printf 'a\\r\\n' > a.txt" }
  const first = trial(t, { files, scripts: ends, ours: '' })
  assert.deepEqual([first.run().old, first.read('a.txt')], [['a.txt'], 'a\n'])
  const undone = { 'sync:ends': "printf 'a\\n' > a.txt" }
  assert.throws(trial(t, { files, scripts: undone, ours: "fs.writeFileSync('a.txt','a\\r\\n')" }).run, /change files of ours: a\.txt/)
  const right = trial(t, { files, scripts: { 'sync:right': 'chmod 755 a.txt' }, ours: '' })
  execFileSync('git', ['-C', right.tree, 'config', 'core.fileMode', 'false'])
  assert.deepEqual([right.run().old, statSync(join(right.tree, 'a.txt')).mode & 0o100], [['a.txt'], 0])
  const blind = trial(t, { files, scripts: { 'sync:a': 'cat words.txt > a.txt' }, ours: "fs.writeFileSync('words.txt','two')" })
  execFileSync('git', ['-C', blind.tree, 'update-index', '--assume-unchanged', 'a.txt'])
  assert.deepEqual(blind.run().again, ['a.txt', 'list.ts'])
  const moved = trial(t, { files: { 'd/x': 'x' }, scripts: { 'sync:d': '[ -L d ] || { mv d e; ln -s e d; }' }, ours: "fs.writeFileSync('d/own','ours')" })
  assert.throws(moved.run, /change files of ours: d\/own/)
})

test('a step through a place that is not looked at still reaches the made file', (t) => {
  // The program that reads the store comes before the one that fills it.
  for (const store of ['node_modules/.client', '$TMPDIR/client']) {
    const scripts = { 'sync:a': `[ ! -e "${store}" ] || cat "${store}" > a.txt`, 'sync:b': `mkdir -p node_modules; cat words.txt > "${store}"`, 'generate:list': undefined, 'generate:count': undefined }
    const { run, read } = trial(t, { files: { 'a.txt': 'one' }, scripts, ours: "fs.writeFileSync('words.txt','two')" })
    assert.deepEqual([run().again, read('a.txt')], [['a.txt'], 'two'], store)
  }
})

test('a program that asks Git for its files sees a file that was just made', (t) => {
  const scripts = { 'sync:all': "git ls-files '*.md' > all.txt", 'sync:new': '[ "$(cat words.txt)" = one ] || echo x > new.md' }
  const { run, read } = trial(t, { files: { 'all.txt': '' }, scripts, ours: "fs.writeFileSync('words.txt','two')" })
  run()
  assert.equal(read('all.txt'), 'new.md\n')
})

test('a program that cannot start stops the release and not this process', (t) => {
  const { run } = trial(t, { scripts: { 'sync:long': `: ${'x'.repeat(3 << 20)}` }, ours: '' })
  assert.throws(run, /already: sync:long \(it does not start: E2BIG\)/)
})

test('a file that does not come back as Orca ships it stops', (t) => {
  const scripts = { 'sync:old': 'echo new > old.txt' }
  const ends = trial(t, { files: { 'old.txt': 'old\n' }, scripts, ours: "fs.writeFileSync('.gitattributes','*.txt text eol=crlf\\n')" })
  assert.throws(ends.run, /cannot be taken back to what Orca ships: old\.txt/)
  const link = { 'sync:d': '[ -L d ] || { rm -r d; ln -s e d; }' }
  const { run } = trial(t, { files: { 'd/x': 'd', 'e/y': 'y' }, scripts: link, ours: "fs.writeFileSync('.gitignore','d\\n');fs.writeFileSync('e/x','ours')" })
  assert.throws(run, /cannot be taken back to what Orca ships: .*e\/x/)
})

test('a program that fails and leaves a file half made stops', (t) => {
  const scripts = { 'generate:far': 'cat words.txt > far.txt; exit 7', 'verify:far': 'true' }
  const { run } = trial(t, { files: { 'far.txt': 'one' }, scripts, ours: "fs.writeFileSync('words.txt','two')" })
  assert.throws(run, /generate:far \(it gives no reason\) and leaves files half made: far\.txt/)
})

test('no hook of the release runs when a file is taken back', (t) => {
  const { run, tree } = trial(t, { files: { 'count.ts': '5' }, ours: '' })
  mkdirSync(join(tree, '.git/hooks'), { recursive: true })
  writeFileSync(join(tree, '.git/hooks/post-checkout'), '#!/bin/sh\necho hook > hook.txt\n')
  chmodSync(join(tree, '.git/hooks/post-checkout'), 0o755)
  assert.deepEqual(run().old, ['count.ts'])
  assert.equal(existsSync(join(tree, 'hook.txt')), false)
})

test('the reason of Git is given, and a long list is cut', (t) => {
  const broken = trial(t, { ours: '' })
  writeFileSync(join(broken.tree, '.git/config'), '[core\n')
  assert.throws(broken.run, /Git fails in the release: fatal: bad config/)
  const many = { 'sync:many': 'for n in $(seq 1 30); do echo x >> m$n.txt; done' }
  assert.throws(trial(t, { scripts: many, ours: '' }).run, /rounds: (m\d+\.txt, ){19}m\d+\.txt and 10 more$/)
})

test('a file that we delete stays away, and one that a program makes again stops', (t) => {
  const scripts = { 'sync:a': '[ -e a.txt ] || printf a > a.txt' }
  assert.throws(trial(t, { files: { 'a.txt': 'a' }, scripts, ours: "fs.rmSync('a.txt')" }).run, /change files of ours: a\.txt/)
  const { tree, run } = trial(t, { files: { 'a.txt': 'a' }, ours: "fs.rmSync('a.txt')" })
  run()
  assert.equal(existsSync(join(tree, 'a.txt')), false)
})

test('a folder that becomes a file with our text is not taken back', (t) => {
  const scripts = { 'sync:d': 'rm -rf d; cat words.txt > d' }
  const { run, read } = trial(t, { files: { 'd/x': 'x' }, scripts, ours: "fs.writeFileSync('words.txt','two')" })
  assert.deepEqual(run().again, ['d', 'd/x', 'list.ts'])
  assert.equal(read('d'), 'two')
})

test('nothing of a program goes on after it', async (t) => {
  const { run, tree } = trial(t, { scripts: { 'sync:late': '(sleep 2; echo late > late.txt) &' }, ours: '' })
  run()
  await new Promise((done) => setTimeout(done, 2500))
  assert.equal(existsSync(join(tree, 'late.txt')), false)
  const stubborn = trial(t, { scripts: { 'sync:long': "trap '' TERM; sleep 30; sleep 30" }, ours: '' })
  const before = Date.now()
  assert.throws(() => stubborn.run(500), /already: sync:long \(not done after 0\.5 seconds\)/)
  assert.ok(Date.now() - before < 10_000)
})

test('a program that fails only in the untouched release runs with our changes', (t) => {
  const scripts = { 'generate:far': 'grep -q two words.txt && cat words.txt > far.txt', 'verify:far': 'true' }
  const { run, read } = trial(t, { scripts, ours: "fs.writeFileSync('words.txt','two')" })
  assert.deepEqual([run().checked, read('far.txt')], [[], 'two'])
})

test('a release with another repository in it or a program that leaves its folder stops', (t) => {
  const far = trial(t, { ours: '' })
  const scripts = JSON.stringify({ scripts: { 'sync:far': `echo far > ${far.tree}/far.txt` } })
  const git = (...args) => execFileSync('git', ['-C', far.tree, '-c', 'user.name=T', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', ...args])
  writeFileSync(join(far.tree, 'package.json'), scripts)
  git('commit', '-qam', 'Far')
  assert.throws(far.run, /write outside their folder: far\.txt/)
  const sub = trial(t, { ours: '' })
  const id = execFileSync('git', ['-C', sub.tree, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim()
  const more = (...args) => execFileSync('git', ['-C', sub.tree, '-c', 'user.name=T', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', ...args])
  mkdirSync(join(sub.tree, 'sub'))
  more('update-index', '--add', '--cacheinfo', `160000,${id},sub`)
  more('commit', '-qm', 'Sub')
  assert.throws(sub.run, /holds another repository: sub/)
})

test('a program that our change adds or changes runs, and a broken list stops', (t) => {
  const list = (change) => `const p=JSON.parse(fs.readFileSync('package.json'));${change};fs.writeFileSync('package.json',JSON.stringify(p))`
  const add = trial(t, { ours: list("p.scripts['generate:new']='echo ours > new.txt'") })
  assert.deepEqual([add.run().again, add.read('new.txt')], [['new.txt'], 'ours\n'])
  const other = trial(t, { scripts: { 'sync:a': 'echo a > a.txt' }, ours: list("p.scripts['sync:a']='echo b > a.txt'") })
  other.run()
  assert.equal(other.read('a.txt'), 'b\n')
  assert.throws(trial(t, { ours: "fs.writeFileSync('package.json','{')" }).run, /package\.json cannot be read/)
  assert.throws(trial(t, { ours: list('p.scripts=null') }).run, /names no program/)
})

test('a program that fails says why, without signs that move the screen', (t) => {
  const bad = { 'sync:bad': "echo first; printf 'Error: no \\033[2Jword\\n' >&2; echo last >&2; exit 3" }
  assert.throws(trial(t, { scripts: bad, ours: '' }).run, /already: sync:bad \(Error: no \?\[2Jword\)$/)
  const ours = "fs.writeFileSync('words.txt','bad')"
  assert.throws(trial(t, { scripts: { 'sync:bad': '! grep bad words.txt' }, ours }).run, /with our changes: sync:bad \(bad\)$/)
  const node = "printf 'node:internal/errors:986\\n  throw new Error(x)\\nTypeError: this is it\\n' >&2; exit 1"
  assert.throws(trial(t, { scripts: { 'sync:bad': node }, ours: '' }).run, /sync:bad \(TypeError: this is it\)$/)
})

test('a file may become a folder and back, and a program may stage or commit', (t) => {
  const files = { thing: 'file', 'dir/a.txt': 'a' }
  const turn = { 'sync:turn': 'if [ -f thing ]; then rm thing; mkdir thing; echo x > thing/x; fi; if [ -d dir ]; then rm -r dir; echo x > dir; fi' }
  const { run, read } = trial(t, { files, scripts: turn, ours: '' })
  assert.deepEqual(run().old, ['dir', 'dir/a.txt', 'thing', 'thing/x'])
  assert.deepEqual([read('thing'), read('dir/a.txt')], ['file', 'a'])
  const git = 'git -c user.name=T -c user.email=t@example.invalid -c commit.gpgsign=false'
  const stage = trial(t, { scripts: { 'sync:a': `[ -e s.txt ] || { echo s > s.txt; git add s.txt; ${git} commit -qm x; echo t > t.txt; git add t.txt; }` }, ours: '' })
  const head = () => execFileSync('git', ['-C', stage.tree, 'rev-list', '--count', 'HEAD'], { encoding: 'utf8' })
  assert.deepEqual(stage.run().old, ['s.txt', 't.txt'])
  assert.equal(head(), '1\n')
  assert.equal(execFileSync('git', ['-C', stage.tree, 'status', '--porcelain'], { encoding: 'utf8' }), '')
})

test('a long chain in a bad order comes to its end', (t) => {
  const files = Object.fromEntries([1, 2, 3, 4, 5].map((n) => [`c${n}.txt`, 'one']))
  const scripts = Object.fromEntries([5, 4, 3, 2].map((n) => [`sync:c${n}`, `cat c${n - 1}.txt > c${n}.txt`]))
  const { run, read } = trial(t, { files, scripts, ours: "fs.writeFileSync('c1.txt','two')" })
  run()
  assert.equal(read('c5.txt'), 'two')
})

test('the command stops with one sentence and no more', (t) => {
  const { tree } = trial(t, { files: { 'package.json': '{' }, ours: '' })
  writeFileSync(join(tree, 'package.json'), '{')
  execFileSync('git', ['-C', tree, '-c', 'user.name=T', '-c', 'user.email=t@example.invalid', '-c', 'commit.gpgsign=false', 'commit', '-qam', 'Broken'])
  const program = join(dirname(fileURLToPath(import.meta.url)), '../made.mjs')
  const { status, stdout, stderr } = spawnSync(process.execPath, [program, tree], { encoding: 'utf8' })
  assert.deepEqual([status, stderr], [1, ''])
  assert.match(stdout, /^stops  package\.json cannot be read.*\n$/)
})
