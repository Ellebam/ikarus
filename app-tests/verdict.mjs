// Says which red tests count. A test counts when it is red with our changes and green without them.
import { existsSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'

const WHOLE = '(the whole file)'
const OUTSIDE = '(outside of its tests) '

/**
 * The result that Vitest writes as JSON, as file -> test -> { status, message }.
 * outside is what outside.mjs wrote: errors that no test caught. Each stands as a red test in the file that ran then.
 */
export function read(result, tree, outside = []) {
  const files = new Map()
  for (const { name, status, message, assertionResults } of result.testResults) {
    const tests = new Map()
    for (const { fullName, status: one, failureMessages } of assertionResults) {
      if (tests.get(fullName)?.status !== 'failed') tests.set(fullName, { status: one, message: failureMessages?.[0] })
    }
    // Only a file that did not load, or a step before or after its tests that failed, leaves a message here.
    if (status === 'failed' && (message || ![...tests.values()].some((one) => one.status === 'failed'))) tests.set(WHOLE, { status: 'failed', message })
    files.set(relative(tree, name), tests)
  }
  for (const { file, message } of outside) files.get(relative(tree, file)).set(OUTSIDE + message.split('\n')[0].slice(0, 200), { status: 'failed', message })
  return files
}

export const red = (files) => [...files].flatMap(([file, tests]) => [...tests]
  .filter(([, { status }]) => status === 'failed')
  .map(([test, { message }]) => ({ file, test, message: (message ?? '').split('\n')[0].slice(0, 300) })))

const status = (files, { file, test }) => {
  const tests = files.get(file)
  const one = tests?.get(test)?.status
  // Did it not run there, because its file failed before?
  if (tests?.has(WHOLE) && !['passed', 'failed'].includes(one)) return 'failed'
  // Only a file without any such error is green there. Another error may be the same one with another text.
  if (test.startsWith(OUTSIDE) && tests && ![...tests.keys()].some((one) => one.startsWith(OUTSIDE))) return 'passed'
  // A file that loads has no entry of its own, so it is green as a whole.
  return one ?? (test === WHOLE && tests ? 'passed' : undefined)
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
export const entries = (wanted) => wanted.flatMap(({ changes, reason, tests = {} }) => Object.entries(tests)
  .flatMap(([file, names]) => names.map((test) => ({ file, test, reason, changes }))))

/** files is a run without the changes that these wanted entries name. So a wanted red test still finds every other fault. */
export function proven(some, files) {
  const green = (one) => status(files, one) === 'passed'
  return {
    wanted: some.filter(green),
    counts: some.filter((one) => !green(one)).map((one) => ({ ...one, message: `red also without the changes that wanted.json names: ${one.message ?? ''}` }))
  }
}

/** files is a run with only this change out of all that the entry names. A test that is not red there does not need the change. */
export const belongs = (some, change, files) => some.filter((one) => status(files, one) !== 'failed')
  .map((one) => ({ ...one, message: `${change} does not belong to its entry in wanted.json, the test is not red with it alone` }))

/** What is wrong with the list itself. root holds our changes, tree the release. */
export function faults(wanted, root, tree) {
  const all = entries(wanted).map(({ file, test }) => `${file} > ${test}`)
  return [
    ...all.filter((one, index) => all.indexOf(one) !== index).map((one) => `${one} stands there twice`),
    ...wanted.flatMap(({ changes = [], reason = '', guard = 'not guarded yet', tests = {} }, index) => [
      reason.trim().length > 20 ? '' : 'has no reason',
      changes.length ? '' : 'names no change',
      Object.values(tests).flat().length ? '' : 'names no test',
      ...changes.filter((path) => !path.startsWith('fork/seam/') || !existsSync(join(root, path))).map((path) => `names ${path}, which is no change of ours`),
      guard === 'not guarded yet' || existsSync(join(root, guard)) ? '' : `names the guard ${guard}, which does not exist`,
      ...Object.keys(tests).filter((file) => tree && !statSync(join(tree, file), { throwIfNoEntry: false })?.isFile()).map((file) => `names ${file}, which is no file of the release`)
    ].filter(Boolean).map((fault) => `entry ${index + 1} ${fault}`))
  ]
}
