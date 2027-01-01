// Where Ikarus listens for other computers: one private address, one port, never one of Orca.
import { BlockList, createServer, isIP } from 'node:net'
import { networkInterfaces } from 'node:os'
import { BRAND } from '#shared/ikarus/brand'
import type { RuntimeTransportMetadata } from '#shared/remote-runtime/bootstrap/runtime-bootstrap'
import type { RpcTransport } from '../runtime/rpc/transport'
import {
  classifyNetworkSource,
  normalizeSourceAddress
} from '../runtime/rpc/transports/websocket/source-admission/network-source-class'

/** No computer has this address. An empty one would let Orca choose, and it would take all addresses. */
const NO_ADDRESS = '0.0.0.1'
const AGAIN_MS = 5_000
/** The usual port of Orca, the ones it moves to, and the same again for its servers on other computers. */
const PORTS_OF_ORCA = { first: 6768, last: 6831 }

/** Orca ends its whole start when a port is taken. Ours goes on with the local connection. */
export const TAKEN_PORT_STOPS_ALL: boolean = false

/** Shown in the answer to a pairing too, so it is kept until we listen. */
let sentence: string | null = null
let tried = { host: NO_ADDRESS, port: 0 }

class NoListener extends Error {
  readonly forGood: boolean

  constructor(why: string, forGood: boolean) {
    super(why)
    this.forGood = forGood
  }
}

/** The address of Tailscale. Others use its range too, so the adapter must be the one of Tailscale. */
function tailscaleAddress(): string | undefined {
  for (const [name, addresses = []] of Object.entries(networkInterfaces())) {
    const theirs =
      /^tailscale/i.test(name) ||
      addresses.some(({ address }) => address.toLowerCase().startsWith('fd7a:115c:a1e0:'))
    const found = addresses.find(
      ({ address, family }) => family === 'IPv4' && classifyNetworkSource(address) === 'tailnet'
    )
    if (theirs && found) {
      return found.address
    }
  }
  return undefined
}

/** Looked up at each use, because the private network may come up after the app. */
export function ownBindHost(asked: string | undefined): string {
  return asked || process.env.IKARUS_BIND_ADDRESS?.trim() || tailscaleAddress() || NO_ADDRESS
}

/** Every socket for other computers passes here before it is opened. */
export function assertOwnPlace(host: string, port: number): void {
  tried = { host, port }
  if (host === NO_ADDRESS) {
    throw new NoListener('this computer has no address of Tailscale right now', false)
  }
  const address = normalizeSourceAddress(host)
  const kind = classifyNetworkSource(host)
  if (address === null || kind === null || kind === 'public') {
    throw new NoListener(`${host} is not one private address`, true)
  }
  if (port >= PORTS_OF_ORCA.first && port <= PORTS_OF_ORCA.last) {
    throw new NoListener(`port ${port} belongs to Orca`, true)
  }
  if (kind === 'loopback') {
    return
  }
  const wanted = new BlockList()
  wanted.addAddress(address, isIP(address) === 6 ? 'ipv6' : 'ipv4')
  const here = Object.values(networkInterfaces()).flatMap((addresses) => addresses ?? [])
  if (!here.some((one) => wanted.check(one.address, one.family === 'IPv6' ? 'ipv6' : 'ipv4'))) {
    throw new NoListener(`this computer does not have the address ${host} right now`, false)
  }
}

export const whyNotListening = (): string | null => sentence

type Later = { stopped: boolean; timer?: NodeJS.Timeout; running?: Promise<void> }
const waiting = new WeakMap<object, Later>()

type Listener<Registry> = {
  start: (registry: Registry) => Promise<{ transport: RpcTransport; endpoint: string }>
}

function say(error: unknown): boolean {
  const code = error instanceof Error && 'code' in error ? error.code : undefined
  const taken = code === 'EADDRINUSE' || code === 'pinned_port_unavailable'
  const why =
    error instanceof NoListener
      ? error.message
      : taken
        ? `another program uses port ${tried.port} on ${tried.host}`
        : error instanceof Error
          ? error.message
          : String(error)
  const forGood = error instanceof NoListener && error.forGood
  const next = `${BRAND.name} does not listen for other computers, because ${why}${forGood ? '' : `, and it tries again every ${AGAIN_MS / 1000} seconds`}.`
  if (next !== sentence) {
    sentence = next
    console.error(next)
  }
  return forGood
}

/** Opens and closes the place once. The real start speaks each time, so it only runs when it can work. */
async function free(host: string, port: number): Promise<void> {
  assertOwnPlace(host, port)
  const probe = createServer()
  await new Promise<void>((resolve, reject) => {
    probe.once('error', reject)
    probe.listen({ host, port, exclusive: true }, resolve)
  })
  await new Promise((resolve) => probe.close(resolve))
}

/** After a failed start the local connection works on, and this tries until the place is there or the app stops. */
export function listenLater<Registry>(
  host: {
    listener: Listener<Registry> & { bindHost: () => string }
    metadata: { write: () => void }
  },
  registry: Registry,
  lists: { active: RpcTransport[]; published: RuntimeTransportMetadata[] },
  error: unknown
): void {
  if (say(error)) {
    return
  }
  const later: Later = { stopped: false }
  const { port } = tried
  const attempt = async (): Promise<void> => {
    try {
      await free(host.listener.bindHost(), port)
      if (later.stopped) {
        return
      }
      const { transport, endpoint } = await host.listener.start(registry)
      // The lists are the ones in use, so a stop that waits for us closes this one too.
      lists.active.push(transport)
      lists.published.push({ kind: 'websocket', endpoint })
      sentence = null
      console.error(`${BRAND.name} listens on ${endpoint}.`)
      host.metadata.write()
    } catch (failed) {
      if (sentence !== null) {
        if (!say(failed)) {
          plan()
        }
      } else {
        console.error('[runtime] The new address is not written down:', failed)
      }
    }
  }
  const plan = (): void => {
    if (!later.stopped) {
      later.timer = setTimeout(() => (later.running = attempt()), AGAIN_MS)
    }
  }
  waiting.set(host, later)
  plan()
}

/** Waits for a try that runs right now, so its socket is closed with the others. */
export async function stopListeningLater(host: object): Promise<void> {
  const later = waiting.get(host)
  if (later) {
    later.stopped = true
    clearTimeout(later.timer)
    await later.running
  }
}
