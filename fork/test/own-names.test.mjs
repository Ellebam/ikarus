import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { chmodSync, existsSync, linkSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs'
import disk from 'node:fs/promises'
import { registerHooks, stripTypeScriptTypes, syncBuiltinESMExports } from 'node:module'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test, { after } from 'node:test'
import { pathToFileURL } from 'node:url'

// Orca has tests for these places, but they look for its own names. app-tests/wanted.json lists them and names this file as the guard of ours.
const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const brand = JSON.parse(readFileSync(new URL('../brand.json', import.meta.url), 'utf8'))
const SERVICE = `${brand.linkWord}-serve.service`
// Only the answer of systemd is read with it, and its form is checked by the tests of Orca.
const ZOD = 'const any = () => ({ safeParse: (data) => ({ success: true, data }) })\nexport const z = { object: any, literal: any, array: any, string: any }'
/** The packages of Orca and the texts of its window are not here. In their place stands a function that gives back the text, and nothing can start a program. */
const stand = (parent, name) => {
  const names = [...readFileSync(new URL(parent), 'utf8').matchAll(new RegExp(`import \\{([^}]*)\\} from '${name}'`, 'g'))].flatMap(([, list]) => list.split(','))
  return names.map((word) => word.trim().split(' as ')[0]).filter((word) => word && !word.startsWith('type ')).map((word) => `export const ${word} = (key, text) => text`).join('\n')
}
/** An installed app on a computer whose package manager can be trusted. */
const INSTALLED = {
  './linux-package-install-command': 'export const hasTrustedPackageManagerFor = async () => true',
  '#shared/app-lifecycle/app-environment': 'export const hasAppEnvironment = () => true, getAppEnvironment = () => ({ isPackaged: () => true })'
}
const isFile = (file) => statSync(file, { throwIfNoEntry: false })?.isFile()
registerHooks({
  resolve: (name, context, next) => {
    if (!context.parentURL?.startsWith(pathToFileURL(path.join(tree, 'src')).href)) return next(name, context)
    if (name.startsWith('node:')) return next(name, context)
    if (context.parentURL.endsWith('/linux-update-package-type.ts') && INSTALLED[name]) return next(`data:text/javascript,${encodeURIComponent(INSTALLED[name])}`, context)
    if (name.endsWith('/main-i18n') || !/^(#shared\/|\.)/.test(name)) return next(`data:text/javascript,${encodeURIComponent(name === 'zod' ? ZOD : stand(context.parentURL, name))}`, context)
    const base = name.startsWith('.') ? path.resolve(path.dirname(new URL(context.parentURL).pathname), name) : path.join(tree, 'src/shared', name.slice('#shared/'.length))
    return next(pathToFileURL([base, `${base}.ts`, path.join(base, 'index.ts')].find(isFile) ?? base).href, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const load = (file) => import(pathToFileURL(path.join(tree, file)).href)
const made = []
after(() => made.forEach((folder) => rmSync(folder, { recursive: true })))
const room = () => {
  made.push(mkdtempSync(path.join(tmpdir(), 'ikarus-own-names-')))
  return made.at(-1)
}
const read = (file) => readFileSync(file, 'utf8')
/** A systemd that says where its service files lie and notes each call. */
const systemd = (folder, calls = []) => async (program, args) => {
  calls.push([program, ...args].join(' '))
  return { code: 0, out: program === 'busctl' ? JSON.stringify({ type: 'as', data: [`${folder}.control`, folder] }) : 'yes' }
}

test('the company settings of a Mac are those made for Ikarus, first for the computer and then for the person', async () => {
  const { getMacOsManagedPreferencesPaths: paths } = await load('src/main/orca-profiles/managed-policy/managed-policy-paths.ts')
  const own = `/Library/Managed Preferences/${brand.id}.plist`
  assert.deepEqual(paths('alice'), [own, `/Library/Managed Preferences/alice/${brand.id}.plist`])
  for (const name of [undefined, ' ', '..', '../etc', 'a\\b']) assert.deepEqual(paths(name), [own], String(name))
})

async function service() {
  const root = room()
  const units = path.join(root, 'home/.config/systemd/user')
  const command = path.join(root, 'ikarus')
  mkdirSync(units, { recursive: true })
  writeFileSync(command, '#!/bin/sh\n', { mode: 0o755 })
  writeFileSync(path.join(units, 'orca-serve.service'), 'of Orca')
  const calls = []
  const { getPlatformUserDataPath } = await load('src/cli/runtime/profile/metadata.ts')
  const HOME = path.join(root, 'home')
  const env = { PATH: '/usr/bin', HOME, ORCA_USER_DATA_PATH: getPlatformUserDataPath('linux', HOME) }
  const { installServeService } = await load('src/cli/server/serve-service.ts')
  const install = (more) => installServeService({ command, dryRun: false, ...more }, { platform: 'linux', env, homeDir: HOME, uid: 1000, run: systemd(units, calls) })
  // Each refusal says why and starts nothing again.
  const refused = async (why) => {
    calls.length = 0
    await assert.rejects(install(), { code: 'service_unit_customized' }, why)
    assert.ok(!calls.some((call) => call.includes('restart')), why)
  }
  return { root, units, unit: path.join(units, SERVICE), install, refused, calls }
}

test('the server installs its own service file, writes over it again and leaves the one of Orca', async () => {
  const { units, unit, install, calls } = await service()
  await install()
  const first = read(unit)
  assert.match(first, new RegExp(`^# Managed by ${brand.name} \\(${SERVICE}\\) sha256=[0-9a-f]{64}\n`))
  for (const line of [`Description=${brand.name} server`, `Slice=${brand.linkWord}.slice`, 'OOMPolicy=continue']) assert.ok(first.split('\n').includes(line), line)
  assert.ok(calls.some((call) => call.includes('restart') && call.includes(SERVICE)))
  assert.ok(!calls.some((call) => call.includes('orca-serve')))
  await install({ port: '7001' })
  assert.match(read(unit), /--port 7001/)
  assert.deepEqual(readdirSync(units).sort(), [SERVICE, 'orca-serve.service'].sort())
  assert.equal(read(path.join(units, 'orca-serve.service')), 'of Orca')
})

test('a service file that a person changed stays, until that person says --force', async () => {
  const { unit, install, refused } = await service()
  await install()
  const own = read(unit)
  const body = own.slice(own.indexOf('\n') + 1)
  const edits = {
    'a new line': own.replace('Restart=on-failure\n', 'Environment=A=1\nRestart=on-failure\n'),
    'another program': own.replace('ExecStart=', 'ExecStart=-'),
    'another profile': own.replace(/ORCA_USER_DATA_PATH=\S+/, 'ORCA_USER_DATA_PATH=/srv/other'),
    'no first line': body.replace('ExecStart=', 'ExecStart=-'),
    'a file of somebody else': '[Service]\nExecStart=/opt/other\n'
  }
  for (const [why, text] of Object.entries(edits)) {
    assert.notEqual(text, own, why)
    writeFileSync(unit, text)
    await refused(why)
    assert.equal(read(unit), text, why)
  }
  await install({ force: true })
  assert.equal(read(unit), own)
})

test('a link in place of the service file is never followed, and a second name of the file keeps its text', async () => {
  const { root, unit, install, refused } = await service()
  await install()
  const own = read(unit)
  const target = path.join(root, 'target.service')
  for (const text of [own, null]) {
    rmSync(unit)
    if (text) writeFileSync(target, text)
    else rmSync(target)
    symlinkSync(target, unit)
    await refused(text ? 'a link' : 'a link to nothing')
    assert.ok(lstatSync(unit).isSymbolicLink())
    await install({ force: true, port: '7001' })
    assert.ok(lstatSync(unit).isFile())
    assert.equal(existsSync(target) ? read(target) : null, text)
  }
  const second = path.join(root, 'second.service')
  const before = read(unit)
  linkSync(unit, second)
  chmodSync(unit, 0o640)
  await install({ port: '7002' })
  assert.equal(read(second), before)
  assert.match(read(unit), /--port 7002/)
  assert.equal(lstatSync(unit).mode & 0o777, 0o640)
})

test('a service file whose rights change during the work is not replaced', async () => {
  const { units, unit, install } = await service()
  await install()
  const { readExistingSystemdUnit, writeSystemdUnitSafely } = await load('src/cli/runtime/serve/supervision/serve-systemd-unit-file.ts')
  const own = read(unit)
  chmodSync(unit, 0o644)
  const seen = readExistingSystemdUnit(unit)
  chmodSync(unit, 0o600)
  assert.throws(() => writeSystemdUnitSafely(unit, `${own}# new\n`, seen, false), { code: 'service_unit_customized' })
  assert.equal(read(unit), own)
  assert.equal(lstatSync(unit).mode & 0o777, 0o600)
  assert.equal(readdirSync(units).length, 2)
})

test('taking Ikarus away removes only its own services, and none when their folder changed since the plan', async () => {
  const root = room()
  const home = path.join(root, 'home')
  const folders = [path.join(root, 'manager/systemd/user'), path.join(home, '.config/systemd/user')]
  const second = SERVICE.replace('.service', '-deadbeef.service')
  const foreign = ['orca-serve.service', 'orca-serve-deadbeef.service', 'other.service', `x${SERVICE}`]
  for (const folder of folders) {
    mkdirSync(folder, { recursive: true })
    for (const name of [SERVICE, second, ...foreign]) writeFileSync(path.join(folder, name), '[Unit]\n')
  }
  const { runBackgroundService, serviceEntry } = await load('src/main/uninstall/orca-uninstall-background-processes.ts')
  const calls = []
  const host = (run) => ({ platform: 'linux', homeDir: home, uid: 1000, runServiceManager: run })
  const planned = await serviceEntry(host(systemd(folders[0])))
  assert.equal(planned.unitDirectory, folders[0])

  const changed = await runBackgroundService({ backgroundService: planned }, host(systemd(folders[1], calls)))
  assert.equal(changed.state, 'error')
  assert.ok(!calls.some((call) => call.includes('disable')))
  for (const folder of folders) assert.equal(readdirSync(folder).length, 6)

  const removed = await runBackgroundService({ backgroundService: planned }, host(systemd(folders[0], calls)))
  assert.equal(removed.state, 'removed')
  assert.deepEqual(readdirSync(folders[0]).sort(), [...foreign].sort())
  assert.equal(readdirSync(folders[1]).length, 6)
  assert.deepEqual(calls.filter((call) => call.includes('disable')).map((call) => call.split(' ').at(-1)).sort(), [SERVICE, second].sort())
})

test('the keys of the invisible screen lie in a folder of Ikarus', async () => {
  const { createVirtualDisplayAuthFile } = await load('src/main/startup/linux-display/xvfb-xauthority.ts')
  const run = room()
  const key = createVirtualDisplayAuthFile(99, { XDG_RUNTIME_DIR: run })
  assert.equal(path.dirname(key), path.join(run, `${brand.linkWord}-xvfb`))
  assert.equal(lstatSync(path.dirname(key)).mode & 0o777, 0o700)
  assert.equal(lstatSync(key).mode & 0o777, 0o600)
})

test('an old key goes only when nobody uses it any more, and never one of Orca', { skip: process.platform !== 'linux' }, async () => {
  const { createVirtualDisplayAuthFile, removeAbandonedVirtualDisplayAuthFiles } = await load('src/main/startup/linux-display/xvfb-xauthority.ts')
  const { processNamespaceToken, xauthFileName } = await load('src/main/startup/linux-display/abandoned-xauth-files.ts')
  const env = { XDG_RUNTIME_DIR: room() }
  const { pid } = spawnSync(process.execPath, ['-e', ''])
  const key = (app, token) => {
    const file = path.join(env.XDG_RUNTIME_DIR, `${app}-xvfb`, xauthFileName(99, token, pid))
    mkdirSync(path.dirname(file), { recursive: true, mode: 0o700 })
    writeFileSync(file, 'key', { mode: 0o600 })
    return file
  }
  const live = createVirtualDisplayAuthFile(99, env)
  const [old, used, elsewhere, orca] = [key(brand.linkWord, processNamespaceToken()), key(brand.linkWord, processNamespaceToken()), key(brand.linkWord, '0123456789ab'), key('orca', processNamespaceToken())]
  const holder = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)', '--', '-auth', used], { stdio: 'ignore' })
  const ended = new Promise((done) => holder.once('exit', done))
  try {
    await removeAbandonedVirtualDisplayAuthFiles(live, env)
    assert.deepEqual([old, used, elsewhere, orca, live].map(existsSync), [false, true, true, true, true])
  } finally {
    holder.kill('SIGKILL')
    await ended
  }
  await removeAbandonedVirtualDisplayAuthFiles(live, env)
  assert.deepEqual([used, elsewhere, orca, live].map(existsSync), [false, true, true, true])
})

test('an installed package of Ikarus is known by its own list of files, not by the one of Orca', async (t) => {
  const { platform, resourcesPath } = process
  const folder = room()
  writeFileSync(path.join(folder, 'package-type'), 'deb')
  const asked = []
  const own = `/var/lib/dpkg/info/${brand.innerName}.list`
  t.mock.method(disk, 'access', async (file) => {
    asked.push(file)
    if (file !== own) throw Object.assign(new Error('not there'), { code: 'ENOENT' })
  })
  syncBuiltinESMExports()
  Object.defineProperty(process, 'platform', { value: 'linux' })
  Object.defineProperty(process, 'resourcesPath', { value: folder, configurable: true })
  try {
    const { isRepackagedLinuxInstall } = await load('src/main/updater/linux-package/linux-update-package-type.ts')
    assert.equal(await isRepackagedLinuxInstall(), false)
    assert.deepEqual(asked, [own])
  } finally {
    Object.defineProperty(process, 'platform', { value: platform })
    Object.defineProperty(process, 'resourcesPath', { value: resourcesPath, configurable: true })
    t.mock.restoreAll()
    syncBuiltinESMExports()
  }
})
