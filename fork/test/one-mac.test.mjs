// The one job that a pull request gets for the Mac against the separate jobs of a release: node --test fork/test/one-mac.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const top = dirname(dirname(dirname(fileURLToPath(import.meta.url))))
const text = readFileSync(join(top, '.github/workflows/fork-mac.yml'), 'utf8')
const deep = (line) => line.search(/\S/)

/** The lines that belong to the line at this place, because they stand further in. */
function block(lines, at) {
  let end = at + 1
  while (end < lines.length && (!lines[end].trim() || deep(lines[end]) > deep(lines[at]))) end += 1
  return lines.slice(at, end)
}
/** The steps of a job, each as text, with the shared ones written out. */
function steps(job) {
  const all = text.split('\n')
  const lines = block(all, all.indexOf(`  ${job}:`))
  const named = (name) => all.findIndex((line) => line.includes(`&${name}`) && new RegExp(`&${name}( |$)`).test(line))
  return lines.flatMap((line, at) => {
    if (!/^      - /.test(line)) return []
    const shared = line.match(/^      - \*(\S+)$/)
    return [(shared ? block(all, named(shared[1])) : block(lines, at)).map((one) => {
      const run = one.match(/^(\s+run: )\*(\S+)$/)
      if (!run) return one
      const from = block(all, named(run[2]))
      return [run[1] + from[0].replace(/^.*?&\S+ /, ''), ...from.slice(1)].join('\n')
    }).join('\n').replace(/&\S+_run /, '')]
  })
}
/** What a step runs, without comments and the space at the front. */
const run = (step) => step.match(/^        run: ([^]*)/m)?.[1].replace(/^\|\n/, '').split('\n').map((line) => line.trim()).filter((line) => line && !line.startsWith('#')).join('\n')
const one = steps('one-mac')
const separate = ['mac-app', 'sign-trial', 'try', 'beside'].flatMap((job) => steps(job).map(run).filter(Boolean))

test('the one job runs each step of the separate jobs, in the same order', () => {
  assert.ok(separate.length >= 15 && separate.some((lines) => lines.includes('fork/mac/sign.sh trial')) && separate.some((lines) => lines.includes('fork/mac/beside.sh')), separate.join('\n'))
  const runs = one.map(run).filter(Boolean)
  let from = 0
  for (const lines of separate) {
    const at = runs.indexOf(lines, from)
    assert.ok(at >= 0, `missing or too early: ${lines}`)
    from = at + 1
  }
})

test('a pull request takes one Mac, and every other start the separate jobs', () => {
  const of = (job) => text.match(new RegExp(`\\n  ${job}:\\n(?:    .*\\n)*?    if: (.*)\\n`))[1]
  assert.match(of('one-mac'), /&& github\.event_name == 'pull_request' &&/)
  assert.match(of('mac-app'), /&& github\.event_name != 'pull_request' &&/)
  assert.ok(!one.join('\n').includes('secrets.'))
})

test('a red check does not hide what the later steps find', () => {
  const later = one.slice(one.findIndex((step) => step.includes('--test "fork/test/')))
  for (const step of later.slice(1)) assert.match(step, /^        if: \$\{\{ !cancelled\(\) && steps\./m, step)
})

test('an app that takes a file from its build folder does not start in the one job', () => {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-one-mac-'))
  after(() => rmSync(root, { recursive: true }))
  const temp = join(root, 'temp')
  const work = join(root, 'work')
  for (const folder of ['orca/dist', 'load', 'app', 'second']) mkdirSync(join(temp, folder), { recursive: true })
  for (const folder of ['box/common', 'box/app', 'box/signed']) mkdirSync(join(work, folder), { recursive: true })
  const places = [join(temp, 'orca/dist/file'), join(temp, 'load/file'), join(temp, 'app/file'), join(temp, 'second/file'), join(work, 'box/common/file'), join(work, 'box/app/file')]
  const start = (place) => {
    const app = join(root, 'Ikarus')
    writeFileSync(app, `#!/bin/sh\nexec cat '${place}'\n`)
    chmodSync(app, 0o755)
    return spawnSync(app, { encoding: 'utf8' }).stdout
  }
  for (const place of places) writeFileSync(place, 'here')
  writeFileSync(join(work, 'box/signed/file'), 'here')
  for (const place of places) assert.equal(start(place), 'here')

  const names = one.map((step) => step.match(/^        name: (.*)$|^      - name: (.*)$/m)).map((found) => found?.[1] ?? found?.[2])
  const away = names.indexOf('Put the build out of the way')
  assert.ok(away > names.indexOf('Give the second build too') && away < names.indexOf('Take the signed app'), names.join('\n'))
  const line = run(one[away]).replace('fork/mac/away.sh', `'${join(top, 'fork/mac/away.sh')}'`)
  // As GitHub starts a step, without the start files of a person.
  const go = () => spawnSync('bash', ['--noprofile', '--norc', '-e', '-c', line], { cwd: work, encoding: 'utf8', env: { PATH: process.env.PATH, RUNNER_TEMP: temp } })
  const { status, stderr } = go()
  assert.deepEqual({ status, stderr }, { status: 0, stderr: '' })
  for (const place of places) assert.equal(start(place), '', place)
  assert.equal(start(join(work, 'box/signed/file')), 'here', 'the signed builds stay')
  assert.notEqual(go().status, 0, 'a folder that is not there makes the step red')
})
