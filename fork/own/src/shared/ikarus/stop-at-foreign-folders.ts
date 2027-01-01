import fs from 'node:fs'
import { syncBuiltinESMExports } from 'node:module'
import { homedir, tmpdir, userInfo } from 'node:os'
import * as path from 'node:path'
import { fileURLToPath } from 'node:url'
import { BRAND, NAMES_OF_ORCA } from './brand'
import { keepSharedFiles } from './keep-shared-files'
import { refuseForeignFolders } from './own-folders'

/** Same number as for a wrong setting, so no service starts again and again. */
const EXIT_SETTING = 78

export function stopAtForeignFolders(quick: boolean): void {
  const say = (text: string): void => void fs.writeSync(2, `${text}\n`)
  if (refuseForeignFolders(BRAND, { fs, path, homedir, proc: process, say, quick })) {
    process.exit(EXIT_SETTING)
  }
  // The server and the helpers have it from the build already. The command has no such place.
  let account = homedir()
  try {
    account = userInfo().homedir
  } catch {
    // An account without an entry has only the home of this moment.
  }
  keepSharedFiles(BRAND, { sets: [fs], path, home: homedir(), account, temp: tmpdir(), names: NAMES_OF_ORCA, proc: process, url: fileURLToPath, say })
  syncBuiltinESMExports()
}
