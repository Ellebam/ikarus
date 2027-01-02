import { lstat, readdir, readFile, rm } from 'node:fs/promises'
import { join } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'
import { errorMessage } from '#shared/errors/error-message'
import { automaticWorkMarkerPathFor } from '../daemon/admission/automatic-work-run-marker-store'
import { legacyRestoreRecordsPathFor } from '../daemon/admission/legacy-restore-records'
import { parseDaemonPidOwner } from '../daemon/endpoint/identity/daemon-pid-file-parse'
import { inspectDaemonProcessIdentity } from '../daemon/endpoint/identity/daemon-pid-identity'
import { endpointIsProvenDead, probeSocketConnect } from '../daemon/endpoint/publication/daemon-endpoint-probe'
import { resolveDaemonUnixSocketPath } from '../daemon/endpoint/publication/daemon-unix-socket-path'
import { classifyDaemonGeneration } from '../daemon/launch/daemon-generation-liveness'
import { rebindCanonicalEndpoint } from '../daemon/launch/daemon-live-handover-rebind'
import type { SessionInfo } from '../daemon/protocol/daemon-session-info'
import { PROTOCOL_VERSION } from '../daemon/protocol/daemon-protocol-version'
import { DaemonClient } from '../daemon/transport/client/daemon-client'

type Address = { socketPath: string; tokenPath: string; pidPath: string }
/** A helper that an update left beside the normal address. Only one that serves terminals has a connection. */
type Left = { name: string; unclear?: string; serving?: { client: DaemonClient; at: Address; pid: number; terminals: string[] } }

const ANSWER_MS = 5_000
/** A helper that has just given its terminals away needs a moment to end. */
const ENDING_MS = 5_000
const say = (text: string): void => console.warn(`[daemon] ${text}`)

/** Only a clear no counts. A helper that is slow to answer is still there. */
async function nobodyAnswers(folder: string, socketPath: string): Promise<boolean> {
  for (const end = Date.now() + ENDING_MS; ; await wait(200)) {
    if (!endpointIsProvenDead(await probeSocketConnect(socketPath))) {
      return false
    }
    if ((await classifyDaemonGeneration(folder, PROTOCOL_VERSION)) === 'exited') {
      return true
    }
    if (Date.now() > end) {
      return false
    }
  }
}

async function terminalsOf(client: DaemonClient): Promise<string[]> {
  const { sessions } = await client.request<{ sessions: SessionInfo[] }>('listSessions', undefined, ANSWER_MS)
  return sessions.filter((one) => one.isAlive).map((one) => one.sessionId)
}

/** Undefined when it is surely gone. */
async function ask(folder: string, id: string, uid: number): Promise<Left | undefined> {
  const at = {
    socketPath: resolveDaemonUnixSocketPath(folder, `.ho-${id}.sock`),
    tokenPath: join(folder, `.ho-${id}.tok`),
    pidPath: join(folder, `.ho-${id}.pid`)
  }
  let name = `.ho-${id}`
  let client: DaemonClient | undefined
  try {
    const gone = endpointIsProvenDead(await probeSocketConnect(at.socketPath))
    const file = await lstat(at.pidPath).catch(() => undefined)
    const record = file?.isFile() && file.uid === uid ? parseDaemonPidOwner(await readFile(at.pidPath, 'utf8')) : null
    const running = record ? await inspectDaemonProcessIdentity(record.pid, { ...at, recorded: record }) : 'mismatch'
    if (gone && running !== 'match') {
      // After a restart of the computer the number in its file can be the one of any process.
      return undefined
    }
    if (!record || running === 'mismatch') {
      return { name, unclear: 'it runs, but its file is missing or does not name its process' }
    }
    name = `${record.pid} (.ho-${id})`
    const [key, socket] = await Promise.all([lstat(at.tokenPath), lstat(at.socketPath)])
    if (running !== 'match' || !key.isFile() || key.uid !== uid || !socket.isSocket() || socket.uid !== uid) {
      return { name, unclear: 'its process or its files are not surely ours' }
    }
    client = new DaemonClient(at)
    await client.ensureConnectedWithin(ANSWER_MS)
    if (client.getDaemonIdentity()?.pid !== record.pid) {
      client.disconnect()
      return { name, unclear: 'another process answers for it' }
    }
    const terminals = await terminalsOf(client)
    if (terminals.length > 0) {
      return { name, serving: { client, at, pid: record.pid, terminals } }
    }
    client.disconnect()
    return { name }
  } catch (error) {
    client?.disconnect()
    return { name, unclear: `it gave no clear answer: ${errorMessage(error)}` }
  }
}

async function take({ client, at, pid, terminals }: NonNullable<Left['serving']>, address: Address): Promise<void> {
  await rebindCanonicalEndpoint(client, address)
  const now = new DaemonClient(address)
  try {
    await now.ensureConnectedWithin(ANSWER_MS)
    const listed = now.getDaemonIdentity()?.pid === pid ? await terminalsOf(now) : []
    if (!terminals.every((one) => listed.includes(one))) {
      throw new Error('the normal address does not list the same terminals')
    }
  } finally {
    now.disconnect()
  }
  const marker = automaticWorkMarkerPathFor(at.pidPath)
  const files = [at.socketPath, at.tokenPath, at.pidPath, marker, legacyRestoreRecordsPathFor(marker)]
  await Promise.allSettled(files.map((file) => rm(file, { force: true })))
}

/**
 * An update moves the open terminals to a new helper, which then gets the normal address. When the server dies between both,
 * the new helper serves the terminals where nobody looks for it. So the next start gives it the address before it makes an empty one.
 * It never ends a helper or a terminal, and in doubt it changes nothing.
 */
export async function finishMove(folder: string, address: Address): Promise<void> {
  const uid = process.platform === 'linux' ? process.getuid?.() : undefined
  let left: Left[] = []
  try {
    const names = uid === undefined ? [] : await readdir(folder)
    const ids = new Set(names.flatMap((name) => /^\.ho-([0-9a-f]{8})\.(?:pid|tok|sock)$/.exec(name)?.[1] ?? []))
    if (uid === undefined || ids.size === 0) {
      return
    }
    const free = await nobodyAnswers(folder, address.socketPath)
    left = (await Promise.all([...ids].map((id) => ask(folder, id, uid)))).filter((one) => one !== undefined)
    const open = left.filter((one) => one.serving || one.unclear)
    const [first] = open
    if (free && open.length === 1 && first?.serving) {
      await take(first.serving, address)
      say(`An update was cut off. Terminal helper ${first.name} goes on with its open terminals (${first.serving.terminals.length})`)
    } else if (open.length > 0) {
      const why = free ? 'it is not sure which terminal helper goes on' : 'another terminal helper has the address or has not ended yet'
      const each = open.map((one) => `${one.name}: ${one.unclear ?? `it has open terminals (${one.serving?.terminals.length})`}`)
      say(`An update was cut off and ${why}, so nothing was changed. If these helpers have open terminals, they run on but may be out of reach. Each start of the server looks again. ${each.join('; ')}`)
    }
  } catch (error) {
    say(`An update was cut off and its last step failed again. If these helpers have open terminals, they run on but may be out of reach: ${left.map((one) => one.name).join(', ') || 'unknown'}. ${errorMessage(error)}`)
  } finally {
    left.forEach((one) => one.serving?.client.disconnect())
  }
}
