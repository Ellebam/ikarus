// What the app says about its own removal. It may never name a command or a folder of Orca.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
registerHooks({
  resolve: (name, context, next) => (name.includes('windows-registered-install-directories') ? { url: 'data:text/javascript,export const windowsRegisteredInstallDirectories = () => []', shortCircuit: true } : next(name, context)),
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(fs.readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const { resolveOrcaInstallIdentity } = await import(pathToFileURL(path.join(tree, 'src/main/uninstall/orca-install-identity.ts')).href)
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
