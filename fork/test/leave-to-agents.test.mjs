// Writers that use another program or computer, where the guard below Node's file functions does not reach.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
/** Everything the tested file takes from other files only writes down that it was called, so no package is needed. */
const calls = (globalThis.calls = [])
globalThis.answers = {}
const standIn = (names) => `data:text/javascript,${encodeURIComponent(names.map((name) => /^[A-Z_]+$/.test(name) ? `export const ${name} = []` : `export const ${name} = function (...words) { globalThis.calls.push(['${name}', ...words]); return globalThis.answers.${name}?.(...words) }`).join('\n'))}`
registerHooks({
  resolve: (name, context, next) => {
    if (!context.parentURL?.startsWith('file:') || name.startsWith('node:') || name.startsWith('file:')) return next(name, context)
    if (name.endsWith('ikarus/leave-to-agents')) return next(pathToFileURL(path.join(tree, 'src/main/ikarus/leave-to-agents.ts')).href, context)
    if (name === '#shared/ikarus/brand') return next(pathToFileURL(path.join(tree, 'src/shared/ikarus/brand.ts')).href, context)
    const source = fs.readFileSync(fileURLToPath(context.parentURL), 'utf8')
    const list = [...source.matchAll(/import (?:\* as (\w+)|\{([^}]*)\}) from '([^']+)'/g)].find((one) => one[3] === name)
    const names = (list?.[2] ?? '').split(',').map((one) => one.trim()).filter((one) => one && !one.startsWith('type '))
    return next(list?.[1] ? 'data:text/javascript,export const object=()=>({})' : standIn(names), context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(fs.readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const load = (file) => import(pathToFileURL(path.join(tree, 'src/main', file)).href)
const names = () => calls.map(([name]) => name)
function on(platform) {
  const was = Object.getOwnPropertyDescriptor(process, 'platform')
  Object.defineProperty(process, 'platform', { value: platform })
  return () => Object.defineProperty(process, 'platform', was)
}
fs[Symbol.for('ikarus.keepSharedFiles')] = (place) => place.startsWith('/home/one/.claude')
test.beforeEach(() => { calls.length = 0; globalThis.answers = {} })

test('on a Mac the sign-in of Claude stays as it is, and the one of our own folder is written', async (t) => {
  t.after(on('darwin'))
  const store = await load('claude-accounts/runtime-auth/keychain-mutations.ts')
  Object.assign(globalThis.answers, { claudeKeychainService: () => 'service', getKeychainUser: () => 'one', claudeConfigDirSpellings: async (one) => [one], readClaudeKeychainPassword: async () => '{}', decodeKeychainPasswordText: (one) => one })
  const writers = [[store.writeActiveClaudeKeychainCredentials, '{}'], [store.deleteActiveClaudeKeychainCredentials], [store.deleteClaudeKeychainCredentials, '/home/one']]
  for (const [writer, word] of writers) {
    calls.length = 0
    await assert.rejects(writer('/home/one/.claude', word), { code: 'EROFS' })
    assert.ok(!names().includes('execSecurityCommand') && !names().includes('writeLargeKeychainPassword'), names().join())
    await writer('/home/one/.config/ikarus-desktop/claude', word)
    assert.ok(names().includes('execSecurityCommand'))
  }
})

test('the sign-in of Antigravity stays as it is', async (t) => {
  globalThis.answers.encodeAntigravityKeychainValue = () => 'x'
  globalThis.answers.runProcess = async () => ({ code: 0, stdout: "('/x', '/y')" })
  const back = on('darwin')
  const mac = await load('antigravity/credentials/native-macos-credentials.ts')
  await assert.rejects(mac.writeAntigravityMacOSCredential('{}'), { code: 'EROFS' })
  assert.ok(!names().some((name) => /^run/.test(name)), names().join())
  back()
  t.after(on('linux'))
  const linux = await load('antigravity/credentials/native-linux-credentials.ts')
  await linux.writeAntigravityLinuxCredential('{}').then(() => assert.fail('it was written'), () => {})
  assert.ok(!calls.some(([, spec]) => spec?.args?.includes('store')), JSON.stringify(calls))
})

test('no agent program is updated, by hand or by itself', async () => {
  const { runAgentCliUpdater } = await load('agent-cli-update/agent-cli-updater-process.ts')
  await assert.rejects(runAgentCliUpdater({ program: 'claude', args: [], valid: () => true, onStart: () => {} }), { code: 'EROFS' })
  assert.deepEqual(names(), [])
  globalThis.answers.getDesktopCoreOwner = () => 'main'
  const { supportsAgentCliAutoUpdate } = await load('runtime/host-runtime-capabilities.ts')
  for (const platform of ['darwin', 'linux']) assert.equal(supportsAgentCliAutoUpdate(platform), false)
})

test('on another computer everything but reading is refused', async () => {
  const remote = await load('agent-hooks/installation/remote/hook-sftp-operations.ts')
  const asked = []
  const sftp = new Proxy({}, { get: (_, name) => (...words) => (asked.push(name), words.at(-1)(null, name === 'readdir' ? [] : { mode: 0o600, isSymbolicLink: () => false, toString: () => 'x' })) })
  const reads = { readFile: ['/a'], isSymlink: ['/a'], realpath: ['/a'], hasSameOwner: ['/a', '/b'], getRemoteFileModeOrDefault: ['/a', 0o600], readdir: ['/a'], stat: ['/a'] }
  for (const [name, words] of Object.entries(reads)) await remote[name](sftp, ...words)
  assert.equal(asked.length, 8)
  const tried = []
  // A function of a later release is tried too, and it has to be refused.
  for (const name of Object.keys(remote).filter((one) => !(one in reads) && /^[^{]*\bsftp\b/.test(String(remote[one])))) {
    tried.push(name)
    asked.length = 0
    await assert.rejects(async () => remote[name](sftp, '/a', '/b'), { code: 'EROFS' }, name)
    assert.deepEqual(asked.filter((one) => !/^(l?stat|readFile|readdir|realpath)$/.test(one)), [], name)
  }
  for (const name of ['writeFile', 'rename', 'unlink', 'chmod']) assert.ok(tried.includes(name), name)
})

test('the usage of Gemini goes on with the renewed sign-in when the file is refused', async () => {
  const gemini = await load('rate-limits/providers/gemini/gemini-oauth-sources.ts')
  globalThis.answers.writeCredentialFileAtomic = async () => { throw Object.assign(new Error('x'), { code: 'EROFS' }) }
  assert.equal(await gemini.saveGeminiCredentials({}, 'x'), null)
  globalThis.answers.writeCredentialFileAtomic = async () => { throw Object.assign(new Error('x'), { code: 'ENOSPC' }) }
  await assert.rejects(gemini.saveGeminiCredentials({}, 'x'), { code: 'ENOSPC' })
})

test('on a Mac the command of Orca is not taken over', async () => {
  const { CliCommandInspection } = await load('cli/installation/cli-command-inspection.ts')
  globalThis.answers.isPathInsideOrEqual = () => false
  const look = new CliCommandInspection({ platform: 'darwin', isPackaged: false, userDataPath: '/x' }, {})
  const launcher = (app) => `/Applications/${app}.app/Contents/Resources/bin/orca`
  assert.equal(look.isManagedSymlinkTarget(launcher('Orca'), launcher('Ikarus')), false)
  assert.equal(look.isManagedSymlinkTarget(launcher('Ikarus'), launcher('Ikarus')), true)
})

test('no other file writes a key store or a file on another computer', () => {
  const main = path.join(tree, 'src/main')
  const found = (pattern) => fs.readdirSync(main, { recursive: true })
    .filter((name) => /\.ts$/.test(name) && !/\.test\.|fixture|test-support|test-harness/.test(name))
    .filter((name) => pattern.test(fs.readFileSync(path.join(main, name), 'utf8')))
  const ours = (name) => fs.readFileSync(path.join(main, name), 'utf8').includes('ikarus/leave-to-agents')
  // The large password is written for the file of Claude alone, and that one has our change.
  const stores = found(/(add|delete|set)-(generic|internet)-password|SecItem(Add|Update|Delete)|['"]secret-tool['"][^]*\[\s*'(store|clear)'/)
  assert.ok(stores.length >= 4, stores.join())
  assert.deepEqual(stores.filter((name) => !ours(name)), ['macos-keychain/write-large-password.ts'])
  assert.deepEqual(found(/write-large-password'/), ['claude-accounts/runtime-auth/keychain-mutations.ts'])
  // The two others bring files that the user drops on a terminal.
  const remote = found(/sftp\??\.(writeFile|appendFile|createWriteStream|rename|unlink|rmdir|mkdir|chmod|symlink|ext_openssh_\w+)\(/)
  assert.deepEqual(remote.filter((name) => !ours(name)).sort(), ['ssh/file-transfer/sftp/sftp-file-upload.ts', 'ssh/file-transfer/sftp/sftp-upload.ts'])
})
