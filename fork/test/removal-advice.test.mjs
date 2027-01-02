// What the app says about its own removal. It may never name a command or a folder of Orca.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test, { after } from 'node:test'
import { pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
// Orca names its files without their ending, and #shared for one of its folders.
const source = (name, context) => {
  if (!context.parentURL?.endsWith('.ts') || !/^(\.|#shared\/)/.test(name)) return name
  const url = name.startsWith('#') ? pathToFileURL(path.join(tree, 'src/shared', name.slice(8))).href : new URL(name, context.parentURL).href
  return url.endsWith('.ts') ? url : `${url}.ts`
}
// The release may stand there without its packages, as in the workflow. Nothing here may start a program.
const standIns = {
  'windows-registered-install-directories': 'export const windowsRegisteredInstallDirectories = () => []',
  '@orca/process-host': "const no = () => { throw new Error('this test starts no program') }; export { no as runProcess, no as windowsSystem32Binary, no as windowsPowerShellPath, no as parseWindowsCmdShim }"
}
registerHooks({
  resolve: (name, context, next) => {
    const standIn = Object.keys(standIns).find((one) => name.includes(one))
    return standIn ? { url: `data:text/javascript,${encodeURIComponent(standIns[standIn])}`, shortCircuit: true } : next(source(name, context), context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(fs.readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const { resolveOrcaInstallIdentity } = await import(pathToFileURL(path.join(tree, 'src/main/uninstall/orca-install-identity.ts')).href)
const { CliCommandInspection } = await import(pathToFileURL(path.join(tree, 'src/main/cli/installation/cli-command-inspection.ts')).href)
/** A computer on which Orca is there in every way it can be installed. */
const ask = (more) => resolveOrcaInstallIdentity({ isPackaged: true, homeDir: '/home/one', env: {}, linuxPackageType: null, exists: async (place) => /orca/i.test(place) && !/ikarus/i.test(place), readText: async () => '<string>com.stablyai.orca</string>', listDir: async () => ['Orca.app', 'Ikarus.app'], ...more })

test('on a Mac the app names no command, also when Orca came with Homebrew', async () => {
  const said = await ask({ platform: 'darwin', exePath: '/Applications/Ikarus.app/Contents/MacOS/Ikarus' })
  assert.deepEqual(said, { installKind: 'mac-app', appPath: '/Applications/Ikarus.app', removeAppCommand: null, otherOrcaBuildName: null })
})

test('on Linux the command removes the package of Ikarus', async () => {
  for (const [kind, command] of [['deb', 'sudo apt remove ikarus-desktop'], ['rpm', 'sudo dnf remove ikarus-desktop']]) {
    assert.equal((await ask({ platform: 'linux', exePath: '/opt/Ikarus/orca-ide', linuxPackageType: kind })).removeAppCommand, command)
  }
})

test('a package of Orca is not taken for another Ikarus', async () => {
  assert.equal((await ask({ platform: 'linux', exePath: '/home/one/Ikarus.AppImage', env: { APPIMAGE: '/home/one/Ikarus.AppImage' } })).otherOrcaBuildName, null)
})

// The app takes a command away only when it holds it for its own, which it calls installed or stale.
test('the command of a package of Orca is not the command of Ikarus', async () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'ikarus-command-'))
  after(() => fs.rmSync(folder, { recursive: true }))
  const environment = { platform: 'linux', isPackaged: true, commandName: 'orca-ide', userDataPath: '/home/one/.config/ikarus-desktop' }
  const inspection = new CliCommandInspection(environment, { ownsExtractedLauncher: () => false })
  const state = async (target) => {
    const link = path.join(folder, 'orca-ide')
    fs.rmSync(link, { force: true })
    fs.symlinkSync(target, link)
    return (await inspection.inspectSymlink(link, '/home/one/Ikarus/resources/bin/orca-ide')).state
  }
  for (const app of ['/opt/Orca', '/opt/orca-ide', '/opt/orca']) assert.equal(await state(`${app}/resources/bin/orca-ide`), 'conflict', app)
  assert.equal(await state('/opt/Ikarus/resources/bin/orca-ide'), 'stale')
})
