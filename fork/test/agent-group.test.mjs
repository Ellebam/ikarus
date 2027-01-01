import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'

// The window asks for this group. The server does not, so the container test never sees it.
const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const folder = path.join(tree, 'src/main/daemon/process-scopes')
/** Gives each name that a file takes from elsewhere an empty function, so the test needs no installed packages. */
const empty = (parent, name) => {
  const [, names] = new RegExp(`\\{([^}]*)\\} from '${name.replace(/[.*+?^$/]/g, '\\$&')}'`).exec(readFileSync(new URL(parent), 'utf8'))
  const words = names.split(',').map((word) => word.trim().split(' as ')[0]).filter((word) => word && !word.startsWith('type '))
  return `data:text/javascript,${encodeURIComponent(words.map((word) => `export const ${word} = ${/^[A-Z_]+$/.test(word) ? "'orca-daemon-'" : '() => undefined'}`).join('\n'))}`
}
registerHooks({
  resolve: (name, context, next) => {
    if (!context.parentURL?.startsWith(pathToFileURL(folder).href) || name.startsWith('node:')) return next(name, context)
    return next(/^\.\/terminal-(scopes|memory-limits)$/.test(name) ? `${name}.ts` : empty(context.parentURL, name), context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts')
      ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
      : next(url, context)
})
const { resolveAppProviderOwnerScope } = await import(pathToFileURL(path.join(folder, 'app-provider-owner-scope.ts')).href)

test('the agents of the window lie below the group of Ikarus, and the terminals are looked for there', async () => {
  const asked = []
  const scope = await resolveAppProviderOwnerScope({
    platform: 'linux', uid: 1000, env: { PATH: '/usr/bin' }, canonicalRuntimeDir: '/run/user/1000', allowPrivateSocket: true,
    readDaemonScopeUnit: async () => 'orca-daemon-1.scope',
    sliceExists: async (place) => asked.push(place),
    pathExists: async () => true,
    findExecutable: async (name) => `/usr/bin/${name}`,
    supportsNoExpandEnvironment: async () => true,
    resolveManagerRuntimeDir: async () => '/run/user/1000',
    runScopeProbe: async () => ({ code: 0, timedOut: false })
  })
  assert.equal(scope.slice, 'ikarus-agents.slice')
  assert.deepEqual(asked, ['/sys/fs/cgroup/user.slice/user-1000.slice/user@1000.service/ikarus.slice/ikarus-ptys_orca_daemon_1.slice'])
})
