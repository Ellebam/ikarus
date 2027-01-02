// The signatures of the app: node --test fork/test/sign.test.mjs
// The app of these tests is made of one tiny program of our own. Codesign is only on a Mac, so the other half of them runs there.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { appendFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, before, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const list = JSON.parse(readFileSync(join(fork, 'mac/sign.json'), 'utf8'))
const brand = JSON.parse(readFileSync(join(fork, 'brand.json'), 'utf8'))
const mac = process.platform === 'darwin'
const root = mkdtempSync(join(tmpdir(), 'ikarus-sign-'))
after(() => rmSync(root, { recursive: true }))

const run = (...args) => {
  const { status, stderr } = spawnSync(process.execPath, [join(fork, 'mac/sign.mjs'), ...args], { encoding: 'utf8' })
  return { status, lines: stderr.trim().split('\n') }
}
const codesign = (...args) => execFileSync('/usr/bin/codesign', args, { stdio: 'pipe' })
const info = (id, name) => `<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>${id}</string><key>CFBundleExecutable</key><string>${name}</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>\n`
const OURS = '=! anchor apple'

/** An app with a program at each place of the list, and nothing signed. */
function plain(app, tool) {
  for (const { path, program } of list.sign) {
    const name = program ?? basename(path || 'Ikarus.app').replace(/\.(app|framework)$/, '')
    const place = join(app, path)
    const put = (to) => {
      mkdirSync(dirname(to), { recursive: true })
      cpSync(tool, to)
    }
    if (path.endsWith('.framework')) {
      put(join(place, 'Versions/A', name))
      mkdirSync(join(place, 'Versions/A/Resources'), { recursive: true })
      writeFileSync(join(place, 'Versions/A/Resources/Info.plist'), info(`test.${name.replaceAll(' ', '')}`, name))
      for (const [link, to] of [['Versions/Current', 'A'], [name, `Versions/Current/${name}`], ['Resources', 'Versions/Current/Resources']]) symlinkSync(to, join(place, link))
    } else if (path === '' || path.endsWith('.app')) {
      put(join(place, 'Contents/MacOS', name))
      const own = path === '' || name === 'Ikarus Agents' ? brand.id : `${brand.id}.${name.replace(/[^a-z]/gi, '')}`
      writeFileSync(join(place, 'Contents/Info.plist'), info(own, name))
    } else put(place)
  }
  writeFileSync(join(app, 'Contents/Resources/text.txt'), 'text')
  return app
}
let count = 0
const copy = (from) => {
  const to = join(root, `${count++}`, 'Ikarus.app')
  cpSync(from, to, { recursive: true, verbatimSymlinks: true })
  return to
}

const bare = join(root, 'bare/Ikarus.app')
const good = join(root, 'good/Ikarus.app')
before(() => {
  const tool = join(root, 'tool')
  if (mac) {
    writeFileSync(`${tool}.c`, 'int main(void) { return 0; }\n')
    execFileSync('/usr/bin/clang', ['-Wl,-no_adhoc_codesign', '-o', tool, `${tool}.c`])
  } else writeFileSync(tool, Buffer.from('cffaedfe00000000', 'hex'))
  plain(bare, tool)
  if (!mac) return
  cpSync(bare, good, { recursive: true, verbatimSymlinks: true })
  assert.deepEqual(run('sign', good, '-', '--trial'), { status: 0, lines: [''] })
})

test('a program that the list does not name stops the signing and the look at it', () => {
  const app = copy(bare)
  cpSync(join(app, 'Contents/MacOS/Ikarus'), join(app, 'Contents/Resources/helper.txt'))
  for (const what of ['sign', 'check']) assert.deepEqual(run(what, app, '-'), { status: 1, lines: ['Contents/Resources/helper.txt is a program, and fork/mac/sign.json does not name it'] })
})
test('a program of the list that the app does not have stops too', () => {
  const app = copy(bare)
  rmSync(join(app, 'Contents/MacOS/orca-socket-owner'))
  assert.deepEqual(run('sign', app, '-'), { status: 1, lines: ['Contents/MacOS/orca-socket-owner is in fork/mac/sign.json, and the app does not have it'] })
})
test('a folder is never signed before the programs in it', () => {
  const own = join(root, 'fork')
  mkdirSync(join(own, 'mac'), { recursive: true })
  for (const path of ['brand.json', 'mac/sign.mjs']) cpSync(join(fork, path), join(own, path))
  const turned = { ...list, sign: [...list.sign.filter((one) => one.path.endsWith('Ikarus Agents.app')), ...list.sign.filter((one) => !one.path.endsWith('Ikarus Agents.app'))] }
  writeFileSync(join(own, 'mac/sign.json'), JSON.stringify(turned))
  const { status, stderr } = spawnSync(process.execPath, [join(own, 'mac/sign.mjs'), 'sign', bare, '-'], { encoding: 'utf8' })
  assert.equal(status, 1)
  assert.match(stderr, /orca-terminal-host lies in Contents\/Helpers\/Ikarus Agents\.app and must be signed before it/)
})
test('the right that turns off a safety of the Mac is only in the trial', () => {
  assert.doesNotMatch(JSON.stringify(list), /library-validation/)
})

