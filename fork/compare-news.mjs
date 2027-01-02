// Compares what Ikarus heard at GitHub with the runs that Orca started in the same time:
//   orca automations runs --json > runs.json
//   node fork/compare-news.mjs <data folder of Ikarus>/ikarus-heard.jsonl runs.json
// Prints a line for each difference and ends with 1 when there is one. It names kind, link, time and automation, no text and no person.
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const NEAR = 5000
const inTime = (at, [from, to]) => at >= from && at <= to
const middle = (numbers) => numbers.toSorted((a, b) => a - b)[Math.floor(numbers.length / 2)]
const sameNews = (row, run) =>
  row.automationId === run.automationId && row.kind === run.kind && (row.key === run.key || (Boolean(row.url) && row.url === run.url) || (row.subject === run.subject && Math.abs(row.occurredAt - run.occurredAt) <= NEAR))

const fromOutside = (run) => run.trigger === 'event' && run.event?.source === 'github'

/** `rows` is the list of Ikarus, `runs` the history of Orca. Only news in the time that Ikarus listened count. */
export function compareNews(rows, runs, time) {
  const times = rows.map((row) => row.at)
  const window = time ?? [Math.min(...times), Math.max(...times)]
  const heard = rows.filter((row) => row.key && inTime(row.occurredAt, window))
  const wanted = heard.filter((row) => row.outcome !== 'skipped')
  const open = runs
    .filter((run) => fromOutside(run) && inTime(run.event.occurredAt, window))
    .map((run) => ({ automationId: run.automationId, createdAt: run.createdAt, ...run.event, kind: run.event.event }))
  const both = []
  const onlyIkarus = []
  for (const row of wanted) {
    const at = open.findIndex((run) => sameNews(row, run))
    if (at < 0) onlyIkarus.push(row)
    else both.push({ row, run: open.splice(at, 1)[0] })
  }
  const onlyOrca = open.map((run) => ({ ...run, reason: heard.find((row) => sameNews(row, run))?.reason ?? rows.find((row) => row.outcome === 'not heard' && row.automationId === run.automationId)?.reason ?? 'not on the list' }))
  // Orca puts later news about the same thing into a run that still works, and keeps only their keys.
  const joined = runs.reduce((sum, run) => sum + (fromOutside(run) && inTime(run.event.occurredAt, window) ? run.eventKeys?.length ?? 0 : 0), 0)
  return { window, both, onlyIkarus, onlyOrca, joined, missed: rows.filter((row) => row.outcome === 'missed') }
}

export function report({ window, both, onlyIkarus, onlyOrca, joined, missed }) {
  const line = (who, one) => `only ${who}: ${one.kind} ${new Date(one.occurredAt).toISOString()} ${one.url ?? one.subject ?? one.key} automation ${one.automationId}${one.reason ? ` (${one.reason})` : ''}`
  const seconds = (numbers) => (numbers.length ? `${(middle(numbers) / 1000).toFixed(1)} s` : 'none')
  return [
    `from ${new Date(window[0]).toISOString()} to ${new Date(window[1]).toISOString()}`,
    `both: ${both.length}, only Ikarus: ${onlyIkarus.length}, only Orca: ${onlyOrca.length}`,
    `time until heard, in the middle: Ikarus ${seconds(both.map(({ row }) => row.at - row.occurredAt))}, Orca ${seconds(both.map(({ run }) => run.createdAt - run.occurredAt))}`,
    ...(joined ? [`Orca put ${joined} more news into runs that were still at work. They stand under "only Ikarus" here.`] : []),
    ...missed.map((row) => `missed by Ikarus: ${row.place ?? ''} ${row.reason}`),
    ...onlyIkarus.map((one) => line('Ikarus', one)),
    ...onlyOrca.map((one) => line('Orca', one))
  ].join('\n')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [list, history] = process.argv.slice(2)
  if (!history) {
    console.error('node fork/compare-news.mjs <ikarus-heard.jsonl> <runs.json>')
    process.exit(2)
  }
  const rows = readFileSync(list, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
  const saved = JSON.parse(readFileSync(history, 'utf8'))
  const runs = saved.result?.runs ?? saved.runs ?? saved
  if (rows.length === 0 || !Array.isArray(runs)) {
    console.error('One of the two lists is empty or has another form, so there is nothing to compare.')
    process.exit(2)
  }
  const result = compareNews(rows, runs)
  console.log(report(result))
  process.exitCode = result.onlyIkarus.length + result.onlyOrca.length + result.missed.length ? 1 : 0
}
