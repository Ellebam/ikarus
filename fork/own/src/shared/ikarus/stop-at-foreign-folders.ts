import * as fs from 'node:fs'
import { homedir } from 'node:os'
import * as path from 'node:path'
import { BRAND } from './brand'
import { refuseForeignFolders } from './own-folders'

/** Same number as for a wrong setting, so no service starts again and again. */
const EXIT_SETTING = 78

export function stopAtForeignFolders(quick: boolean): void {
  const say = (text: string): void => void fs.writeSync(2, `${text}\n`)
  if (refuseForeignFolders(BRAND, { fs, path, homedir, proc: process, say, quick })) {
    process.exit(EXIT_SETTING)
  }
}
