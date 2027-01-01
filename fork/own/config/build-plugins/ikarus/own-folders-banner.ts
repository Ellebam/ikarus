import { BRAND } from '../../../src/shared/ikarus/brand'
import { refuseForeignFolders } from '../../../src/shared/ikarus/own-folders'

/** Text in front of the window app. An import would run after thousands of other files. */
export function ownFoldersBanner(): string {
  return `;(() => {
  const fs = require('node:fs')
  const say = (text) => {
    try { fs.writeSync(2, text + '\\n') } catch {}
    if (process.platform === 'darwin' && !process.argv.includes('--serve')) {
      require('electron').dialog.showErrorBox(${JSON.stringify(BRAND.name)}, text)
    }
  }
  const refuse = ${refuseForeignFolders.toString()}
  const { homedir } = require('node:os')
  const path = require('node:path')
  if (refuse(${JSON.stringify(BRAND)}, { fs, path, homedir, proc: process, say })) process.exit(78)
})();
`
}
