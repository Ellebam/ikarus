import AsyncStorage from '@react-native-async-storage/async-storage'
import { isTestServer, mayReachTestServers } from './own-servers'

// Pages of computers reach only the stored names on a list of the release, and this one is not on it.
const KEY = 'ikarus:board'

/** The address of a board as somebody typed it, or null. Only dev may use a test board without encryption. */
export function boardAddress(typed: string): string | null {
  const text = typed.trim()
  let url: URL
  try {
    url = new URL(text.includes('://') ? text : `https://${text}`)
  } catch {
    return null
  }
  const test = isTestServer(url.href)
  const allowed = test ? mayReachTestServers && /^https?:$/.test(url.protocol) : url.protocol === 'https:'
  const bare = `${url.protocol}//${url.host}`
  return allowed && (url.href === bare || url.href === `${bare}/`) ? bare : null
}

export async function keptBoard(): Promise<string | null> {
  const kept = await AsyncStorage.getItem(KEY).catch(() => null)
  return kept === null ? null : boardAddress(kept)
}

export async function keepBoard(address: string): Promise<void> {
  await AsyncStorage.setItem(KEY, address)
}

export async function dropBoard(): Promise<void> {
  await AsyncStorage.removeItem(KEY)
}
