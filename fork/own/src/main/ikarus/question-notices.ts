// Tells our server for notices which questions wait, so the phone hears of them. Only numbers and keys leave this computer.
import type { PushGatewayClient } from '../runtime/push/push-gateway-client'
import { dropDeadPushRegistrations, livePushTargets, type PushDispatcherRegistry } from '../runtime/push/push-target-registry'

/** The server takes a computer that is silent for 3 minutes as asleep. */
const EVERY = 30_000
/** What the server takes in one list. */
const MOST = { phones: 20, questions: 200 }

/** Number and key of each open question, or null when the board gave no whole list. Nobody can answer with it. */
export type ListOpenQuestions = () => Promise<{ number: number; key: string }[] | null>

let listOpenQuestions: ListOpenQuestions | null = null

/** The app hands its look at the board in. This file knows no board, because the Linux server loads it too. */
export function questionsComeFrom(list: ListOpenQuestions): void {
  listOpenQuestions = list
}

/** Gives back the end of it. */
export function reportQuestions(client: Pick<PushGatewayClient, 'listQuestions'>, registry: PushDispatcherRegistry): () => void {
  const look = async (): Promise<void> => {
    const phones = livePushTargets(registry.listDevices(), Date.now()).slice(0, MOST.phones)
    if (phones.length === 0) return
    const waiting = await listOpenQuestions?.()
    // A board that could not be read is no empty list. An empty one would take the notices back.
    if (!waiting) return
    const questions = waiting.sort((a, b) => b.number - a.number).slice(0, MOST.questions)
    const answer = await client.listQuestions({ registrationIds: phones.map(({ registration }) => registration.registrationId), questions })
    if (answer.ok) dropDeadPushRegistrations(registry, phones, answer.results)
  }
  const clock = setInterval(() => void look().catch((error: unknown) => console.warn('[ikarus] the look for waiting questions failed', error)), EVERY)
  clock.unref()
  return () => clearInterval(clock)
}
