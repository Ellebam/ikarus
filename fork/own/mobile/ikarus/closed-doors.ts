// Expo puts a fetch of its own in place when it loads, so it has to load before the guard.
import 'expo'
import { isTestServer, mayReachTestServers } from './own-servers'

// The makers of Orca own these names. github.com and Apple serve everybody, so there only their part is closed.
const MAKERS = /(^|\.)(orca\.dev|onorca\.dev|stably\.ai)$/i
const MAKERS_PART: Record<string, RegExp> = {
  'github.com': /^\/stablyai(\/|$)/i,
  'api.github.com': /^\/(repos|orgs|users)\/stablyai(\/|$)/i,
  'raw.githubusercontent.com': /^\/stablyai(\/|$)/i,
  'itunes.apple.com': /stably/i
}

const plain = (text: string): string => {
  try {
    return decodeURIComponent(text)
  } catch {
    return text
  }
}

/** Why the app does not call this address, or null when it may. */
export function refusal(address: string): string | null {
  let url: URL
  try {
    url = new URL(address)
  } catch {
    return null
  }
  const host = url.hostname.toLowerCase().replace(/\.$/, '')
  const part = plain(url.pathname).replace(/\/+/g, '/') + plain(url.search)
  if (MAKERS.test(host) || MAKERS_PART[host]?.test(part)) {
    return 'Ikarus does not call this address.'
  }
  return !mayReachTestServers && isTestServer(address) ? 'Only the dev build calls a test server.' : null
}

/** Stands in for a connection that is never opened. It reports its end as a failed call does. */
class ClosedSocket {
  readyState = 3
  binaryType = 'blob'
  onopen: unknown = null
  onmessage: unknown = null
  onerror: ((event: { message: string }) => void) | null = null
  onclose: ((event: { code: number; reason: string }) => void) | null = null

  constructor(
    readonly url: string,
    reason: string
  ) {
    setTimeout(() => {
      this.onerror?.({ message: reason })
      this.onclose?.({ code: 1006, reason })
    }, 0)
  }
  send(): void {}
  close(): void {}
}

type Doors = { fetch: typeof fetch; WebSocket: typeof WebSocket; XMLHttpRequest?: typeof XMLHttpRequest }

/** Every call of the app's own code goes through the first two. Nothing in the app uses the third, so it stays closed. */
export function closeDoors(doors: Doors): void {
  const { fetch: call, WebSocket: Socket } = doors
  doors.fetch = (input, init) => {
    const reason = refusal(input instanceof Request ? input.url : String(input))
    if (reason) {
      return Promise.reject(new TypeError(reason))
    }
    // The phone follows a redirect by itself, and then nobody looks at the next address. No call of the app needs one.
    const redirect = init?.redirect === 'manual' ? 'manual' : 'error'
    return call(input, { ...init, redirect })
  }
  if (doors.XMLHttpRequest) {
    doors.XMLHttpRequest.prototype.open = () => {
      throw new TypeError('Ikarus calls only with fetch.')
    }
  }
  doors.WebSocket = new Proxy(Socket, {
    construct: (target, args) => {
      const reason = refusal(String(args[0]))
      return reason ? new ClosedSocket(String(args[0]), reason) : Reflect.construct(target, args)
    }
  })
}

closeDoors(globalThis)
