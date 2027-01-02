// The three builds of the phone app, read the way the build reads them: IKARUS_TREE=<changed release> node --test fork/phone/test/builds.test.mjs
import assert from 'node:assert/strict'
import { execFile, spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import test from 'node:test'

const tree = process.env.IKARUS_TREE
const needsTree = { skip: tree ? false : 'needs IKARUS_TREE' }
const mobile = tree && path.join(tree, 'mobile')

function settings(build) {
  const env = { PATH: process.env.PATH, ...(build && { IKARUS_PHONE_BUILD: build }) }
  const program = `const config = JSON.parse(require('fs').readFileSync('app.json', 'utf8')).expo
    process.stdout.write(JSON.stringify(require('./app.config.js')({ config })))`
  return spawnSync(process.execPath, ['-e', program], { cwd: mobile, env, encoding: 'utf8' })
}
const read = (build) => {
  const result = settings(build)
  assert.equal(result.status, 0, result.stderr)
  return JSON.parse(result.stdout)
}

const WANTED = {
  prod: ['Ikarus', 'ae.ikarus.mobile', 'ikarus', 'production'],
  staging: ['Ikarus Staging', 'ae.ikarus.mobile.staging', 'ikarus-staging', 'production'],
  dev: ['Ikarus Dev', 'ae.ikarus.mobile.dev', 'ikarus-dev', 'development']
}

for (const [build, [name, id, link, notices]] of Object.entries(WANTED)) {
  test(`${build} has its own name, id, link word, icon and right for notices`, needsTree, () => {
    const app = read(build)
    assert.equal(app.name, name)
    assert.equal(app.ios.bundleIdentifier, id)
    assert.equal(app.scheme, link)
    // The right for tests in a finished app loses every notice without an error.
    assert.equal(app.ios.entitlements['aps-environment'], notices)
    const plugin = app.plugins.find((entry) => entry[0] === 'expo-notifications')
    assert.equal(plugin[1].mode, notices)
    assert.ok(existsSync(path.join(mobile, app.ios.icon, 'icon.json')), 'the icon is there')
    assert.match(app.ios.icon, new RegExp(`ikarus/icons/${build}\\.icon$`))
  })
}

test('the three stand beside each other and beside Orca', needsTree, () => {
  const theirs = JSON.parse(readFileSync(path.join(mobile, 'app.json'), 'utf8')).expo
  const all = Object.keys(WANTED).map(read)
  for (const value of [(app) => app.name, (app) => app.ios.bundleIdentifier, (app) => app.scheme, (app) => app.ios.icon]) {
    assert.equal(new Set([...all, theirs].map(value)).size, 4)
  }
})

test('the phone draws the whole icon', () => {
  const picture = readFileSync(new URL('../../icon/icon.svg', import.meta.url), 'utf8')
  const cut = [...picture.matchAll(/<g [^>]*clip-path[^>]*>.*?<\/g>/gs)].map(([group]) => group)
  assert.ok(cut.length > 0, 'the drawing has parts that are cut to a shape')
  // The bands on the arms were missing on the home screen that way. Chrome and the program that packs the icon drew them.
  for (const group of cut) assert.doesNotMatch(group, /<use\b/, 'write the path itself into the part that is cut')
})
test('all three icons show the one picture of Ikarus on a colour of their own', needsTree, () => {
  const icons = Object.keys(WANTED).map((build) => path.join(mobile, `ikarus/icons/${build}.icon`))
  const source = readFileSync(new URL('../../icon/icon.svg', import.meta.url), 'utf8')
  const picture = source.split('\n').filter((line) => !line.includes('id="background"')).join('\n')
  assert.notEqual(picture, source, 'the background is a line of its own')
  for (const icon of icons) assert.equal(readFileSync(path.join(icon, 'Assets/logo.svg'), 'utf8'), picture, 'run fork/phone/icon.sh')
  assert.equal(new Set(icons.map((icon) => JSON.parse(readFileSync(path.join(icon, 'icon.json'), 'utf8')).fill.solid)).size, 3)
})
test('no build reads or fills the cache of the makers on the computer', needsTree, () => {
  for (const build of Object.keys(WANTED)) assert.equal(read(build).buildCacheProvider, undefined)
})
test('no build shares a word for links, and our name has its own ending in Turkish', needsTree, () => {
  for (const build of Object.keys(WANTED)) {
    const { plugins, locales } = read(build)
    assert.deepEqual(plugins.find(([name]) => name === 'expo-dev-client'), ['expo-dev-client', { addGeneratedScheme: false }])
    assert.doesNotMatch(JSON.stringify(locales.tr), /Ikarus['’]nın/)
    assert.match(JSON.stringify(locales.tr), /Ikarus['’]un/)
  }
})
test('every question for a right and every picture is ours, in each language', needsTree, () => {
  const theirs = JSON.parse(readFileSync(path.join(mobile, 'app.json'), 'utf8')).expo
  for (const build of Object.keys(WANTED)) {
    const app = read(build)
    const { plugins, ...rest } = app
    const named = plugins.filter((entry) => Array.isArray(entry)).map(([, options]) => options)
    const rules = JSON.stringify([rest, named]).replace(/"extraProguardRules":"[^"]*"/, '')
    assert.doesNotMatch(rules, /orca|stably/i)
    assert.deepEqual(Object.keys(app.locales), Object.keys(theirs.locales))
    for (const language of Object.values(app.locales)) assert.match(JSON.stringify(language), /Ikarus/)
    for (const question of Object.entries(app.ios.infoPlist).filter(([key]) => key.endsWith('UsageDescription'))) {
      assert.match(question[1], /Ikarus/, question[0])
    }
  }
})

test('a build says which one it is, and no answer about encryption is copied', needsTree, () => {
  for (const build of [undefined, 'production', 'Prod']) {
    const result = settings(build)
    assert.notEqual(result.status, 0, `${build} was taken`)
    assert.match(result.stderr, /IKARUS_PHONE_BUILD is dev, staging or prod/)
  }
  assert.ok(!('ITSAppUsesNonExemptEncryption' in read('prod').ios.infoPlist))
})

test('only the iPhone is built, without the files of the makers for Android', needsTree, () => {
  const app = read('prod')
  assert.deepEqual(app.platforms, ['ios'])
  assert.equal(app.android, undefined)
  assert.ok(!JSON.stringify(app.plugins).includes('plugins/android-'))
})

// Expo takes this entry out again in a step of the build that may run too early, and then it stays in the finished app.
test('no build looks for a computer of a developer', needsTree, async () => {
  const facts = await Promise.all(Object.keys(WANTED).map((build) => new Promise((done) => {
    const env = { ...process.env, IKARUS_PHONE_BUILD: build, EXPO_NO_TELEMETRY: '1', EXPO_OFFLINE: '1' }
    execFile(process.execPath, ['node_modules/expo/bin/cli', 'config', '--type', 'introspect', '--json'], { cwd: mobile, env, maxBuffer: 1 << 26 }, (error, out, text) => done({ build, error, out, text }))
  })))
  for (const { build, error, out, text } of facts) {
    assert.equal(error, null, text)
    const { infoPlist } = JSON.parse(out).ios
    assert.equal(infoPlist.CFBundleDisplayName, WANTED[build][0], 'the list of the finished app')
    assert.equal(infoPlist.NSBonjourServices, undefined, build)
  }
})

test('each build names the release, its tree, our commit and our changes', needsTree, () => {
  const { open, ...source } = JSON.parse(readFileSync(path.join(tree, 'src/shared/ikarus/source.json'), 'utf8'))
  for (const build of Object.keys(WANTED)) assert.deepEqual(read(build).ios.infoPlist.IkarusSource, { ...source, openFiles: open.length })
})
