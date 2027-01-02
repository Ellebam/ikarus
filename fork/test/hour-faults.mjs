// Plants faults in the first hour and in the way back, and reads which checks see them: node fork/test/hour-faults.mjs <first container> <second container> [run ...]
// Each run has a person, an address and faults of its own. The runs go side by side, because none of them starts a computer again.
// A run is good only when exactly the named checks are red, each as often as it says.
import { spawn } from 'node:child_process'
import path from 'node:path'

const [first, second, ...only] = process.argv.slice(2)
const on = (word, what) => [new RegExp(`^${word}\\d+ in ikarus from one to two: one of its ${what}:`), 1]
const runs = {
  1: {},
  2: {
    'one-key': [[/^pairing: each app has a key of its own/, 1]],
    'another-note': [[/^note: the app shows it/, 1]],
    // It also leaves the status of the agents off, and then nobody wakes the worker that waited while its app was off.
    'no-writers': [[/^shared places: writers on (one|two) came and were held/, 2], [/^off, ikarus on two: the open task Open\d+ ends/, 1], [/^Open\d+ in ikarus from one to two: one of its (answers|results):/, 2]],
    'a-call': [[/^calls: nothing on one outside the list: planted\.example/, 1]],
    'a-rest': [[/^restart of (one|two): no program ran on/, 2], [/^way back: no program of Ikarus runs on (one|two)/, 2]],
    'no-unlock': [[/^way back: nothing of Ikarus is left on one/, 1]],
    'slow-back': [[/^off, (orca|ikarus) on (one|two): back within a minute/, 4]],
    AskTwice: [on('AskTwice', 'questions')]
  },
  3: {
    'wide-address': [[/^pairing: Ikarus on one waits on one address/, 1]],
    'no-note': [[/^note: an agent found, wrote and saved it/, 1], [/^note: the app shows it/, 1]],
    'app-writes-note': [[/^watch, hour on one: no unknown place touched: .*planted\.md/, 1]],
    'switch-writes': [[/^(first start|way back): the switch of the status on (one|two) changes nothing of Orca/, 4]],
    'own-command': [[/^way back: the button that removes the app leaves Orca alone/, 1]],
    'a-file': [[/^way back: nothing of Ikarus is left on (one|two)/, 2]],
    'orca-off': [[/^way back: Orca on (one|two) answers and reaches/, 2], [/^way back: a task of Orca from (one|two) came back/, 2]],
    ReportTwice: [on('ReportTwice', 'results')],
    WrongColour: [[/^tasks: WrongColour\d+ from one in ikarus came back/, 1]]
  },
  4: {
    // The other app goes off, so the one that should be off still answers.
    'wrong-off': [[/^off: (orca|ikarus) on (one|two) is off/, 4], [/^off, (orca|ikarus) on (one|two): (orca|ikarus) on (one|two) goes on/, 8], [/^off, (orca|ikarus) on (one|two): a task of (orca|ikarus) goes there and back/, 4], [/^While\d+ in (orca|ikarus) from (one|two) to (one|two): one of its (briefs|questions|answers|results):/, 16]],
    StartTwice: [on('StartTwice', 'briefs'), on('StartTwice', 'questions')],
    AnswerTwice: [on('AnswerTwice', 'answers')],
    BothApps: [on('BothApps', 'briefs'), [/^BothApps\d+: only in ikarus/, 1]]
  }
}

const play = (run, faults) => new Promise((done) => {
  const env = { ...process.env, HOUR_RUN: run, HOUR_FAULTS: Object.keys(faults).join(','), HOUR_RESTART: 'programs' }
  const child = spawn(process.execPath, ['--no-warnings', path.join(import.meta.dirname, 'hour.mjs'), first, second], { env, stdio: ['ignore', 'pipe', 'inherit'] })
  let said = ''
  child.stdout.on('data', (part) => (said += part))
  child.on('exit', () => done(said))
})

let bad = 0
await Promise.all(Object.entries(runs).filter(([run]) => !only.length || only.includes(run)).map(async ([run, faults]) => {
  const said = await play(run, faults)
  const red = said.split('\n').filter((line) => / RED hour, /.test(line)).map((line) => line.slice(line.indexOf('RED hour, ') + 10))
  const ended = said.split('\n').find((line) => /^\d+ of \d+ ok after/.test(line))
  const left = new Set(red)
  const lines = []
  for (const [fault, wanted] of Object.entries(faults)) {
    const seen = wanted.map(([check, count]) => {
      const found = red.filter((line) => check.test(line))
      found.forEach((line) => left.delete(line))
      return [check, count, found.length]
    })
    const ok = seen.every(([, count, found]) => count === found)
    if (!ok) bad++
    lines.push(`${ok ? 'ok ' : 'BAD'} ${fault}: ${seen.map(([, count, found]) => `${found} of ${count}`).join(', ')} red`)
  }
  const clean = ended && !left.size
  if (!clean) bad++
  lines.push(`${clean ? 'ok ' : 'BAD'} run ${run}, ${Object.keys(faults).length} faults: no other check is red, ${ended ?? `it did not end: ${said.trim().split('\n').slice(-3).join('\n')}`}`, ...[...left].map((line) => `    ${line.slice(0, 500)}`))
  console.log(lines.join('\n'))
}))
process.exit(bad ? 1 : 0)
