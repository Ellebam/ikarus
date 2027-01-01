// Text in front of every program of the app and the server, workers included, so no writer runs before it.
const { readFileSync } = require('node:fs')
const { join } = require('node:path')
const { transformSync } = require('esbuild')

const own = join(__dirname, '../../../src/shared/ikarus')
const code = (name) => readFileSync(join(own, name), 'utf8').replace(/^import type .*$/gm, '').replace(/^export /gm, '')

// Short, because Orca's build holds its small workers to a size.
const short = (text) => transformSync(text, { loader: 'ts', minify: true, target: 'node24', charset: 'ascii', legalComments: 'none' }).code
let made

exports.sharedFilesBanner = () => (made ??= short(`;(() => {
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

/** Runs after the size check of the workers. The start of the window app has the text from own-folders-banner.ts. */
exports.sharedFilesPlugin = () => ({
  name: 'ikarus-shared-files',
  generateBundle(_options, bundle) {
    for (const chunk of Object.values(bundle)) {
      if (chunk.type === 'chunk' && chunk.isEntry && chunk.fileName !== 'index.js') chunk.code = exports.sharedFilesBanner().trim() + chunk.code
    }
  }
})
