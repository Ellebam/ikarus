import Constants from 'expo-constants'
import { isLoopbackAddress, isLoopbackEndpoint } from '#shared/network/loopback-address'
import { builds } from './builds.json'

/** Only the dev build may speak to a server on the computer it runs on, or to one with a name for tests. */
export const mayReachTestServers = Constants.expoConfig?.ios?.bundleIdentifier === builds.dev.id

// These endings belong to nobody (RFC 2606 and 6761), so a real computer never has one.
const TEST_NAME = /(^|\.)(test|example|invalid|localhost)\.?$/i

// "Any address" leads to the own computer when somebody calls it.
const UNSET = /^(0\.0\.0\.0|\[?::\]?)$/

function isTestServer(address: string): boolean {
  try {
    const { hostname } = new URL(address)
    return isLoopbackAddress(hostname) || UNSET.test(hostname) || TEST_NAME.test(hostname)
  } catch {
    return false
  }
}

type Offer = {
  readonly endpoint: string
  readonly relay?: { readonly directorUrl: string; readonly cellUrl: string } | undefined
}

/**
 * Takes a pairing code that leads to a real server, or any in the dev build. Over a relay the direct address may
 * be the computer's own one, because a computer without another address sends that, and it is then never called.
 */
export function onlyOwnServers<T extends Offer>(offer: T): T {
  const called = offer.relay ? [offer.relay.directorUrl, offer.relay.cellUrl] : []
  if (!offer.relay || !isLoopbackEndpoint(offer.endpoint)) {
    called.push(offer.endpoint)
  }
  if (!mayReachTestServers && called.some(isTestServer)) {
    throw new Error('Only the dev build pairs with a test server.')
  }
  return offer
}
