// A person who paired a second computer with the server. Some steps are for the owner alone and not for a command line.
import { createRequire } from 'node:module'
const nacl = createRequire(import.meta.url)('/srv/version/tweetnacl')
const bytes = (text) => new Uint8Array(Buffer.from(text, 'base64'))
const text = (data) => Buffer.from(data).toString('base64')

/** Asks with the link that `pair` printed and gives the answer. */
export function owner(link, method, params) {
  const offer = JSON.parse(Buffer.from(new URL(link).searchParams.get('code') ?? new URL(link).hash.slice(1), 'base64url').toString())
  const keys = nacl.box.keyPair()
  const shared = nacl.box.before(bytes(offer.publicKeyB64), keys.secretKey)
  const close = (message) => {
    const nonce = nacl.randomBytes(24)
    return text(Buffer.concat([nonce, nacl.box.after(Buffer.from(JSON.stringify(message)), nonce, shared)]))
  }
  const open = (frame) => {
    const data = bytes(frame)
    return JSON.parse(Buffer.from(nacl.box.open.after(data.subarray(24), data.subarray(0, 24), shared)).toString())
  }
  return new Promise((done) => {
    const socket = new WebSocket(offer.endpoint)
    const end = (answer) => (clearTimeout(late), socket.close(), done(answer))
    const late = setTimeout(() => end({ ok: false, error: 'no answer' }), 20000)
    socket.onerror = () => end({ ok: false, error: 'no connection' })
    socket.onopen = () => socket.send(JSON.stringify({ type: 'e2ee_hello', publicKeyB64: text(keys.publicKey) }))
    socket.onmessage = ({ data }) => {
      if (data.startsWith('{')) return socket.send(close({ type: 'e2ee_auth', deviceToken: offer.deviceToken }))
      const answer = open(data)
      if (answer.type === 'e2ee_authenticated') socket.send(close({ id: 'owner', deviceToken: offer.deviceToken, method, params }))
      else if (answer.id === 'owner' || answer.type) end(answer)
    }
  })
}
