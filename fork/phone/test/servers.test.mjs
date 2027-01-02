// Only the dev build pairs with a server on its own computer or with a test server. Runs the pairing code of the release.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { builds, release, tree } from './release.mjs'

const kind = process.env.IKARUS_TEST_BUILD

if (!kind) {
  // The app reads its id once at the start, so each build gets a process of its own.
  for (const build of Object.keys(builds)) {
    test(`the ${build} build and test servers`, { skip: tree ? false : 'needs IKARUS_TREE' }, () => {
      const { NODE_TEST_CONTEXT: _, ...env } = process.env
      execFileSync(process.execPath, ['--test', '--test-reporter=tap', fileURLToPath(import.meta.url)], {
        env: { ...env, IKARUS_TEST_BUILD: build },
        encoding: 'utf8'
      })
    })
  }
} else {
  const open = release(kind)
  const load = (name) => open(`src/pairing/${name}`)
  const { parsePairingCode, extractPairingCodeFromUrl } = await load('pairing.ts')
  const { planDirectPairingCandidate } = await load('pairing-direct-candidate.ts')
  const dev = kind === 'dev'

  const relay = (host) => ({
    v: 1, directorUrl: `https://${host}`, cellUrl: 'https://cell.ikarus.ae', assignmentEpoch: 1, relayHostId: 'a'.repeat(16),
    inviteToken: 'b'.repeat(43), inviteExpiresAt: Date.now() + 60_000, e2eeFraming: 2
  })
  const pairs = (endpoint, host) => {
    const offer = { v: 2, endpoint, deviceToken: 'made-up', publicKeyB64: Buffer.alloc(32, 7).toString('base64'), ...(host && { relay: relay(host) }) }
    return parsePairingCode(`orca://pair?code=${Buffer.from(JSON.stringify(offer)).toString('base64url')}`) !== null
  }

  test('a computer in the own network pairs in every build', () => {
    for (const endpoint of ['ws://192.168.1.20:6768', 'ws://10.0.0.4:6768', 'wss://computer.tailnet.ts.net', 'ws://latest.ikarus.ae:6768']) {
      assert.equal(pairs(endpoint), true, endpoint)
    }
  })
  test('a server on the own computer and a test server pair only in dev', () => {
    for (const endpoint of ['ws://127.0.0.1:6768', 'ws://localhost:6768', 'ws://[::1]:6768', 'ws://127.9.9.9:1', 'ws://0.0.0.0:6768', 'ws://[::]:6768', 'ws://relay.test:6768', 'wss://a.example', 'ws://box.localhost:1']) {
      assert.equal(pairs(endpoint), dev, endpoint)
    }
  })
  test('another spelling of the own computer or of a test server pairs only in dev too', () => {
    for (const endpoint of [
      'ws://[::1%25lo0]:6768', 'ws://[::ffff:127.0.0.1]:6768', 'ws://[::ffff:0.0.0.0]:6768', 'ws://[::ffff:0.1.2.3]:6768', 'ws://0.1.2.3:6768', 'ws://2130706433:6768',
      '127.0.0.1:6768', 'localhost:6768', 'ws://localhost.localdomain:6768', 'ws://ip6-localhost:6768', 'wss://example.com', 'wss://a.example.org'
    ]) {
      assert.equal(pairs(endpoint), dev, endpoint)
    }
    for (const endpoint of ['ws://10.0.0.0:6768', 'ws://[fd00::1]:6768', 'ws://[::ffff:192.168.1.20]:6768', 'wss://myexample.com', 'ws://localhost-2.ts.net:1', 'ws://100.64.0.3:6768']) {
      assert.equal(pairs(endpoint), true, endpoint)
    }
  })
  test('a code with our own link word and with the one of Orca is read, another word is not', () => {
    const code = Buffer.from(JSON.stringify({ v: 2, endpoint: 'ws://192.168.1.20:6768', deviceToken: 'made-up', publicKeyB64: 'x' })).toString('base64url')
    for (const word of ['orca', ...Object.values(builds).map(({ link }) => link)]) {
      assert.notEqual(parsePairingCode(`${word}://pair?code=${code}`), null, word)
      assert.equal(extractPairingCodeFromUrl(`${word}://pair#${code}`), code, word)
    }
    for (const word of ['ikarus-other', 'xikarus', 'https']) assert.equal(parsePairingCode(`${word}://pair?code=${code}`), null, word)
  })
  test('over a relay only real addresses are called', () => {
    assert.equal(pairs('ws://127.0.0.1:6768', 'relay.ikarus.ae'), true, 'a computer without another address sends its own one')
    assert.equal(pairs('ws://192.168.1.20:6768', 'relay.test'), dev)
    assert.equal(pairs('ws://box.test:6768', 'relay.ikarus.ae'), dev)
    assert.equal(pairs('ws://127.0.0.1:6768', '[::ffff:0:0]:6868'), dev)
  })
  test('after a failed relay only dev calls the own computer', () => {
    const plan = planDirectPairingCandidate({
      offer: { endpoint: 'ws://127.0.0.1:6768', deviceToken: 'x', publicKeyB64: 'x' },
      relayOffer: true, connect: () => assert.fail('called at once'), options: {}, track: () => {}
    })
    assert.equal(plan.candidates.length, 0)
    assert.equal(plan.lastResort !== null, dev)
  })
}
