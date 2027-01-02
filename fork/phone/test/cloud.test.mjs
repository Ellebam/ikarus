// The build in the cloud: one project of ours, one kind of build, started by hand, looked into before it goes anywhere.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { builds, tree } from './release.mjs'

const skip = { skip: tree ? false : 'needs IKARUS_TREE' }
const read = (file) => readFileSync(new URL(file, import.meta.url), 'utf8')
const cloud = JSON.parse(read('../../own/mobile/ikarus/eas.json'))
const job = read('../../../.github/workflows/phone-upload.yml')

test('every build belongs to our project at Expo and to no other', skip, () => {
  for (const build of Object.keys(builds)) {
    const program = `const config = JSON.parse(require('fs').readFileSync('app.json', 'utf8')).expo
      process.stdout.write(JSON.stringify(require('./app.config.js')({ config })))`
    const app = JSON.parse(spawnSync(process.execPath, ['-e', program], { cwd: path.join(tree, 'mobile'), env: { PATH: process.env.PATH, IKARUS_PHONE_BUILD: build }, encoding: 'utf8' }).stdout)
    assert.equal(app.owner, 'ellebam-dev')
    assert.deepEqual(app.extra, { eas: { projectId: 'af955e97-5baf-4630-a05d-fc3a1988ebd0' } })
    assert.equal(app.slug, 'ikarus')
    assert.equal(app.updates, undefined, 'no new code over the air')
  }
})
test('the cloud makes the build for testers and no other', () => {
  assert.deepEqual(Object.keys(cloud.build), ['staging'])
  assert.deepEqual(Object.keys(cloud.submit), ['staging'])
  assert.equal(cloud.build.staging.env.IKARUS_PHONE_BUILD, 'staging')
  assert.equal(cloud.build.staging.distribution, 'store')
  assert.match(cloud.cli.version, /^\d+\.\d+\.\d+$/, 'one version of the program')
  // Everything that starts with these words ends up readable in the app.
  assert.doesNotMatch(JSON.stringify(cloud), /EXPO_PUBLIC_/)
})
test('a person starts the job, on main, and the app is looked into before the upload', () => {
  const on = job.slice(job.indexOf('\non:'), job.indexOf('\npermissions:'))
  assert.match(on, /^\non:\n {2}workflow_dispatch:\n/)
  assert.doesNotMatch(on, /push|pull_request|schedule|workflow_call|workflow_run/)
  assert.match(on, /upload:[\s\S]*type: boolean[\s\S]*default: false/)
  assert.match(job, /\npermissions:\n {2}contents: read\n/)
  assert.match(job, /if: github\.ref == 'refs\/heads\/main'/)
  assert.deepEqual([...job.matchAll(/environment: (.*)/g)].map(([, name]) => name), ['mobile-staging'])
  const steps = job.split(/\n {6}- /).slice(1)
  const at = (text) => steps.findIndex((step) => step.includes(text))
  assert.ok(at('eas-cli@') > 0 && at('eas-cli@') < at('fork/phone/look.mjs'), 'build, then look')
  assert.ok(at('fork/phone/look.mjs') < at(' submit '), 'look, then upload')
  assert.match(steps[at(' submit ')], /^name: .*\n {8}if: inputs\.upload\n/)
  // A secret is only in the step that needs it, and the build needs none of Apple.
  const holding = (name) => steps.flatMap((step, index) => (step.includes(`secrets.${name}`) ? [index] : []))
  assert.deepEqual(holding('EXPO_TOKEN'), [at('eas-cli@'), at(' submit ')])
  for (const name of ['ASC_UPLOAD_KEY', 'ASC_UPLOAD_KEY_ID', 'ASC_UPLOAD_ISSUER_ID']) assert.deepEqual(holding(name), [at(' submit ')], name)
  assert.match(steps[at('eas-cli@')], /--freeze-credentials/)
  assert.match(steps[at(' submit ')], /--no-auto-testflight-setup/)
  for (const step of steps) assert.doesNotMatch(step, /uses: (?!\S+@[0-9a-f]{40}\n)/, 'each action is fixed to one commit')
  assert.ok([...job.matchAll(/eas-cli@(\S+)/g)].every(([, version]) => version === cloud.cli.version))
})
test('only the folders of the phone app travel, and the licences are written there', skip, () => {
  const copy = mkdtempSync(path.join(tmpdir(), 'ikarus-cloud-'))
  try {
    mkdirSync(path.join(copy, 'mobile/ikarus'), { recursive: true })
    for (const file of ['mobile/package.json', 'mobile/ikarus/eas.json', 'mobile/ikarus/builds.json']) cpSync(path.join(tree, file), path.join(copy, file))
    const script = new URL('../cloud.mjs', import.meta.url).pathname
    assert.equal(spawnSync(process.execPath, [script, copy], { encoding: 'utf8' }).status, 0)
    assert.deepEqual(JSON.parse(readFileSync(path.join(copy, 'mobile/eas.json'), 'utf8')), cloud)
    const before = JSON.parse(readFileSync(path.join(tree, 'mobile/package.json'), 'utf8'))
    const after = JSON.parse(readFileSync(path.join(copy, 'mobile/package.json'), 'utf8'))
    assert.deepEqual(after, { ...before, scripts: { ...before.scripts, 'eas-build-post-install': 'node ikarus/cloud/licences.mjs ..' } })
    for (const file of ['licences.mjs', 'plist.mjs']) assert.equal(readFileSync(path.join(copy, 'mobile/ikarus/cloud', file), 'utf8'), read(`../${file}`))
    const places = ['src/main/index.ts', 'src/shared/a.ts', 'mobile/app.json', 'mobile/node_modules/a/b.js', 'mobile/ios/a', 'config/a.json', 'native/a', 'LICENSE', '.env', 'mobile/.env.local']
    for (const place of places) {
      mkdirSync(path.dirname(path.join(copy, place)), { recursive: true })
      if (place !== 'mobile/app.json') writeFileSync(path.join(copy, place), '')
    }
    // Git reads the list the same way as the program of Expo.
    spawnSync('git', ['init', '-q', copy])
    const left = spawnSync('git', ['-C', copy, '-c', `core.excludesFile=${path.join(copy, '.easignore')}`, 'check-ignore', '--no-index', '--stdin'], { input: places.join('\n'), encoding: 'utf8' })
    assert.equal(left.status, 0, left.stderr)
    assert.deepEqual(left.stdout.trim().split('\n'), ['src/main/index.ts', 'mobile/node_modules/a/b.js', 'mobile/ios/a', 'native/a', '.env', 'mobile/.env.local'])
  } finally {
    rmSync(copy, { recursive: true })
  }
})
