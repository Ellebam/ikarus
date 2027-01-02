// One screenshot of a question, as an address that the window can draw without asking the board itself.
import { APP_SENDER } from './board'

const PATIENCE_MS = 15_000
/** The board takes at most 1 MiB for each, and base64 makes a third more of it. */
const LONGEST = 1.5 * 1024 * 1024

export async function boardPicture(address: string | null, number: unknown, position: unknown, patience = PATIENCE_MS): Promise<string | null> {
  const isNumber = Number.isInteger(number) && Number(number) > 0 && Number(number) < 1e9
  if (!address || !isNumber || ![1, 2, 3, 4].includes(Number(position))) return null
  try {
    const reply = await fetch(`${address}/api/image/${Number(number)}/${Number(position)}`, { headers: { Origin: APP_SENDER }, redirect: 'error', signal: AbortSignal.timeout(patience) })
    const text = reply.ok ? await reply.text() : ''
    if (!text || text.length > LONGEST) return null
    const { type, data } = JSON.parse(text)
    const safe = (type === 'image/png' || type === 'image/jpeg') && typeof data === 'string' && /^[A-Za-z0-9+/]+={0,2}$/.test(data)
    return safe ? `data:${type};base64,${data}` : null
  } catch {
    return null
  }
}
