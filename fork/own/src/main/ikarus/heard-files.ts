// Two files in the data folder of Ikarus: where the look at GitHub left off, and the list of what it heard.
// The list has no text of anybody, only kind, place, link, time, rule and what came of it.
import fs from 'node:fs'
import { join } from 'node:path'
import { EMPTY_STATE, type HearGitHubDeps, type HeardRow, type LookState } from './hear-github'

const LONGEST_LIST = 4 * 1024 * 1024

export function heardFiles(folder: string): Pick<HearGitHubDeps, 'readState' | 'writeState' | 'note'> {
  const look = join(folder, 'ikarus-github-look.json')
  const list = join(folder, 'ikarus-heard.jsonl')
  fs.mkdirSync(folder, { recursive: true })
  const note = (row: HeardRow): void => {
    if ((fs.statSync(list, { throwIfNoEntry: false })?.size ?? 0) > LONGEST_LIST) {
      // The older half stays beside it until the next time.
      fs.renameSync(list, `${list}.old`)
    }
    fs.appendFileSync(list, `${JSON.stringify(row)}\n`, { mode: 0o600 })
  }
  return {
    note,
    readState: () => {
      let text: string
      try {
        text = fs.readFileSync(look, 'utf8')
      } catch (error) {
        if (error instanceof Error && 'code' in error && error.code === 'ENOENT') {
          return structuredClone(EMPTY_STATE)
        }
        throw error
      }
      try {
        const saved: LookState = JSON.parse(text)
        const whole = [saved.rules, saved.projects, saved.heard].every((one) => one && typeof one === 'object')
        if (!whole || typeof (saved.looked ?? 0) !== 'number') {
          throw new Error('another form')
        }
        return saved
      } catch {
        note({ at: Date.now(), kind: 'look', outcome: 'missed', reason: 'the place where the last look ended could not be read, so Ikarus listens from now on' })
        return structuredClone(EMPTY_STATE)
      }
    },
    writeState: (state) => {
      fs.writeFileSync(`${look}.new`, JSON.stringify(state), { mode: 0o600 })
      fs.renameSync(`${look}.new`, look)
    }
  }
}
