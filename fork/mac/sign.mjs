// Signs each program of the packed app from the inside out, and looks at each signature.
//   node fork/mac/sign.mjs sign <app> <identity> [--keychain <file>] [--trial]
//   node fork/mac/sign.mjs check <app> <rule for the certificate> [--trial]
//   node fork/mac/sign.mjs report <app>   says what each signature holds and judges nothing
// fork/mac/sign.json names every program with its rights. It starts nothing of the app and only calls codesign of the Mac.
import { execFileSync, spawnSync } from 'node:child_process'
import { closeSync, mkdtempSync, openSync, readdirSync, readFileSync, readSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const LIST = JSON.parse(readFileSync(join(here, 'sign.json'), 'utf8'))
const BRAND = JSON.parse(readFileSync(join(here, '..', 'brand.json'), 'utf8'))
/** An invented certificate has no team, and without a team a program may not load its own parts. Only the trial gets this right. */
const TRIAL = 'com.apple.security.cs.disable-library-validation'
const STARTS = new Set(['cffaedfe', 'cefaedfe', 'feedfacf', 'feedface', 'cafebabe', 'cafebabf', 'bebafeca', 'bfbafeca'])

/** The file with the code of an entry: the entry itself, or the program inside the folder that is signed as one. */
function program({ path, program: name }) {
  const own = name ?? basename(path || `${BRAND.name}.app`).replace(/\.(app|framework)$/, '')
  if (path.endsWith('.framework')) return `${path}/Versions/A/${own}`
  return path === '' || path.endsWith('.app') ? `${path && `${path}/`}Contents/MacOS/${own}` : path
}
const rights = (entry, trial) => [...LIST.rights[entry.rights], ...(trial && entry.rights === 'app' ? [TRIAL] : [])].sort()

function programs(root, folder = '') {
  return readdirSync(join(root, folder), { withFileTypes: true }).flatMap((entry) => {
    const path = folder ? `${folder}/${entry.name}` : entry.name
    if (entry.isDirectory()) return programs(root, path)
    if (!entry.isFile()) return []
    const start = Buffer.alloc(4)
    const file = openSync(join(root, path), 'r')
    readSync(file, start, 0, 4, 0)
    closeSync(file)
    return STARTS.has(start.toString('hex')) ? [path] : []
  })
}

/** The list and the app must name the same programs, and nothing may be signed before what lies in it. */
function compare(app) {
  const found = new Set(programs(app))
  const named = LIST.sign.map(program)
  const problems = [
    ...[...found].filter((path) => !named.includes(path)).map((path) => `${path} is a program, and fork/mac/sign.json does not name it`),
    ...named.filter((path) => !found.has(path)).map((path) => `${path} is in fork/mac/sign.json, and the app does not have it`),
    ...LIST.sign.flatMap((entry, at) => LIST.sign.slice(at + 1).filter((later) => entry.path === '' || later.path.startsWith(`${entry.path}/`)).map((later) => `${later.path} lies in ${entry.path || 'the app'} and must be signed before it`))
  ]
  if (problems.length) throw new Error(problems.join('\n'))
}

function sign(app, identity, { trial, keychain }) {
  const folder = mkdtempSync(join(tmpdir(), 'ikarus-rights-'))
  try {
    for (const entry of LIST.sign) {
      const args = ['--force', '--sign', identity, '--options', 'runtime', trial ? '--timestamp=none' : '--timestamp']
      if (keychain) args.push('--keychain', keychain)
      if (entry.id === 'app') args.push('--identifier', BRAND.id)
      const keys = rights(entry, trial)
      if (keys.length) {
        const file = join(folder, 'rights.plist')
        writeFileSync(file, `<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict>${keys.map((key) => `<key>${key}</key><true/>`).join('')}</dict></plist>\n`)
        args.push('--entitlements', file)
      }
      execFileSync('/usr/bin/codesign', [...args, join(app, entry.path)], { stdio: ['ignore', 'ignore', 'inherit'] })
    }
  } finally {
    rmSync(folder, { recursive: true })
  }
  console.log(`${LIST.sign.length} programs signed`)
}

/** Everything that is wrong with one signature, in plain sentences. */
function faults(app, entry, rule, trial) {
  const path = join(app, entry.path)
  const name = entry.path || `${BRAND.name}.app`
  const run = (...args) => spawnSync('/usr/bin/codesign', [...args, path], { encoding: 'utf8' })
  const shown = run('--display', '--verbose=4')
  if (shown.status !== 0) return [`${name} has no signature`]
  const problems = []
  const valid = run('--verify', '--strict', '--all-architectures')
  if (valid.status !== 0) problems.push(`${name} was changed after it was signed, or its signature is broken`)
  else if (run('--verify', '--strict', '--all-architectures', '-R', rule).status !== 0) problems.push(`${name} is signed with another certificate`)
  if (!/^CodeDirectory .*flags=0x[0-9a-f]+\([^)]*\bruntime\b/m.test(shown.stderr)) problems.push(`${name} is signed without the protected runtime`)
  const id = /^Identifier=(.*)$/m.exec(shown.stderr)?.[1]
  if (entry.id === 'app' || entry.path === '' ? id !== BRAND.id : entry.path.endsWith('.app') && id !== BRAND.id && !id?.startsWith(`${BRAND.id}.`)) problems.push(`${name} calls itself ${id}`)
  const xml = run('--display', '--entitlements', '-', '--xml').stdout
  const dict = xml ? JSON.parse(execFileSync('/usr/bin/plutil', ['-convert', 'json', '-o', '-', '-'], { input: xml, encoding: 'utf8' })) : {}
  const has = Object.entries(dict).map(([key, value]) => (value === true ? key : `${key}=${JSON.stringify(value)}`)).sort()
  const wanted = rights(entry, trial)
  const more = has.filter((key) => !wanted.includes(key))
  const less = wanted.filter((key) => !has.includes(key))
  if (more.length) problems.push(`${name} has rights that the list does not give: ${more.join(', ')}`)
  if (less.length) problems.push(`${name} lacks rights of the list: ${less.join(', ')}`)
  return problems
}

function report(app) {
  for (const entry of LIST.sign) {
    const show = (...args) => spawnSync('/usr/bin/codesign', ['--display', ...args, join(app, entry.path)], { encoding: 'utf8' })
    const { status, stderr } = show('--verbose=4')
    const one = (pattern) => pattern.exec(stderr)?.[1]
    const said = status === 0 ? [one(/^Identifier=(.*)$/m), one(/^CodeDirectory .*flags=0x[0-9a-f]+\(([^)]*)\)/m) ?? 'no flags', one(/^Authority=(.*)$/m) ?? 'no authority', `${show('--entitlements', '-', '--xml').stdout.split('<key>').length - 1} rights`].join(', ') : 'no signature'
    console.log(`${entry.path || `${BRAND.name}.app`}: ${said}`)
  }
}

function check(app, rule, { trial }) {
  const problems = LIST.sign.flatMap((entry) => faults(app, entry, rule, trial))
  // The seal of the whole app also covers the files that are no programs.
  if (spawnSync('/usr/bin/codesign', ['--verify', '--deep', '--strict', app]).status !== 0) problems.push('the seal of the app is broken')
  if (problems.length) throw new Error(problems.join('\n'))
  console.log(`${LIST.sign.length} signatures are right`)
}

try {
  const args = process.argv.slice(2)
  const trial = args.includes('--trial')
  const at = args.indexOf('--keychain')
  const keychain = at < 0 ? undefined : args.splice(at, 2)[1]
  const [what, folder, value, ...rest] = args.filter((one) => one !== '--trial')
  if (!['sign', 'check', 'report'].includes(what) || !folder || !value !== (what === 'report') || rest.length || (at >= 0 && !keychain)) throw new Error('usage: node fork/mac/sign.mjs sign <app> <identity> [--keychain <file>] [--trial] | check <app> <rule for the certificate> [--trial] | report <app>')
  const app = resolve(folder)
  if (what !== 'report') compare(app)
  if (what === 'report') report(app)
  else if (what === 'sign') sign(app, value, { trial, keychain })
  else check(app, value, { trial })
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
