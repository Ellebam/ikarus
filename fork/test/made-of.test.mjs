// The built app names what it was made of: IKARUS_TREE=<folder from fork/fetch.sh> node --test fork/test/made-of.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire, registerHooks, stripTypeScriptTypes } from 'node:module'
import { dirname, join } from 'node:path'
import test from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const url = (path) => pathToFileURL(join(tree, path)).href
const source = JSON.parse(readFileSync(join(tree, 'src/shared/ikarus/source.json'), 'utf8'))

const ABOUT = 'src/main/ikarus/about-panel.ts'
const WORDS = `data:text/javascript,${encodeURIComponent('export const translateMain = (key, text, values = {}) => text.replace(/\\{\\{(\\w+)\\}\\}/g, (_, name) => values[name])')}`
registerHooks({
  resolve: (name, context, next) => {
    if (name.endsWith('/main-i18n')) return { url: WORDS, shortCircuit: true }
    // Only for our window. The packer reads the same file with require.
    if (context.parentURL?.endsWith('.ts') && name.endsWith('/source.json')) return { url: `${url('src/shared/ikarus/source.json')}?as=module`, shortCircuit: true }
    return next(context.parentURL?.endsWith('.ts') && name.startsWith('.') && !/\.\w+$/.test(name) ? `${name}.ts` : name, context)
  },
  load: (at, context, next) => {
    if (at.endsWith('.ts')) return { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(at), 'utf8'), { mode: 'transform' }) }
    if (at.endsWith('/source.json?as=module')) return { format: 'module', shortCircuit: true, source: `export default ${readFileSync(new URL(at), 'utf8')}` }
    return next(at, context)
  }
})

test('the values in the build are whole and belong to the release that fork/brand.json names', () => {
  const { base } = JSON.parse(readFileSync(join(fork, 'brand.json'), 'utf8'))
  assert.equal(source.release, base.tag)
  assert.equal(source.releaseCommit, base.commit)
  for (const key of ['releaseCommit', 'tree', 'commit', 'changes']) assert.match(source[key], /^[0-9a-f]{40}$/, key)
  assert.ok(Array.isArray(source.open))
  assert.notEqual(source.commit, source.releaseCommit)
})

test('the skills of Orca are asked for at a commit that its makers have', async () => {
  const { resolveBuildSourceCommit } = await import(url('config/scripts/build-identity/build-source-commit.mjs'))
  assert.equal(resolveBuildSourceCommit(), source.releaseCommit)
})

test('the window About names all four values beside what it said before', async () => {
  const { createAboutPanelOptions } = await import(url(ABOUT))
  const panel = createAboutPanelOptions({ appName: 'Ikarus', appVersion: '1.2.3', platform: 'darwin', gpuFallbackActive: false, gpuFeatureStatus: { gpu_compositing: 'enabled' } })
  assert.equal(panel.applicationVersion, '1.2.3')
  assert.match(panel.credits, /^GPU acceleration: Enabled\n/)
  for (const value of [source.release, source.tree, source.commit, source.changes]) assert.ok(panel.credits.includes(value.slice(0, 12)), value)
  assert.equal(/open files/.test(panel.credits), source.open.length > 0)
})

test('the app asks our window About, and not the one of the release', () => {
  const text = readFileSync(join(tree, 'src/main/startup/gpu-recovery/gpu-lifecycle.ts'), 'utf8')
  assert.match(text, /^import \{ createAboutPanelOptions as createGpuAccelerationAboutPanelOptions \} from '\.\.\/\.\.\/ikarus\/about-panel'$/m)
  assert.doesNotMatch(text, /from '\.\.\/\.\.\/menu\/gpu-acceleration-about-panel'/)
})

test('the packed app gets the file with the values and our commit, whatever GitHub or a person sets', () => {
  const config = readFileSync(join(tree, 'config/electron-builder.config.cjs'), 'utf8')
  assert.doesNotMatch(config, /ORCA_BUILD_COMMIT|GITHUB_SHA/)
  const near = createRequire(join(tree, 'config/electron-builder.config.cjs'))
  const line = config.split('\n').find((one) => one.trim().startsWith('let commit = '))
  assert.equal(new Function('require', `${line}; return commit`)(near), source.commit)
  const copied = []
  const copy = config.split('\n').find((one) => one.includes('ikarus-source.json'))
  const pretend = Object.assign((name) => (name === 'node:fs' ? { copyFileSync: (...args) => copied.push(args) } : near(name)), { resolve: near.resolve })
  new Function('require', 'resourcesDir', copy)(pretend, '/resources')
  assert.deepEqual(copied, [[join(tree, 'src/shared/ikarus/source.json'), '/resources/ikarus-source.json']])
})

test('the server says what it was made of when it is ready, and its answer for programs stays as it was', async () => {
  const { ServeReadinessPublisher } = await import(url('src/main/server/serve-readiness.ts'))
  const said = []
  const written = []
  const say = console.error
  console.error = (text) => said.push(text)
  try {
    await new ServeReadinessPublisher(async (text) => written.push(text)).publish({ runtimeId: 'r', pairing: {} }, { mode: 'json' })
  } finally {
    console.error = say
  }
  assert.equal(JSON.parse(written.join('')).type, 'orca_server_ready')
  for (const value of [source.release, source.tree, source.commit, source.changes]) assert.ok(said.join('\n').includes(value.slice(0, 12)), value)
})
