// Holds the addresses in the code of the changed release against our list: IKARUS_TREE=<changed release> node --test fork/test/calls.test.mjs
// After the build it reads the built programs too, with the packages in them. What a release puts together while it runs, only calls.mjs sees.
// After a new release: node fork/test/calls.test.mjs --write <changed release>, then look at each line that is new in calls-links.json.
import assert from 'node:assert/strict'
import { copyFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { pathToFileURL } from 'node:url'
import { callIsOff } from '../own/src/shared/ikarus/keep-calls-home.ts'

const beside = (name) => new URL(name, import.meta.url)
const { calls } = JSON.parse(readFileSync(beside('../calls.json'), 'utf8'))
const LINKS = beside('calls-links.json')
const WHERE = ['src', 'packages', 'native', 'resources', 'out/main', 'out/preload', 'out/cli', 'out/renderer']
const SKIP = /(^|\/)(node_modules|target|\.build|dist|locales|i18n|__tests__|__fixtures__|Tests|tests?|testing|playground|[\w-]+-eval|ikarus)(\/|$)|[.-](test|spec|fixtures?|stories)[.-]|test-support/i
const CODE = /\.([cm]?[jt]sx?|rs|swift|sh|ps1|cmd|html|py|json|toml)$/
const COMMENT = /^\s*(\/\/|\/?\*|#(?!!)|<!--)/
const ENDS = 'com|dev|org|net|io|ai|cn|co'
// Names kept for examples and for the own computer never lead outside.
const NOWHERE = /(^|\.)(example|test|invalid|local|localhost|internal)$|(^|\.)example\.(com|org|net)$/
const EXAMPLES = /^github\.com\/(acme|owner|user)\b/
const GIT_HOSTS = /^((www|api|raw|codeload|objects)\.)?github(usercontent)?\.com$/

function* files(tree, place) {
  for (const entry of readdirSync(path.join(tree, place), { withFileTypes: true })) {
    const inner = `${place}/${entry.name}`
    if (SKIP.test(inner.replace(/^out\//, ''))) continue
    if (entry.isDirectory()) yield* files(tree, inner)
    else if (entry.isFile() && CODE.test(inner)) yield inner
  }
}

/** Each name in a text, at GitHub with owner and project. */
export function addresses(text) {
  const found = new Set()
  const code = text.split('\n').filter((line) => line.length > 2000 || !COMMENT.test(line)).join('\n')
  const whole = /(?:https?|wss?|git|ssh):\/\/(?:[\w.-]+@)?([a-z0-9][a-z0-9.-]*\.[a-z]{2,})((?:\/[\w.@-]+)*)/gi
  const bare = new RegExp(`['"\`](?:git@)?((?:[a-z0-9][a-z0-9-]*\\.)+(?:${ENDS}))(?=['"\`/:])((?:[/:][\\w.@-]+)*)`, 'g')
  for (const pattern of [whole, bare]) {
    for (const [, name, rest] of code.matchAll(pattern)) {
      const host = name.toLowerCase()
      if (NOWHERE.test(host)) continue
      // At the makers each path counts, because a later release may fetch another file from a place that is only a link today.
      const deep = /stablyai/.test(rest) ? 6 : host === 'api.github.com' ? 3 : 2
      const steps = rest.split(/[/:]/).filter(Boolean).slice(0, deep)
      const address = GIT_HOSTS.test(host) ? [host, ...steps].join('/').replace(/\.(git)?$/, '') : host
      if (!EXAMPLES.test(address)) found.add(address)
    }
  }
  for (const [project] of code.matchAll(/\bstablyai\/[\w.-]+/g)) found.add(`github.com/${project.replace(/\.git$/, '')}`)
  return found
}

function read(tree) {
  const found = new Map()
  let count = 0
  for (const place of WHERE.filter((where) => existsSync(path.join(tree, where)))) {
    for (const file of files(tree, place)) {
      count++
      for (const one of addresses(readFileSync(path.join(tree, file), 'utf8'))) found.set(one, [...(found.get(one) ?? []), file])
    }
  }
  return { found, count }
}

const listed = calls.flatMap((call) => call.to)
// A project at GitHub that stands in the code is not one of the user, so the row for the user's projects does not cover it.
const isListed = (address) => callIsOff(listed.filter((to) => /\./.test(to) && (to.includes('/') || !(address.includes('/') && GIT_HOSTS.test(address.split('/')[0])))), `https://${address}`)
const unknown = (found, links) => [...found].filter(([one]) => !isListed(one) && !links.includes(one))

if (process.argv[2] === '--write') {
  const { found } = read(path.resolve(process.argv[3]))
  const links = unknown(found, []).map(([one]) => one).sort()
  writeFileSync(LINKS, `${JSON.stringify({ about: 'Addresses in the code that no program calls by itself: links that the user can open, names that are compared, forms, examples. Made by calls.test.mjs --write, and a person looks at each new line.', links }, null, 2)}\n`)
  console.log(`${links.length} links`)
} else {
  const tree = process.env.IKARUS_TREE
  const { links } = JSON.parse(readFileSync(LINKS, 'utf8'))
  test('each address in the code of the release is on the list', { skip: tree ? false : 'needs IKARUS_TREE' }, () => {
    const { found, count } = read(tree)
    assert.ok(count > 5000, `only ${count} files read, this is not the whole release`)
    assert.deepEqual(unknown(found, links).map(([one, where]) => `${one} in ${where[0]}`), [], 'new addresses, see the first lines of calls.test.mjs')
  })

  test('no program of the release uses a way out that the gate does not know', { skip: tree ? false : 'needs IKARUS_TREE' }, () => {
    const found = []
    for (const file of files(tree, 'src')) {
      const text = readFileSync(path.join(tree, file), 'utf8')
      if (/(from|require\(|import\(?)\s*['"](node:)?http2['"]|\bdns\w*\.(promises\.)?resolve|\bresolve(4|6|Any|Cname|Mx|Ns|Srv|Txt)\(|\bnew (dns\.)?Resolver\(/.test(text)) found.push(file)
    }
    assert.deepEqual(found, [], 'see the open points in calls.json')
  })

  test('an address is found however it is written', () => {
    const text = ["fetch('https://new.example-maker.dev/a')", 'const HOST = "api.maker.io"', 'new URL("wss://live.maker.dev")', "git('git@github.com:maker/tool.git')", "const REPO = 'stablyai/new-thing'", '// https://only.in-a-comment.dev', "'https://docs.example.com'"].join('\n')
    assert.deepEqual([...addresses(text)].sort(), ['api.maker.io', 'github.com/maker/tool', 'github.com/stablyai/new-thing', 'live.maker.dev', 'new.example-maker.dev'])
  })

  test('the list is whole and says one of three words', () => {
    for (const call of calls) {
      assert.ok(['allowed', 'ours', 'off'].includes(call.word), call.what)
      for (const key of ['what', 'when', 'program']) assert.ok(call[key]?.length > 3, `${key} of ${call.what}`)
      assert.ok(call.to.length > 0, call.what)
      if (call.word === 'ours') assert.match(call.variable ?? '', /^ORCA_[A-Z_]+$/, `variable of ${call.what}`)
    }
  })

  test('notices go to an address of our build and not to one in a variable', { skip: tree ? false : 'needs IKARUS_TREE' }, async () => {
    const room = mkdtempSync(path.join(tmpdir(), 'calls-'))
    writeFileSync(path.join(room, 'package.json'), '{"type":"module"}')
    copyFileSync(path.join(tree, 'src/shared/network/cloud-service-url.ts'), path.join(room, 'url.ts'))
    writeFileSync(path.join(room, 'push.ts'), readFileSync(path.join(tree, 'src/main/runtime/push/push-gateway-origin.ts'), 'utf8').replace('#shared/network/cloud-service-url', './url.ts'))
    const { resolvePushGatewayOrigin } = await import(pathToFileURL(path.join(room, 'push.ts')).href)
    rmSync(room, { recursive: true })
    const byUser = { ORCA_PUSH_GATEWAY_URL: 'https://push.set-by-user.net' }
    const off = calls.filter((call) => call.word === 'off').flatMap((call) => call.to)
    assert.ok(callIsOff(off, resolvePushGatewayOrigin(byUser, true)), 'without an address of ours it is the one of the makers, which the gate refuses')
    const mark = Symbol.for('ikarus.ours')
    globalThis[mark] = { ORCA_PUSH_GATEWAY_URL: 'https://push.ikarus-check.net' }
    assert.equal(resolvePushGatewayOrigin(byUser, true), 'https://push.ikarus-check.net')
    delete globalThis[mark]
  })
}
