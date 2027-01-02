import { router } from 'expo-router'
import { readNativeNotificationData } from '../src/notifications/payload-identity/native-notification-data'
import { readOrcaPushPayload } from '../src/notifications/payload-identity/push-payload'
import { openQuestion } from './board-row'

type Request = Parameters<typeof readNativeNotificationData>[0]

/** The only place that reads the id of a notice. It gives no right to anything, so it only names a question to look for. */
const idOf = (request: Request): string => readOrcaPushPayload(readNativeNotificationData(request))?.notificationId ?? ''

/** Whether the tapped notice is about a question on the board. If so, its question opens and no page of a computer. */
export function isQuestionNotice(request: Request): boolean {
  const id = idOf(request)
  const number = /^ikarus-question:([1-9]\d{0,8}):[\w-]{43}$/.exec(id)?.[1]
  if (number !== undefined) {
    void openQuestion(Number(number), (route) => router.push(route))
  }
  return id.startsWith('ikarus-question:')
}
