// Each hour the watch of today is asked, and one line with what it sees otherwise than the app goes on a list.
// The list holds folders and states and no text of anybody. It stays on this computer.
import { execFile } from 'node:child_process'
import fs from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { appWords, compareWorkers, watchWords, type AppRow, type WatchRow } from './workers-compared'

const HOUR = 3_600_000
/** Soon after the start, so a short day is on the list too. */
const FIRST = 5 * 60_000
const PATIENCE = 60_000
const LONGEST_LIST = 1024 * 1024

export type WorkerWatch = {
  rows: () => readonly AppRow[]
  /** The folder of Ikarus for its own data. */
  folder: string
  /** The environment of a terminal of this app, so the watch asks this app and not the one beside it. */
  env: () => Record<string, string>
  program?: string
}

const ask = (program: string, env: Record<string, string>): Promise<string> =>
  new Promise((resolve, reject) => {
    execFile(program, ['worker', 'status', '--json'], { cwd: homedir(), env, timeout: PATIENCE, maxBuffer: 16 * 1024 * 1024 }, (error, text) => (error ? reject(error) : resolve(text)))
  })

function missed(error: unknown): string {
  const { killed, code } = error as { killed?: boolean; code?: unknown }
  return killed ? 'the watch did not answer in time' : `the watch gave no list (${String(code ?? 'another form')})`
}

export async function lookAtWorkers({ rows, folder, env, program = join(homedir(), '.local/bin/ikarus') }: WorkerWatch): Promise<void> {
  // Without our command there is no watch on this computer and nothing to compare.
  if (!fs.existsSync(program)) return
  const list = join(folder, 'ikarus-workers.jsonl')
  const note = (line: object): void => {
    if ((fs.statSync(list, { throwIfNoEntry: false })?.size ?? 0) > LONGEST_LIST) fs.renameSync(list, `${list}.old`)
    fs.appendFileSync(list, `${JSON.stringify(line)}\n`, { mode: 0o600 })
  }
  const before = appWords(rows(), Date.now())
  try {
    const workers: unknown = JSON.parse(await ask(program, env())).result?.workers
    if (!Array.isArray(workers)) throw new Error('another form')
    const at = Date.now()
    note(compareWorkers(before, watchWords(workers as WatchRow[]), appWords(rows(), at), at))
  } catch (error) {
    note({ at: Date.now(), missed: missed(error) })
  }
}

/** Gives back the end of it. */
export function watchWorkers(watch: WorkerWatch): () => void {
  const look = (): void => void lookAtWorkers(watch).catch((error: unknown) => console.warn('[ikarus] the look at the workers failed', error))
  const first = setTimeout(look, FIRST)
  const hourly = setInterval(look, HOUR)
  first.unref()
  hourly.unref()
  return () => {
    clearTimeout(first)
    clearInterval(hourly)
  }
}
