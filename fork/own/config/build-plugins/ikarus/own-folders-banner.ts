import { BRAND } from '../../../src/shared/ikarus/brand'
import { refuseForeignFolders } from '../../../src/shared/ikarus/own-folders'
import { sharedFilesBanner } from './shared-files-banner.cjs'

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
  // The browser engine reads only the word at the start, so a folder chosen by name is set before its lock.
  if (process.env.IKARUS_USER_DATA_PATH) require('electron').app.setPath('userData', process.env.IKARUS_USER_DATA_PATH)
})();
${sharedFilesBanner(true)}`
}
