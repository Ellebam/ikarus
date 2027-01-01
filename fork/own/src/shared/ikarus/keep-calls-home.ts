// Refuses each call to an address that the list in fork/calls.json names off. It stands in front of every program of Ikarus,
// so a call of a later release meets it too. The answer is the one of a computer without a network, which Orca knows.
type Any = any

/** Whether the address is on the list. An entry is a name, *.name, or a name and the start of a path with * for one step. */
export function callIsOff(off: readonly string[], address: string): boolean {
  let url: URL
  try {
    // Git also writes name:path and git@name:path.
    url = new URL(address.replace(/^(?:[\w.-]+@)?([\w.-]+):(?!\/\/)/, 'https://$1/'))
  } catch {
    return false
  }
  if (!/^(https?|wss?|ssh|git|git\+ssh):$/.test(url.protocol)) return false
  const name = url.hostname.toLowerCase().replace(/\.$/, '')
  const plain = (step: string): string => {
    try {
      return decodeURIComponent(step)
    } catch {
      return step
    }
  }
  const steps = url.pathname.split('/').map(plain).join('/').toLowerCase().split('/').filter(Boolean)
  return off.some((entry) => {
    const [host = '', ...start] = entry.toLowerCase().split('/')
    const fits = host.startsWith('*.') ? name === host.slice(2) || name.endsWith(host.slice(1)) : name === host
    // The last step may go on with a dot, as releases.atom does.
    return fits && start.every((step, n) => step === '*' ? steps[n] !== undefined : steps[n] === step || (n === start.length - 1 && steps[n]?.startsWith(`${step}.`)))
  })
}

