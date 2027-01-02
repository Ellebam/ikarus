// The page of the board of today, for what the app cannot show or send.
const PATIENCE_MS = 5000

/** The board on this computer is a page itself. Any other board names its page at its own address. */
export async function boardPage(address: string | null, patience = PATIENCE_MS): Promise<string | null> {
  if (!address) return null
  try {
    const reply = await fetch(`${address}/`, { redirect: 'error', signal: AbortSignal.timeout(patience) })
    if (!reply.ok) return null
    if (reply.headers.get('content-type')?.startsWith('text/html')) return `${address}/`
    const named = /(https:\/\/\S+)\s*$/.exec(await reply.text())?.[1]
    const url = named ? new URL(named) : null
    return url && url.href === `${url.origin}/` ? url.href : null
  } catch {
    return null
  }
}
