// Where the board of this computer is. The calls stand in src/shared/ikarus/board-client.ts, which the phone uses too.
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

export { APP_SENDER, openBoard } from '../../shared/ikarus/board-client'

const LOCAL_BOARD = 'http://127.0.0.1:8447'

/** The address in board.json of our folder, the local board without that file, and null when the file holds no safe address. */
export function boardAddress(folder: string): string | null {
  let text: string
  try {
    text = readFileSync(join(folder, 'board.json'), 'utf8')
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === 'ENOENT' ? LOCAL_BOARD : null
  }
  try {
    const { address } = JSON.parse(text)
    const url = new URL(address)
    const safe = url.protocol === 'https:' || (url.protocol === 'http:' && url.hostname === '127.0.0.1')
    return safe && url.href === `${url.origin}/` ? url.origin : null
  } catch {
    return null
  }
}

/** Names a question in a notice. The same on each computer, and nobody can open, answer or find a question with it. */
export function noticeKey(token: string): string {
  return createHash('sha256').update(`ikarus-notice-v1\0${token}`).digest('base64url')
}