const only = { skip: !mac && 'codesign is only on a Mac' }
/** Signs one program anew and closes everything around it again, so only this program is wrong. */
function wrong(app, path, ...args) {
  codesign('--force', '--sign', '-', ...args, join(app, path))
  for (const entry of list.sign) {
    if (entry.path !== '' && !path.startsWith(`${entry.path}/`)) continue
    codesign('--force', '--sign', '-', '--preserve-metadata=entitlements,flags,identifier', join(app, entry.path))
  }
}
const QUERY = 'Contents/Helpers/Ikarus Agents.app/Contents/MacOS/orca-process-query'

test('a signed app is right, with the rights of the trial or with the real ones', only, () => {
  assert.deepEqual(run('check', good, OURS, '--trial'), { status: 0, lines: [''] })
  const app = copy(bare)
  assert.equal(run('sign', app, '-').status, 0)
  assert.deepEqual(run('check', app, OURS), { status: 0, lines: [''] })
})
test('an app without signatures stops', only, () => {
  const { status, lines } = run('check', bare, OURS)
  assert.equal(status, 1)
  assert.ok(lines.includes('Ikarus.app has no signature'))
  assert.ok(lines.includes(`${QUERY} has no signature`))
})
test('a signature of the trial never passes as a real one', only, () => {
  const { status, lines } = run('check', good, OURS)
  assert.equal(status, 1)
  assert.ok(lines.includes('Ikarus.app has rights that the list does not give: com.apple.security.cs.disable-library-validation'))
  assert.ok(run('check', good, '=anchor apple', '--trial').lines.includes(`${QUERY} is signed with another certificate`))
})
test('one wrong helper in a right app stops, and only this one is named', only, () => {
  let app = copy(good)
  wrong(app, QUERY)
  assert.deepEqual(run('check', app, OURS, '--trial'), { status: 1, lines: [`${QUERY} is signed without the protected runtime`] })
  app = copy(good)
  const file = join(root, 'more.plist')
  writeFileSync(file, '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict><key>com.apple.security.get-task-allow</key><true/></dict></plist>\n')
  wrong(app, QUERY, '--options', 'runtime', '--entitlements', file)
  assert.deepEqual(run('check', app, OURS, '--trial'), { status: 1, lines: [`${QUERY} has rights that the list does not give: com.apple.security.get-task-allow`] })
  app = copy(good)
  wrong(app, 'Contents/MacOS/orca-notification-status', '--options', 'runtime', '--identifier', 'other')
  assert.deepEqual(run('check', app, OURS, '--trial'), { status: 1, lines: ['Contents/MacOS/orca-notification-status calls itself other'] })
  app = copy(good)
  wrong(app, 'Contents/Resources/bin/orca-sidecar', '--options', 'runtime')
  assert.match(run('check', app, OURS, '--trial').lines.join(), /^Contents\/Resources\/bin\/orca-sidecar lacks rights of the list: [^,]*automation/)
})
test('the report has one line for each program and stops at nothing', only, () => {
  const report = (app) => {
    const { status, stdout } = spawnSync(process.execPath, [join(fork, 'mac/sign.mjs'), 'report', app], { encoding: 'utf8' })
    assert.equal(status, 0)
    return stdout.trim().split('\n')
  }
  const lines = report(good)
  assert.equal(lines.length, list.sign.length)
  assert.match(lines.at(-1), new RegExp(`^Ikarus\\.app: ${brand.id}, adhoc,runtime, no authority, \\d+ rights$`))
  assert.deepEqual([...new Set(report(bare).map((line) => line.replace(/^.*: /, '')))], ['no signature'])
})
test('a file changed after the signing stops, also one that is no program', only, () => {
  let app = copy(good)
  appendFileSync(join(app, 'Contents/Resources/text.txt'), 'more')
  assert.ok(run('check', app, OURS, '--trial').lines.includes('the seal of the app is broken'))
  app = copy(good)
  appendFileSync(join(app, 'Contents/Resources/bin/orca-sidecar'), 'more')
  assert.ok(run('check', app, OURS, '--trial').lines.includes('Contents/Resources/bin/orca-sidecar was changed after it was signed, or its signature is broken'))
})
