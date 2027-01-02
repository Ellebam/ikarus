import assert from 'node:assert/strict'
import test from 'node:test'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { askedIn, names, owner, places, readWatch } from './watch.mjs'

const cases = [
  ['openat(AT_FDCWD</h>, "a.json", O_WRONLY|O_CREAT, 0600) = 3</h/a.json>', ['/h/a.json']],
  ['openat(AT_FDCWD</h>, "a.json", O_RDONLY|O_CLOEXEC) = 3</h/a.json>', []],
  ['openat(AT_FDCWD</h>, "a.json", O_RDWR) = -1 ENOENT (No such file or directory)', []],
  ['rename("/h/a.tmp", "/h/a") = 0', ['/h/a.tmp', '/h/a']],
  ['renameat2(AT_FDCWD</h>, "a", 5</x>, "b", RENAME_NOREPLACE) = 0', ['/h/a', '/x/b']],
  ['symlink("/h/.orca", "/h/.ikarus/link") = 0', ['/h/.ikarus/link']],
  ['unlinkat(7</h/.orca>, "hook.sh", 0) = 0', ['/h/.orca/hook.sh']],
  ['fchmod(4</h/.claude/settings.json>, 0600) = 0', ['/h/.claude/settings.json']],
  ['bind(3<UNIX-STREAM:[1]>, {sa_family=AF_UNIX, sun_path="/h/s.sock"}, 110) = 0', ['/h/s.sock']],
  ['bind(3<TCP:[1]>, {sa_family=AF_INET, sin_port=htons(6868)}, 16) = 0', []],
  ['mkdir("/h/a\\303\\244", 0700) = 0', [`/h/a\u00c3\u00a4`]]
]
for (const [line, expected] of cases) {
  test(`watch reads ${line.slice(0, 50)}`, () => assert.deepEqual(places(line), expected))
}

test('each place has one owner', () => {
  const who = { home: '/home/one', uid: 1001 }
  const expected = {
    '/home/one/.config/ikarus-desktop/a': 'own',
    '/home/one/.config/ikarus-desktop-other': 'other',
    '/home/one/.orca/agent-hooks/claude-hook.sh': 'orca',
    '/tmp/.orca-daemon-1001/terminals/1.json': 'orca',
    '/tmp/.ikarus-daemon-1001/a.sock': 'own',
    '/home/one/.claude/settings.json': 'shared',
    '/tmp/orcad-browser-vzqDBG': 'throwaway',
    '/tmp/.org.chromium.Chromium.7SKg9K': 'throwaway',
    '/tmp/scoped_dir-orca': 'other',
    '/home/one/.cache/dconf/user': 'desktop',
    '/home/one/.cache/orca': 'other',
    '/tmp/orca-cookie-import-diag.log': 'other',
    '/etc/hosts': 'other'
  }
  for (const [place, whose] of Object.entries(expected)) assert.equal(owner(place, who), whose, place)
})

test('a relative name belongs to the folder its process stood in', () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'ikarus-watch-'))
  const put = (pid, lines) => fs.writeFileSync(path.join(folder, `t.${pid}`), lines.join('\n'))
  put(1, ['execve("/bin/a", [], 0x1 /* 1 var */) = 0', 'chdir("one") = 0', 'clone(child_stack=NULL, flags=SIGCHLD) = 2', 'chdir("/x") = 0', 'mkdir("b", 0700) = 0'])
  put(2, ['mkdir("a", 0700) = 0', 'symlink("../.orca", "link") = 0'])
  const seen = readWatch(path.join(folder, 't'), '/h')
  fs.rmSync(folder, { recursive: true })
  assert.deepEqual([...seen.changed.keys()], ['/h/one/a', '/h/one/link', '/x/b'])
  assert.deepEqual([...seen.links], [['/h/one/link', '/h/.orca']])
  assert.deepEqual([...seen.programs], ['/bin/a'])
  assert.deepEqual([...seen.made], ['/h/one/a', '/x/b'])
  assert.equal(seen.lost, 0)
})

test('a write through a file handle or with a second name of the file is seen', () => {
  for (const line of ['utimensat(20</home/a/.claude/x>, NULL, [UTIME_NOW, UTIME_NOW], 0) = 0', 'fchmod(20</home/a/.claude/x>, 0600) = 0', 'fallocate(20</home/a/.claude/x>, 0, 0, 10) = 0', 'fremovexattr(20</home/a/.claude/x>, "user.a") = 0', 'removexattr("/home/a/.claude/x", "user.a") = 0', 'utime("/home/a/.claude/x", NULL) = 0']) {
    assert.deepEqual(places(line), ['/home/a/.claude/x'], line)
  }
  assert.deepEqual(places('link("/home/a/.claude/x", "/home/a/.ikarus/y") = 0'), ['/home/a/.claude/x', '/home/a/.ikarus/y'])
})

test('a place has every name on its way through two links, also when they are gone', () => {
  // No computer has this folder. On a Mac /home is a link itself and adds names of its own.
  const links = new Map([['/made-up-home/a/.ikarus/two', '/made-up-home/a/.ikarus/one'], ['/made-up-home/a/.ikarus/one', '/made-up-home/a/.claude']])
  assert.deepEqual(names('/made-up-home/a/.ikarus/two/x', links), ['/made-up-home/a/.ikarus/two/x', '/made-up-home/a/.ikarus/one/x', '/made-up-home/a/.claude/x'])
  assert.equal(names('/a/b', new Map([['/a', '/c'], ['/c', '/a']])).length, 2, 'links in a circle end')
})

test('a question for a name is read from the record, and other text is not', () => {
  const question = (start, name) => `sendto(17<socket:[1]>, "${start}\\1\\0\\0\\1\\0\\0\\0\\0\\0\\0${name}\\0\\0\\1\\0\\1", 32, 0, NULL, 0) = 32`
  assert.deepEqual(askedIn(question('\\3522', '\\6Second\\7example')), ['second.example'])
  assert.deepEqual(askedIn('sendmmsg(17<socket:[1]>, [{msg_hdr={msg_iov=[{iov_base="\\316r\\1\\0\\0\\1\\0\\0\\0\\0\\0\\0\\7planted\\7example\\0\\0\\1\\0\\1", iov_len=33}]}}, {msg_hdr={msg_iov=[{iov_base="\\nt\\1\\0\\0\\1\\0\\0\\0\\0\\0\\0\\vplanted-two\\0\\0\\34\\0\\1", iov_len=30}]}}], 2, 0) = 2'), ['planted.example', 'planted-two'])
  assert.deepEqual(askedIn('sendto(5<socket:[2]>, "GET / HTTP/1.1\\r\\nHost: planted.example\\r\\n\\r\\n", 41, 0, NULL, 0) = 41\nmkdir("/h/planted.example", 0700) = 0'), [])
  assert.deepEqual(places(question('ab', '\\1a')), [])
})

test('a program with a right of its own is free in its folders alone', () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'ikarus-watch-'))
  fs.writeFileSync(path.join(folder, 't.1'), ['execve("/bin/tee", [], 0x1 /* 1 var */) = 0', 'mkdir("/h/.slop/a", 0700) = 0', 'mkdir("/h/.claude/a", 0700) = 0'].join('\n'))
  const seen = readWatch(path.join(folder, 't'), '/h', { programs: /\/tee$/, folders: ['/h/.slop'] })
  fs.rmSync(folder, { recursive: true })
  assert.deepEqual([...seen.changed.keys()], ['/h/.claude/a'])
})
