// The fence around the build for the Mac: node --test fork/test/shut.test.mjs
// A closed call ends with EPERM on this computer, so the test needs no way out itself.
import assert from 'node:assert/strict'
import { execFile, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const mac = join(dirname(dirname(fileURLToPath(import.meta.url))), 'mac')
const fence = readFileSync(join(mac, 'shut.sb'), 'utf8')
const calls = `
const net = require('net'), dns = require('dns').promises, dgram = require('dgram')
const tcp = (to) => new Promise((done) => { const s = net.connect(to); s.setTimeout(3000, () => { s.destroy(); done('no answer') }); s.on('connect', () => { s.destroy(); done('open') }); s.on('error', (e) => done(e.code)) })
const wait = (at) => new Promise((done, bad) => { const s = net.createServer(); s.on('error', bad); s.listen(at, () => done(s)) })
const main = async () => {
  const near = await wait({ host: '127.0.0.1', port: 0 }).then(() => 'open', (e) => e.code), socket = await wait(process.argv[1])
  const said = {
    address: await tcp({ host: '192.0.2.1', port: 443 }), six: await tcp({ host: '2001:db8::1', port: 443 }),
    udp: await new Promise((done) => { const u = dgram.createSocket('udp4'); u.on('error', (e) => done(e.code)); u.send('x', 53, '192.0.2.1', (e) => { done(e ? e.code : 'open'); u.close() }) }),
    name: await dns.lookup('example.com').then(() => 'open', (e) => e.code),
    near, local: await tcp({ host: '127.0.0.1', port: Number(process.argv[2]) }), socket: await tcp({ path: process.argv[1] })
  }
  console.log(JSON.stringify(said)); process.exit(0)
}
main()`
const fresh = () => {
  const folder = realpathSync(mkdtempSync(join(tmpdir(), 'ik-')))
  after(() => rmSync(folder, { recursive: true }))
  return folder
}
function inside(rules) {
  const folder = fresh()
  writeFileSync(join(folder, 'rules'), rules)
  const { stdout, stderr } = spawnSync('/usr/bin/sandbox-exec', ['-D', `own=${folder}`, '-f', join(folder, 'rules'), process.execPath, '-e', calls, join(folder, 's'), String(near.address().port)], { encoding: 'utf8' })
  assert.ok(stdout, stderr)
  return JSON.parse(stdout)
}
// It listens outside of the fence, as any other program of this Mac.
const near = createServer((c) => c.end())
await new Promise((done) => near.listen(0, '127.0.0.1', done))
after(() => near.close())
const onMac = { skip: process.platform !== 'darwin' && 'only a Mac has this fence' }

test('no call leaves the computer or reaches its local network, and the programs of the build still talk to each other', onMac, () => {
  assert.deepEqual(inside(fence), { address: 'EPERM', six: 'EPERM', udp: 'EPERM', name: 'ENOTFOUND', near: 'EPERM', local: 'EPERM', socket: 'open' })
})
test('a rule that is too wide is found', onMac, () => {
  // This one also fits a call to outside, because that has no address of its own yet.
  assert.notEqual(inside(`${fence}\n(allow network* (local ip "localhost:*"))\n`).address, 'EPERM')
})
test('a program reaches only the socket files of its own build', onMac, async () => {
  const [own, other] = [fresh(), fresh()]
  // The name that a check of the release takes for itself, and one that only looks like it.
  const [check, like] = ['oth-', 'noth-'].map((name) => mkdtempSync(`/private/tmp/${name}`))
  after(() => [check, like].forEach((path) => rmSync(path, { recursive: true })))
  const servers = await Promise.all([own, other, check, like].map((path) => join(path, 's')).map((path) => new Promise((done) => { const s = createServer((c) => c.end()); s.listen(path, () => done(s)) })))
  after(() => servers.forEach((s) => s.close()))
  const shut = (...words) => new Promise((done) => execFile('/usr/bin/sandbox-exec', ['-D', `own=${own}`, '-f', join(mac, 'shut.sb'), ...words], (_, out) => done(out.trim())))
  const call = (path) => shut(process.execPath, '-e', "const s = require('net').connect(process.argv[1]); s.on('connect', () => { console.log('open'); process.exit() }); s.on('error', (e) => { console.log(e.code); process.exit() })", path)
  assert.equal(await call(join(own, 's')), 'open')
  assert.equal(await call(join(other, 's')), 'EPERM')
  assert.deepEqual([await call(join(check, 's')), await call(join(like, 's'))], ['open', 'EPERM'])
  await shut('/bin/ln', '-s', join(other, 's'), join(own, 'soft'))
  assert.equal(await call(join(own, 'soft')), 'EPERM')
  for (const into of [own, check]) {
    await shut('/bin/ln', join(other, 's'), join(into, 'hard'))
    await shut('/bin/mv', join(other, 's'), join(into, 'moved'))
    assert.deepEqual([existsSync(join(into, 'hard')), existsSync(join(into, 'moved'))], [false, false])
  }
})
test('no service of the Mac calls out for a program in the fence', onMac, () => {
  const folder = fresh()
  // Says for each name whether the Mac hands out a way to the service.
  writeFileSync(join(folder, 'ask.c'), `#include <servers/bootstrap.h>
#include <mach/mach.h>
#include <stdio.h>
int main(int n, char **names) { for (int i = 1; i < n; i++) { mach_port_t to; puts(bootstrap_look_up(bootstrap_port, names[i], &to) ? "closed" : "open"); } }`)
  const made = spawnSync('/usr/bin/clang', ['-Wno-deprecated-declarations', '-o', join(folder, 'ask'), join(folder, 'ask.c')], { encoding: 'utf8' })
  assert.equal(made.status, 0, made.stderr)
  // The first loads files for others, the second starts programs, the third asks the makers of a certificate, and the last one knows the names of the users.
  const services = ['com.apple.nsurlsessiond', 'com.apple.coreservices.launchservicesd', 'com.apple.trustd.agent', 'com.apple.system.opendirectoryd.libinfo']
  const ask = (...front) => spawnSync(front[0] ?? join(folder, 'ask'), [...front.slice(1), ...(front.length ? [join(folder, 'ask')] : []), ...services], { encoding: 'utf8' }).stdout.trim().split('\n')
  assert.deepEqual(ask(), ['open', 'open', 'open', 'open'], 'without the fence all four answer')
  assert.deepEqual(ask('/usr/bin/sandbox-exec', '-D', `own=${folder}`, '-f', join(mac, 'shut.sb')), ['closed', 'closed', 'closed', 'closed'])
})
test('no program in the fence takes hold of one outside', onMac, () => {
  const folder = fresh()
  // Asks only for the name of the other one. The same rule holds the whole control, and for that the Mac could ask the person at the screen.
  writeFileSync(join(folder, 'hold.c'), `#include <mach/mach.h>
#include <stdio.h>
#include <stdlib.h>
int main(int n, char **words) { mach_port_t to; puts(task_name_for_pid(mach_task_self(), atoi(words[1]), &to) ? "closed" : "open"); }`)
  const made = spawnSync('/usr/bin/clang', ['-o', join(folder, 'hold'), join(folder, 'hold.c')], { encoding: 'utf8' })
  assert.equal(made.status, 0, made.stderr)
  const hold = (...front) => spawnSync([...front, join(folder, 'hold')][0], [...front.slice(1), ...(front.length ? [join(folder, 'hold')] : []), String(process.pid)], { encoding: 'utf8' }).stdout.trim()
  assert.equal(hold(), 'open')
  assert.equal(hold('/usr/bin/sandbox-exec', '-D', `own=${folder}`, '-f', join(mac, 'shut.sb')), 'closed')
})
test('no program gets another one started outside the fence', onMac, async () => {
  const folder = fresh()
  const app = join(folder, 'A.app/Contents')
  mkdirSync(join(app, 'MacOS'), { recursive: true })
  // An app without a window. It leaves a file where it stands.
  writeFileSync(join(app, 'MacOS/A'), `#!/bin/sh\ntouch '${folder}/started'\n`, { mode: 0o755 })
  writeFileSync(join(app, 'Info.plist'), '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>ikarus.fence.try</string><key>CFBundleExecutable</key><string>A</string><key>CFBundlePackageType</key><string>APPL</string><key>LSBackgroundOnly</key><true/></dict></plist>')
  const open = async (rules) => {
    writeFileSync(join(folder, 'rules'), rules)
    const { status } = spawnSync('/usr/bin/sandbox-exec', ['-D', `own=${folder}`, '-f', join(folder, 'rules'), '/usr/bin/open', '-g', join(folder, 'A.app')])
    // A busy Mac takes seconds to start it. A refused call starts nothing later, so it gets a short look only.
    for (let turn = 0; turn < (status === 0 ? 300 : 20) && !existsSync(join(folder, 'started')); turn += 1) await new Promise((done) => setTimeout(done, 100))
    return { refused: status !== 0, started: existsSync(join(folder, 'started')) }
  }
  assert.deepEqual(await open(fence), { refused: true, started: false })
  // Two rules hold it, the one for a start and the one for all services.
  assert.deepEqual(await open(fence.replace('(deny lsopen)\n', '').replace('(deny mach-lookup)\n', '')), { refused: false, started: true }, 'without the rules it starts, so they are what holds it')
})
