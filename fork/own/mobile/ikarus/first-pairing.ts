import { Alert } from 'react-native'
import { loadHosts } from '../src/host-catalog/host-store'
import { firstPairing } from './privacy'
import type { PairingFailure } from '../src/pairing/pairing-failure'

export const notPaired: PairingFailure = {
  message: 'Nothing was paired.',
  details: null,
  canRetry: true
}

let agreed = false

/** Says it before the first computer is paired, and again until somebody agreed. */
export async function agreesToPair(): Promise<boolean> {
  const computers = await loadHosts().catch(() => [])
  if (agreed || computers.length > 0) {
    return true
  }
  agreed = await new Promise<boolean>((resolve) => {
    Alert.alert(firstPairing.title, firstPairing.text, [
      { text: 'Cancel', style: 'cancel', onPress: () => resolve(false) },
      { text: 'Pair', onPress: () => resolve(true) }
    ])
  })
  return agreed
}
