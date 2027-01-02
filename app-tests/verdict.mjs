// Says which red tests count. A test counts when it is red with our changes and green without them.
import { relative } from 'node:path'

const WHOLE = '(the whole file)'

/** The result that Vitest writes as JSON, as file -> test -> { status, message }. */
export function read(result, tree) {
  const files = new Map()
  for (const { name, status, message, assertionResults } of result.testResults) {
    const tests = new Map()
    for (const { fullName, status: one, failureMessages } of assertionResults) {
      if (tests.get(fullName)?.status !== 'failed') tests.set(fullName, { status: one, message: failureMessages?.[0] })
    }
    if (status === 'failed' && ![...tests.values()].some((one) => one.status === 'failed')) tests.set(WHOLE, { status: 'failed', message })
    files.set(relative(tree, name), tests)
  }
  return files
}

export const red = (files) => [...files].flatMap(([file, tests]) => [...tests]
  .filter(([, { status }]) => status === 'failed')
  .map(([test, { message }]) => ({ file, test, message: (message ?? '').split('\n')[0].slice(0, 300) })))

const status = (files, { file, test }) => {
  const tests = files.get(file)
  if (tests?.get(WHOLE)?.status === 'failed') return 'failed'
  // A file that loads has no entry of its own, so it is green as a whole.
  return test === WHOLE && tests ? 'passed' : tests?.get(test)?.status
}

/**
 * ours and again are two tries with our changes, base is the one without them. base and again hold only the files that were red.
 * Only a test that was seen green gets off the list. One that is missing or skipped there stays on it.
 */
export function verdict({ ours, base, again, wanted }) {
  const found = { counts: [], wanted: [], without: [], chance: [], old: [] }
  const same = (one) => (other) => one.file === other.file && one.test === other.test
  for (const one of red(ours)) {
    const entry = wanted.find(same(one))
    if (status(base, one) === 'failed') found.without.push(one)
    else if (entry) found.wanted.push({ ...one, reason: entry.reason, changes: entry.changes })
    else if (status(again, one) === 'passed') found.chance.push(one)
    else found.counts.push(one)
  }
  found.old = wanted.filter((entry) => ours.has(entry.file) && status(ours, entry) !== 'failed')
  return found
}

/** wanted.json as a list with one entry for each test. */
export const entries = (wanted) => wanted.flatMap(({ changes, reason, tests }) => Object.entries(tests)
  .flatMap(([file, names]) => names.map((test) => ({ file, test, reason, changes }))))

/** files is a run without the changes that these wanted entries name. So a wanted red test still finds every other fault. */
export function proven(some, files) {
  const green = (one) => status(files, one) === 'passed'
  return {
    wanted: some.filter(green),
    counts: some.filter((one) => !green(one)).map((one) => ({ ...one, message: `red also without the changes that wanted.json names: ${one.message ?? ''}` }))
  }
}
