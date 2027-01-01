// Text in front of every program of the app and the server, workers included, so no writer runs before it.
const { readFileSync } = require('node:fs')
const { join } = require('node:path')
const { transformSync } = require('esbuild')

const own = join(__dirname, '../../../src/shared/ikarus')
const code = (name) => readFileSync(join(own, name), 'utf8').replace(/^import type .*$/gm, '').replace(/^export /gm, '')

// Short, because Orca's build holds its small workers to a size.
const short = (text) => transformSync(text, { loader: 'ts', minify: true, target: 'node24', charset: 'ascii', legalComments: 'none' }).code
const made = {}

/** With the engine only where a program uses it, because Orca's build allows its name in no other one. */
exports.sharedFilesBanner = (engine = false) => (made[engine] ??= short(`;(() => {
${code('calls.ts')}
${code('keep-calls-home.ts')}
  keepCallsHome(OFF, { require, scope: globalThis, ours: OURS, electron: ${engine ? "require('electron')" : 'undefined'} })
${code('brand.ts')}
${code('keep-shared-files.ts')}
  const fs = require('node:fs')
  const sets = [fs]
  if (process.versions.electron) try { sets.push(require('node:module').createRequire(__filename)('original-fs')) } catch {}
  const say = (text) => { try { fs.writeSync(2, text + '\\n') } catch {} }
  const os = require('node:os')
  let account = os.homedir()
  try { account = os.userInfo().homedir } catch {}
  keepSharedFiles(BRAND, { sets, path: require('node:path'), home: os.homedir(), account, temp: os.tmpdir(), names: NAMES_OF_ORCA, proc: process, url: require('node:url').fileURLToPath, say })
  require('node:module').syncBuiltinESMExports()
})();
`))

/** Whether the program or a part that it loads uses the browser engine. */
function usesEngine(bundle, start) {
  const seen = new Set([start])
  for (const name of seen) {
    const chunk = bundle[name]
    if (chunk?.type !== 'chunk') continue
    if (/\brequire\(["'`]electron["'`]\)/.test(chunk.code)) return true
    for (const next of [...chunk.imports, ...chunk.dynamicImports]) seen.add(next)
  }
  return false
}

/** Runs after the size check of the workers. The start of the window app has the text from own-folders-banner.ts. */
exports.sharedFilesPlugin = () => ({
  name: 'ikarus-shared-files',
  generateBundle(_options, bundle) {
    const starts = Object.values(bundle).filter((chunk) => chunk.type === 'chunk' && chunk.isEntry && chunk.fileName !== 'index.js')
    const engines = new Set(starts.filter((chunk) => usesEngine(bundle, chunk.fileName)))
    for (const chunk of starts) chunk.code = exports.sharedFilesBanner(engines.has(chunk)).trim() + chunk.code
  }
})
