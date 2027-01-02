// A release stays a draft until all is there: node --test fork/test/release.test.mjs
// gh is a stand-in of ours here, so nothing is made at GitHub.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const program = join(dirname(dirname(fileURLToPath(import.meta.url))), 'release.mjs')
const COMMIT = 'a'.repeat(40)
const NAME = 'Ikarus-1.2.3-mac-arm64.zip'
const DIGEST = `sha256:${createHash('sha256').update('app').digest('hex')}`

// One stand-in for all tests, because a Mac looks at each new program for a second before it starts.
const bin = mkdtempSync(join(tmpdir(), 'ikarus-gh-'))
after(() => rmSync(bin, { recursive: true }))
writeFileSync(join(bin, 'gh'), `#!${process.execPath}
const said = process.argv.slice(2).join(' ')
require('fs').appendFileSync(process.env.CALLS, said + '\\n')
if (process.env.FAILS && said.startsWith(process.env.FAILS)) { console.error('no'); process.exit(1) }
if (said.startsWith('release view')) console.log(process.env.VIEW)
`)
chmodSync(join(bin, 'gh'), 0o755)

/** held: what the stand-in says that GitHub holds. fails: which of its commands fails. */
function release({ files = { [NAME]: 'app' }, held = {}, fails = '', args = [], tag = 'ikarus-v1.2.3', commit = COMMIT } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-release-'))
  after(() => rmSync(root, { recursive: true }))
  mkdirSync(join(root, 'files'))
  for (const [name, text] of Object.entries(files)) writeFileSync(join(root, 'files', name), text)
  const view = JSON.stringify({ isDraft: true, targetCommitish: COMMIT, assets: [{ name: NAME, digest: DIGEST }], ...held })
  const { status, stderr } = spawnSync(process.execPath, [program, tag, commit, join(root, 'files'), ...args], { encoding: 'utf8', env: { ...process.env, PATH: `${bin}${delimiter}${process.env.PATH}`, GITHUB_REPOSITORY: 'o/r', CALLS: join(root, 'calls'), FAILS: fails, VIEW: view } })
  const calls = existsSync(join(root, 'calls')) ? readFileSync(join(root, 'calls'), 'utf8').trim().split('\n') : []
  return { status, error: stderr.trim(), calls: calls.map((line) => line.split(' ').slice(0, 2).join(' ')), lines: calls }
}

test('a whole release is proven, a draft, looked at, and only then public', () => {
  const { status, calls, lines } = release()
  assert.equal(status, 0)
  assert.deepEqual(calls, ['attestation verify', 'release create', 'release upload', 'release view', 'release edit'])
  assert.match(lines[0], new RegExp(`--signer-workflow o/r/\\.github/workflows/fork-mac\\.yml --source-ref refs/heads/main --source-digest ${COMMIT}$`))
  assert.match(lines[1], new RegExp(`--draft --target ${COMMIT}`))
  // The install line of the command reads the newest release of this repository, so the app never becomes that one.
  for (const line of [lines[1], lines[4]]) assert.match(line, / --latest=false( |$)/)
  assert.ok(!lines.join('\n').includes('--prerelease'))
})
test('a missing, an empty or a further file makes no release at all', () => {
  for (const [files, error] of [[{}, /^missing for the release: Ikarus-1\.2\.3-mac-arm64\.zip$/], [{ [NAME]: '' }, /is empty/], [{ [NAME]: 'app', 'notes.txt': 'x' }, /^not in fork\/release\.json: notes\.txt$/]]) {
    const result = release({ files })
    assert.equal(result.status, 1)
    assert.match(result.error, error)
    assert.deepEqual(result.calls, [])
  }
})
test('a file without the proof of GitHub makes no release', () => {
  const { status, calls } = release({ fails: 'attestation verify' })
  assert.equal(status, 1)
  assert.deepEqual(calls, ['attestation verify'])
})
test('the release stays a draft when GitHub does not hold the right files', () => {
  for (const held of [{ assets: [] }, { assets: [{ name: NAME, digest: 'sha256:other' }] }, { assets: [{ name: NAME, digest: DIGEST }, { name: 'old', digest: DIGEST }] }, { targetCommitish: 'main' }, { isDraft: false }]) {
    const result = release({ held })
    assert.equal(result.status, 1, JSON.stringify(held))
    assert.ok(!result.calls.includes('release edit'))
  }
  const result = release({ fails: 'release upload' })
  assert.equal(result.status, 1)
  assert.ok(!result.calls.includes('release edit'))
})
test('a dry run only asks for the proof', () => {
  const { status, calls } = release({ args: ['--dry'] })
  assert.equal(status, 0)
  assert.deepEqual(calls, ['attestation verify'])
})
test('a short commit or a tag of the other program is refused', () => {
  for (const wrong of [{ commit: 'abc1234' }, { tag: 'v1.2.3' }, { tag: 'ikarus-v1.2.3;x' }]) {
    const result = release(wrong)
    assert.equal(result.status, 1)
    assert.deepEqual(result.calls, [])
  }
})
test('a tag of the app starts no other workflow, and a tag of the command still starts its own', () => {
  const folder = join(dirname(program), '..', '.github', 'workflows')
  const starts = (tag) =>
    readdirSync(folder).filter((name) => {
      const text = /^on:\n((?: .*\n|\n)*)/m.exec(readFileSync(join(folder, name), 'utf8'))?.[1]
      assert.ok(text, `${name} says when it starts in a way that this test does not read`)
      const [, list] = /^ {4}tags: *\[(.*)\]$/m.exec(text) ?? []
      assert.equal(Boolean(list), /^\s*tags(-ignore)?:/m.test(text), `${name} names its tags in a way that this test does not read`)
      assert.doesNotMatch(text, /^ {2}(release|create|deployment):/m, `${name} starts on a release`)
      return list?.split(',').some((word) => new RegExp(`^${word.trim().replace(/^['"]|['"]$/g, '').replace(/[.+]/g, '\\$&').replace(/\*+/g, '.*')}$`).test(tag))
    })
  for (const tag of ['ikarus-v1.2.3', 'ikarus-v1.2.3-beta.1']) assert.deepEqual(starts(tag), [])
  assert.deepEqual(starts('v1.2.3'), ['slop.yml'])
})
