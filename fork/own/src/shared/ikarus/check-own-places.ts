// First import of the command. It runs many times a minute, so most calls do not walk the folders.
import './keep-command-home'
import { looksQuickly } from './own-folders'
import { stopAtForeignFolders } from './stop-at-foreign-folders'

stopAtForeignFolders(looksQuickly(process.argv.slice(2)))
