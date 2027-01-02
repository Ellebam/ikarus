// Four files in the data folder of Ikarus: where the look at GitHub left off, the numbers of the projects once more for
// the case that this file is lost, the list of what it heard, and the switch. The owner writes the switch by hand, such
// as {"starts": ["pr_merged"]}. Without it nothing starts.
// The list has no text of anybody, only kind, place, link, time, rule and what came of it.
import fs from 'node:fs'
import { join } from 'node:path'
import { EMPTY_STATE, type HearGitHubDeps, type HeardRow, type LookState } from './hear-github'

const isTable = (one: unknown): one is object => typeof one === 'object' && one !== null && !Array.isArray(one)
const LONGEST_LIST = 4 * 1024 * 1024

export function heardFiles(folder: string): Pick<HearGitHubDeps, 'readState' | 'writeState' | 'note' | 'switchedOn'> {
  const look = join(folder, 'ikarus-github-look.json')
  const numbers = join(folder, 'ikarus-github-projects.json')
  const switches = join(folder, 'ikarus-news.json')
  const list = join(folder, 'ikarus-heard.jsonl')
  fs.mkdirSync(folder, { recursive: true })
  const save = (file: string, text: string): void => {
    fs.writeFileSync(`${file}.new`, text, { mode: 0o600 })
    fs.renameSync(`${file}.new`, file)
  }
  /** A start without the last look. A name still means the project that it meant before. */
  const fresh = (): LookState => {
    const state = structuredClone(EMPTY_STATE)
    if (fs.existsSync(numbers)) {
      try {
        const saved: Record<string, Record<string, { number: string; lost?: true }>> = JSON.parse(fs.readFileSync(numbers, 'utf8'))
        for (const [automation, places] of Object.entries(saved)) {
          state.places[automation] = Object.fromEntries(
            Object.entries(places).map(([place, { number, lost }]) => [
              place,
              { since: 0, number: String(number), ...(lost ? { lost } : {}), read: {} }
            ])
          )
        }
      } catch {
        // Without the numbers a name could lead to the project of somebody else.
        throw new Error('ikarus-github-projects.json cannot be read, so no name is sure to mean the same project')
      }
    }
    return state
  }
  const note = (row: HeardRow): void => {
    if ((fs.statSync(list, { throwIfNoEntry: false })?.size ?? 0) > LONGEST_LIST) {
      // The older half stays beside it until the next time.
      fs.renameSync(list, `${list}.old`)
    }
    const file = fs.openSync(list, 'a+', 0o600)
    try {
      const { size } = fs.fstatSync(file)
      const last = Buffer.alloc(1)
      // After a stop in the middle of a line the next one begins on its own.
      const cut = size > 0 && fs.readSync(file, last, 0, 1, size - 1) === 1 && last.toString() !== '\n'
      fs.writeSync(file, `${cut ? '\n' : ''}${JSON.stringify(row)}\n`)
    } finally {
      fs.closeSync(file)
    }
  }
  return {
    note,
    switchedOn: () => {
      if (!fs.existsSync(switches)) {
        return new Set()
      }
      try {
        const { starts }: { starts: string[] } = JSON.parse(fs.readFileSync(switches, 'utf8'))
        return new Set(starts.map(String))
      } catch {
        throw new Error('ikarus-news.json cannot be read, so no kind is known to be on or off')
      }
    },
    readState: () => {
      let text: string
      try {
        text = fs.readFileSync(look, 'utf8')
      } catch (error) {
        if (error instanceof Error && 'code' in error && error.code === 'ENOENT') {
          return fresh()
        }
        throw error
      }
      try {
        const saved: LookState = JSON.parse(text)
        const whole = [saved.rules, saved.projects, saved.heard].every((one) => isTable(one) && Object.values(one).every(isTable))
        if (!whole || (saved.looked !== undefined && typeof saved.looked !== 'number')) {
          throw new Error('another form')
        }
        return saved
      } catch {
        const state = fresh()
        note({ at: Date.now(), kind: 'look', outcome: 'missed', reason: 'the place where the last look ended could not be read, so Ikarus listens from now on' })
        return state
      }
    },
    writeState: (state) => {
      const known = Object.entries(state.places).map(([automation, places]) => [
        automation,
        Object.fromEntries(
          Object.entries(places).flatMap(([place, { number, lost }]) => (number ? [[place, { number, lost }]] : []))
        )
      ])
      const text = JSON.stringify(Object.fromEntries(known))
      if (!fs.existsSync(numbers) || fs.readFileSync(numbers, 'utf8') !== text) {
        save(numbers, text)
      }
      save(look, JSON.stringify(state))
    }
  }
}
