// The app calls no address of the makers of Orca, and outside dev no test server. Runs the guard that stands before all other code of the app.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { builds, release, tree } from './release.mjs'

const kind = process.env.IKARUS_TEST_BUILD

if (!kind) {
  for (const build of Object.keys(builds)) {
    test(`the ${build} build and its doors`, { skip: tree ? false : 'needs IKARUS_TREE' }, () => {
      const { NODE_TEST_CONTEXT: _, ...env } = process.env
      execFileSync(process.execPath, ['--test', '--test-reporter=tap', fileURLToPath(import.meta.url)], {
        env: { ...env, IKARUS_TEST_BUILD: build },
        encoding: 'utf8'
      })
    })
  }
} else {
  const called = []
  const redirects = []
  globalThis.fetchOfExpo = async (input, init) => (redirects.push(init?.redirect), void called.push(input instanceof Request ? input.url : String(input)))
  globalThis.XMLHttpRequest = class {
    open(_, url) {
      called.push(url)
    }
  }
  globalThis.fetch = () => assert.fail('the app calls with the fetch of Expo')
  globalThis.WebSocket = class {
    constructor(url) {
      called.push(url)
    }
  }
  await release(kind)('ikarus/closed-doors.ts')
  // Other code of the app loads Expo later, and then nothing may change any more.
  await import('expo')
  const passes = async (address) => {
    called.length = 0
    await fetch(address).catch((error) => assert.match(error.message, /^(Ikarus does not call|Only the dev build)/))
    return called.length === 1
  }
  const MAKERS = [
    'https://orca.dev/v1/feedback', 'https://www.orca.dev/download', 'https://ORCA.dev./x', 'https://login.onorca.dev/', 'https://relay.onorca.dev/v1', 'https://stably.ai',
    'https://api.github.com/repos/stablyai/orca/releases/latest', 'https://github.com/stablyai/orca', 'https://raw.githubusercontent.com/stablyai/orca/main/x',
    'https://itunes.apple.com/lookup?bundleId=com.stably.orca.mobile',
    // The same places, written in another way.
    'https://GitHub.com./stablyai/orca', 'https://github.com//stablyai/orca', 'https://github.com/%73tablyai/orca', 'https://github.com/x/../stablyai', 'https://api.github.com./repos//stablyai/orca',
    'https://raw.githubusercontent.com./stablyai/orca/main/x', 'https://itunes.apple.com./lookup?bundleId=com.%73tably.orca.mobile'
  ]
  const OTHERS = ['https://api.github.com/repos/someone/orca', 'https://github.com/%', 'https://itunes.apple.com/lookup?id=1&x=%', 'https://myorca.dev', 'https://orca.dev.ikarus.ae', 'http://192.168.1.20:6768/x', 'https://relay.ikarus.ae/v1/hosts']

  test('the guard is the first thing that the app loads', () => {
    const first = readFileSync(path.join(tree, 'mobile/index.js'), 'utf8').split('\n').find((line) => line.startsWith('import'))
    assert.equal(first, "import './ikarus/closed-doors'")
  })
  test('no call to the makers leaves the app', async () => {
    for (const address of MAKERS) assert.equal(await passes(address), false, address)
    assert.equal(await passes(new Request(MAKERS[0])), false)
    assert.equal(await passes(new URL(MAKERS[0])), false)
  })
  test('other addresses are called', async () => {
    for (const address of OTHERS) assert.equal(await passes(address), true, address)
  })
  test('only dev calls a test server', async () => {
    for (const address of ['http://127.0.0.1:1/x', 'http://localhost:1', 'http://localhost.:1', 'http://a.test']) assert.equal(await passes(address), kind === 'dev', address)
  })
  test('no answer sends the app on to an address that nobody looked at', async () => {
    redirects.length = 0
    for (const redirect of [undefined, 'follow', 'error', 'manual']) await fetch(OTHERS[0], { redirect })
    await fetch(new Request(OTHERS[0]))
    await fetch(OTHERS[0])
    assert.deepEqual(redirects, ['error', 'error', 'error', 'manual', 'error', 'error'])
  })
  test('the old way to call is closed, because it follows a redirect unseen', () => {
    called.length = 0
    for (const address of [MAKERS[0], OTHERS[0]]) assert.throws(() => new XMLHttpRequest().open('GET', address), /only with fetch/)
    assert.deepEqual(called, [])
  })
  test('a refused connection ends like a failed one and sends nothing', async () => {
    for (const address of ['wss://relay-c1.onorca.dev/v1', ...(kind === 'dev' ? [] : ['ws://127.0.0.1:6768'])]) {
      called.length = 0
      for (const open of [() => new WebSocket(address), () => Reflect.construct(WebSocket, [address, undefined, { headers: {} }])]) {
        const socket = open()
        const seen = []
        await new Promise((resolve, reject) => {
          // Without a limit an open connection would keep the test waiting for ever.
          setTimeout(() => reject(new Error(`${address} was not refused`)), 1000).unref()
          socket.onopen = () => assert.fail('opened')
          socket.onerror = () => seen.push('error')
          socket.onclose = (event) => resolve(seen.push(event.code))
        })
        assert.deepEqual(seen, ['error', 1006])
        socket.send('x')
      }
      assert.deepEqual(called, [])
    }
    new WebSocket('wss://relay.ikarus.ae/v1')
    assert.deepEqual(called, ['wss://relay.ikarus.ae/v1'])
  })
}
