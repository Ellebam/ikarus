// First import of the server, the command and the terminal helper.
import * as fs from 'node:fs'
import { homedir } from 'node:os'
import * as path from 'node:path'
import { BRAND } from './brand'
import { refuseForeignFolders } from './own-folders'

/** Same number as for a wrong setting, so no service starts again and again. */
const EXIT_SETTING = 78

if (
  !process.env.VITEST &&
  refuseForeignFolders(BRAND, {
    fs,
    path,
    homedir,
    proc: process,
    say: (text) => void fs.writeSync(2, `${text}\n`)
  })
) {
  process.exit(EXIT_SETTING)
}
