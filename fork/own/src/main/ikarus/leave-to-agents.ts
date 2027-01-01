// Writers that use another program or computer. The guard below the file functions of Node cannot see them.
import fs from 'node:fs'
import { BRAND } from '#shared/ikarus/brand'

export function leaveToAgents(what: string): never {
  const text = `EROFS: ${BRAND.name} does not change ${what}, because Orca and your agents use it too.`
  throw Object.assign(new Error(text), { code: 'EROFS' })
}

/** The key store holds one sign-in for each folder of an agent. The ones for our own folders stay ours. */
export function leaveSignInOf(folder: string): void {
  const isShared: unknown = Reflect.get(fs, Symbol.for('ikarus.keepSharedFiles'))
  if (typeof isShared !== 'function' || isShared(folder)) {
    leaveToAgents(`the sign-in of ${folder}`)
  }
}

/** On another computer the same account has the same files for both apps. Only what surely reads goes on. */
export function onlyReads(label: string): void {
  if (!/^(readFile|readdir|lstat|stat|realpath) /.test(label)) {
    leaveToAgents(`a file on the other computer (${label})`)
  }
}

/** For a writer that can go on with what it has in memory: false instead of the refusal. */
export async function savedOrLeft<Words extends unknown[]>(
  save: (...words: Words) => Promise<boolean>,
  ...words: Words
): Promise<boolean> {
  try {
    return await save(...words)
  } catch (error) {
    if (error instanceof Error && 'code' in error && error.code === 'EROFS') {
      return false
    }
    throw error
  }
}
