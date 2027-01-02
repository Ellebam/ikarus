import type { PushNotification } from '@orca-cloud/push-contract/send-messages'
import { PUSH_LIMITS } from '@orca-cloud/push-contract/push-limits'

const MARK = 'ikarus-question:'
const DAY_MS = 24 * 60 * 60_000

export type Question = { number: number; key: string }

/** What the phone gets. The words are fixed here, so no computer can send others. Each try of a take-back needs a higher `seq`, or the queue drops it as a double. */
export function questionNotice({ number, key }: Question, epoch: string, kind: 'alert' | 'dismiss', seq = 1): PushNotification {
  return {
    notificationId: questionId({ number, key }),
    notificationEpoch: epoch,
    notificationSeq: seq,
    kind,
    source: 'plugin',
    agentState: null,
    title: 'A decision is waiting',
    body: `Question ${number}`
  }
}

export function questionId({ number, key }: Question): string {
  return `${MARK}${number}:${key}`
}

export function isQuestion({ notificationId }: { notificationId?: string | undefined }): boolean {
  return notificationId?.startsWith(MARK) ?? false
}

/** A question still waits when the phone comes back, so its notice lives longer than one of an agent. */
export function lifeOf(notification: PushNotification): number {
  return isQuestion(notification) ? DAY_MS : PUSH_LIMITS.notificationTtlSeconds * 1000
}
