import Constants from 'expo-constants'
import { isLoopbackAddress, isLoopbackEndpoint } from '#shared/network/loopback-address'
import { dottedIPv4FromMappedTail } from '#shared/network/ipv4-mapped-address'
import { builds } from './builds.json'

/** Only the dev build may speak to a server on the computer it runs on, or to one with a name for tests. */
export const mayReachTestServers = Constants.expoConfig?.ios?.bundleIdentifier === builds.dev.id

// These names belong to nobody (RFC 2606 and 6761) or to the own computer, so a real computer never has one.
const TEST_NAME =
  /(^|\.)(test|example(\.(com|net|org))?|invalid|localhost(\.localdomain)?|ip6-(localhost|loopback))\.?$/i

// "Any address" leads to the own computer when somebody calls it.
const UNSET = /^(0(\.\d+){3}|::)$/

/** An address that nobody can read counts as one too, because the phone may read it in another way. */
export function isTestServer(address: string): boolean {
  let hostname: string
  try {
    hostname = new URL(address).hostname.replace(/^\[|\]$/g, '')
  } catch {
    return true
  }
  const plain = dottedIPv4FromMappedTail(hostname.replace(/^::ffff:/i, ''))
  return hostname === '' || isLoopbackAddress(plain) || UNSET.test(plain) || TEST_NAME.test(hostname)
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
