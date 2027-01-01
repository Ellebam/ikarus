// Stands for a phone. It reads a pairing offer and asks over the relay alone, with the relay
// client of the fetched Orca. Usage: bun phone.ts OFFER_FILE [HOLD_SECONDS]
import { readFileSync } from 'node:fs'
import { decodePairingOffer } from '#shared/remote-runtime/pairing/pairing'
import { NODE_RELAY_CLIENT_PLATFORM } from '#shared/remote-runtime/relay/client/node/node-relay-client-platform'
import { connectRelayRpcClient } from '#shared/remote-runtime/relay/client/relay-rpc-client'

const { result, as } = JSON.parse(readFileSync(process.argv[2], 'utf8'))
const offer = decodePairingOffer(result.pairingUrl ?? result.url ?? result.pairing?.url)
const hold = Number(process.argv[3] ?? 0) * 1000
const began = Date.now()
const say = (text: string) => console.log(text)
const client = connectRelayRpcClient({
  platform: NODE_RELAY_CLIENT_PLATFORM,
  // `as` names another computer, to try the credentials of one phone there.
  endpoint: { ...offer.relay!, ...as?.relay },
  credential: offer.relay!.inviteToken,
  expectedCredentialKind: 'invite',
  authCredential: { kind: 'token', deviceToken: offer.deviceToken },
  desktopPublicKeyB64: as?.publicKeyB64 ?? offer.publicKeyB64,
  requestTimeoutMs: 8000
}, { onClosed: (e: any) => say(`closed ${e?.code ?? e?.message}`) } as any)
let code = 1
do {
  try {
    await client.sendRequest('status.get', {})
    if (code) say('answered')
    code = 0
  } catch (error: any) {
    say(`failed after ${Math.round((Date.now() - began) / 1000)} s: ${error?.code ?? error?.message}`)
    code = hold && !code ? 0 : 1
    break
  }
  if (hold) await new Promise((done) => setTimeout(done, 1000))
} while (Date.now() - began < hold)
client.close()
process.exit(code)
