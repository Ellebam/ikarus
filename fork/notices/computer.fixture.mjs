// A computer with the real sender of Ikarus, and a list of all calls that it makes.
import { readFileSync } from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
export const at = (file) => pathToFileURL(path.join(tree, file)).href
// The packages of the server for notices are enough for the sender too.
const PACKAGES = at('cloud/apps/push/package.json')
registerHooks({
  resolve: (name, context, next) => {
    // The test hands in the way out itself, so the proxies of the app and their packages stay away.
    if (name === 'electron') return { url: 'data:text/javascript,export const ipcMain = { handle: () => {} }; export const BrowserWindow = {}', shortCircuit: true }
    if (name === './http-client') return { url: 'data:text/javascript,export const getMainHttpClient = null', shortCircuit: true }
    if (name.startsWith('#shared/')) return next(at(`src/shared/${name.slice(8)}.ts`), context)
    if (name === 'zod' || name === 'tweetnacl') return next(name, { ...context, parentURL: PACKAGES })
    return next(context.parentURL?.endsWith('.ts') && name.startsWith('.') ? `${name}.ts` : name, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts')
      ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
      : next(url, context)
})
const { default: nacl } = await import('tweetnacl')
const { DesktopPushService } = await import(at('src/main/runtime/push/desktop-push-service.ts'))
const { setBackendCloudFetch } = await import(at('src/main/network/main-session-fetch.ts'))
export const { resolvePushGatewayOrigin } = await import(at('src/main/runtime/push/push-gateway-origin.ts'))

/** Each call of a sender, as address and text. */
export const calls = []
setBackendCloudFetch(async (url, init) => {
  calls.push({ url, body: String(init?.body ?? '') })
  return await fetch(url, init)
})

export function computer(seed, gatewayUrl) {
  const { publicKey, secretKey } = nacl.box.keyPair.fromSecretKey(new Uint8Array(32).fill(seed))
  const devices = new Map([['phone', { deviceId: 'phone', scope: 'mobile' }]])
  const registry = {
    listDevices: () => [...devices.values()],
    getDevice: (id) => devices.get(id) ?? null,
    setPushRegistration: (id, pushRegistration) => Boolean(devices.set(id, { ...devices.get(id), pushRegistration: pushRegistration ?? undefined }))
  }
  const made = { registrar: null, tell: () => {} }
  const mobileNotifications = {
    setPushRegistrar: (registrar) => (made.registrar = registrar),
    onDispatched: (listener) => ((made.tell = listener), () => {})
  }
  const service = DesktopPushService.create({
    gatewayUrl,
    runtime: { parts: { events: { mobileNotifications } } },
    runtimeRpc: {
      getE2EEKeypair: () => ({ publicKey, secretKey, publicKeyB64: Buffer.from(publicKey).toString('base64') }),
      getDeviceRegistry: () => registry,
      getPushUnregisterOutbox: () => ({ pending: () => [], isUnreadable: () => false, enqueue: () => {}, remove: () => {} }),
      setOnPushUnregisterQueued: () => {}
    }
  })
  return Object.assign(made, { service, registry })
}