export function keepCallsHome(off: readonly string[], { require, scope, electron, ours = {} }: { require: (name: string) => Any; scope: Any; electron?: Any; ours?: Record<string, string> }): void {
  const mark = Symbol.for('ikarus.callIsOff')
  if (Reflect.has(scope, mark)) return
  const isOff = (address: string): boolean => callIsOff(off, address)
  Object.defineProperty(scope, mark, { value: isOff })
  // The services of our build, by the variable from which Orca reads each one. What a user sets there does not count.
  Object.defineProperty(scope, Symbol.for('ikarus.ours'), { value: Object.freeze({ ...ours }) })
  const isName = (host: unknown): boolean => typeof host === 'string' && isOff(`https://${host}/`)
  const refusal = (host: string): Error =>
    Object.assign(new Error(`getaddrinfo ENOTFOUND ${host}, Ikarus does not call it`), { code: 'ENOTFOUND', errno: -3008, syscall: 'getaddrinfo', hostname: host })
  const http = require('node:http')
  const https = require('node:https')
  const net = require('node:net')
  const tls = require('node:tls')
  const dns = require('node:dns')

  const plainFetch = scope.fetch
  scope.fetch = async function fetch(input: Any, init?: Any) {
    const address = String(input?.url ?? input)
    if (isOff(address)) throw Object.assign(new TypeError('fetch failed'), { cause: refusal(new URL(address).hostname) })
    // A redirect stays inside fetch, and the socket below knows only its name. So each step is looked at where it is sent.
    const dispatcher = {
      dispatch: (step: Any, answer: Any): Any => {
        const next = `${step.origin}${step.path}`
        if (isOff(next)) throw refusal(new URL(next).hostname)
        return (init?.dispatcher ?? scope[Symbol.for('undici.globalDispatcher.1')]).dispatch(step, answer)
      }
    }
    return plainFetch.call(this, input, { ...init, dispatcher })
  }

  // Read at the first use, because Node loads a large part for it.
  const socketOfTheWeb = Object.getOwnPropertyDescriptor(scope, 'WebSocket')
  let guarded: Any
  if (socketOfTheWeb?.configurable) {
    Object.defineProperty(scope, 'WebSocket', {
      configurable: true,
      enumerable: false,
      get: () => {
        const Plain = socketOfTheWeb.get ? socketOfTheWeb.get.call(scope) : socketOfTheWeb.value
        // Port 1 is never opened, so the socket reports its error as for a computer without a network.
        return (guarded ??= Plain && new Proxy(Plain, { construct: (_, [address, ...more]) => new Plain(isOff(String(address)) ? 'ws://127.0.0.1:1/' : address, ...more) }))
      },
      set: (value) => (guarded = value)
    })
  }

  // Node goes its usual way and only the lookup of the name fails, so each caller sees what it knows.
  const unknown = (host: string) => ({
    host,
    hostname: host,
    lookup: (_host: string, _options: Any, done: (error: Error) => void) => process.nextTick(done, refusal(host))
  })

  // A socket is the last place that still knows the name. Redirects and web sockets come by here.
  const connect = net.Socket.prototype.connect
  net.Socket.prototype.connect = function (...words: Any[]) {
    const [first, second] = Array.isArray(words[0]) ? words[0] : words
    const options = first !== null && typeof first === 'object' ? first : { port: first, host: second }
    if (!isName(options.host)) return connect.apply(this, words)
    const ready = (Array.isArray(words[0]) ? words[0] : words).find((word: Any) => typeof word === 'function')
    return connect.call(this, { ...options, ...unknown(options.host) }, ready)
  }
  const secure = tls.connect
  tls.connect = function (...words: Any[]) {
    const options = words.find((word) => word !== null && typeof word === 'object')
    if (!isName(options?.servername)) return secure.apply(this, words)
    return secure.call(this, { ...options, socket: undefined, port: 443, ...unknown(options.servername) })
  }

  /** The address of a request with a path, also of one that goes through a proxy. */
  const target = (words: Any[], scheme: string): string => {
    const [first, second] = words
    const from = typeof first === 'string' ? new URL(first) : first
    const more = second !== null && typeof second === 'object' ? second : {}
    const read = (name: string): Any => more[name] ?? from?.[name]
    const path = String(more.path ?? from?.path ?? (from?.pathname ? from.pathname + (from.search ?? '') : '/'))
    if (String(read('method')).toUpperCase() === 'CONNECT') return `https://${path}/`
    if (/^https?:\/\//i.test(path)) return path
    return `${scheme}://${String(read('hostname') ?? read('host') ?? 'localhost')}${path}`
  }
  for (const [one, scheme] of [[http, 'http'], [https, 'https']] as const) {
    const plain = one.request
    const request = function (this: Any, ...words: Any[]): Any {
      const address = target(words, scheme)
      if (!isOff(address)) return plain.apply(this, words)
      const { hostname } = new URL(address)
      return plain.call(this, { ...unknown(hostname), agent: false })
    }
    one.request = request
    one.get = function (...words: Any[]) {
      const call = request.apply(this, words)
      call.end()
      return call
    }
  }
  const Plain = http.ClientRequest
  http.ClientRequest = new Proxy(Plain, {
    construct: (_, words) => (isOff(target(words, 'http')) ? http.request(...words) : Reflect.construct(Plain, words))
  })

  const lookup = dns.lookup
  dns.lookup = Object.assign(function (this: Any, host: string, ...words: Any[]) {
    if (!isName(host)) return lookup.call(this, host, ...words)
    process.nextTick(words.at(-1), refusal(host))
    return {}
  }, lookup)
  const later = dns.promises.lookup
  dns.promises.lookup = async (host: string, ...words: Any[]) => {
    if (isName(host)) throw refusal(host)
    return later(host, ...words)
  }

  // Orca starts some small workers from a text and not from a file, so the gate goes in front of that text.
  const threads = require('node:worker_threads')
  const Worker = threads.Worker
  threads.Worker = new Proxy(Worker, {
    construct: (_, [text, options, ...more], kind) => {
      const gate = `{${callIsOff}\n${keepCallsHome}\n${keepCallsHome.name}(${JSON.stringify(off)}, { require, scope: globalThis, ours: ${JSON.stringify(ours)} })}\n`
      return Reflect.construct(Worker, [options?.eval ? gate + text : text, options, ...more], kind === threads.Worker ? Worker : kind)
    }
  })

  if (typeof electron?.net?.request !== 'function') return
  // The browser engine has its own way out. Port 1 is one it never opens, so the request fails before it starts.
  const shut = 'http://127.0.0.1:1/'
  const { request, fetch } = electron.net
  electron.net.request = function (options: Any) {
    const address = typeof options === 'string' ? options : (options?.url ?? `${options?.protocol ?? 'http:'}//${options?.hostname ?? options?.host}${options?.path ?? '/'}`)
    return isOff(String(address)) ? request.call(electron.net, shut) : request.call(electron.net, options)
  }
  const held = (plain: Any) =>
    function (this: Any, input: Any, init?: Any) {
      const address = String(input?.url ?? input)
      return isOff(address) ? Promise.reject(Object.assign(new TypeError('fetch failed'), { cause: refusal(new URL(address).hostname) })) : plain.call(this, input, init)
    }
  if (fetch) electron.net.fetch = held(fetch)
  let first = true
  electron.app?.on('session-created', (session: Any) => {
    if (first) {
      first = false
      const shared = Object.getPrototypeOf(session)
      shared.fetch = held(shared.fetch)
    }
    // A page that the user opens in the browser tab has a session of its own and goes where he wants.
    if (/[\\/]Partitions[\\/]orca-browser/i.test(session.storagePath ?? '')) return
    const plain = session.webRequest.onBeforeRequest.bind(session.webRequest)
    let theirs: Any
    plain((details: Any, answer: Any) => {
      if (isOff(details.url)) answer({ cancel: true })
      else if (theirs) theirs(details, answer)
      else answer({})
    })
    // The engine knows one listener only, and a later one must not take the place of ours.
    session.webRequest.onBeforeRequest = (listener: Any, second?: Any) => {
      if (second !== undefined) throw new Error('Ikarus: a listener with a filter needs a look at keep-calls-home.ts')
      theirs = listener
    }
  })
}
