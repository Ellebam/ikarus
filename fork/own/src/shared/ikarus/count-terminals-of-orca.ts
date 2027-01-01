import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

type CountOptions = { now: number; isAlive: (pid: number) => boolean; staleAfterMs: number }

/** Only reads. Orca itself clears what a dead helper left behind. */
export function countTerminalsOfOrca(folder: string, options: CountOptions): number {
  let names: string[]
  try {
    names = readdirSync(folder)
  } catch {
    return 0
  }
  let total = 0
  for (const name of names) {
    const pid = Number(/^(\d+)\.json$/.exec(name)?.[1])
    if (!pid) {
      continue
    }
    try {
      const row: unknown = JSON.parse(readFileSync(join(folder, name), 'utf8'))
      if (
        typeof row === 'object' &&
        row !== null &&
        'pid' in row &&
        row.pid === pid &&
        'terminals' in row &&
        typeof row.terminals === 'number' &&
        row.terminals > 0 &&
        'updatedAt' in row &&
        typeof row.updatedAt === 'number' &&
        options.now - row.updatedAt <= options.staleAfterMs &&
        options.isAlive(pid)
      ) {
        total += row.terminals
      }
    } catch {
      // Orca is writing it right now. The next look counts it.
    }
  }
  return total
}
