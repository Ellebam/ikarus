import { createHash, randomUUID } from 'node:crypto'
import type { CloudDatabase } from '@orca-cloud/cloud-database/cloud-database'
import type { PushSendResult } from '@orca-cloud/push-contract/send-messages'
import { OpaqueIdSchema } from '@orca-cloud/push-contract/wire-scalars'
import type { Context } from 'hono'
import { z } from 'zod'
import { acceptNotification } from '../delivery/push-queue-accept.js'
import type { PushDispatcher } from '../delivery/push-dispatcher.js'
import { DELIVERY_TTL_MS, lockRegistration, seatHead } from '../delivery/push-queue-heads.js'
import type { PushDeviceRegistryStore } from '../devices/device-registry-store.js'
import { isQuestion, questionId, questionNotice, type Question } from './question-notice.js'

// A computer lists its questions every 30 seconds. One that is silent for longer sleeps and holds nothing back.
const SILENT_MS = 3 * 60_000
const DAY_MS = 24 * 60 * 60_000

const QuestionSchema = z.object({ number: z.number().int().positive().max(1e9), key: z.string().regex(/^[\w-]{43}$/) }).strict()
const ListSchema = z
  .object({
    v: z.literal(1),
    registrationIds: z.array(OpaqueIdSchema).max(20),
    questions: z.array(QuestionSchema).max(200)
  })
  .strict()
  .refine(({ questions }) => new Set(questions.map(questionId)).size === questions.length)

type Device = NonNullable<Awaited<ReturnType<PushDeviceRegistryStore['findById']>>>

/** Decides which phone hears of a question: the first list with it counts, for all computers together. */
export class Questions {
  constructor(
    private readonly database: CloudDatabase,
    private readonly devices: PushDeviceRegistryStore,
    private readonly now: () => number,
    dispatcher: PushDispatcher
  ) {
    const send = dispatcher.sendOnce.bind(dispatcher)
    dispatcher.sendOnce = async (queued, store) => {
      const outcome = await send(queued, store)
      // A phone that is gone shows no notice any more, so nothing is left to take back.
      const over = outcome.status === 'sent' || (outcome.status === 'dead' && queued.notification.kind === 'dismiss')
      if (over && isQuestion(queued.notification)) {
        await database.query('UPDATE ikarus_question_notices SET sent_at = ? WHERE batch_id = ?', [now(), queued.id])
      }
      return outcome
    }
  }

  async answer(context: Context, host: string, wake: () => void): Promise<Response> {
    const list = ListSchema.safeParse(await context.req.json().catch(() => null))
    if (!list.success) return context.json({ error: 'invalid_request' }, 400)
    const { registrationIds, questions } = list.data
    const owned = await this.devices.findOwned(host, registrationIds)
    const results = registrationIds.map((registrationId): PushSendResult => {
      const device = owned.get(registrationId)
      return { registrationId, status: !device ? 'error' : device.dead ? 'dead' : 'queued' }
    })
    const phones = [...owned.values()].filter(({ dead }) => !dead)
    await this.wakeOldRows()
    for (const question of questions) await this.listed(host, question, phones)
    await this.leftOut(host, new Set(questions.map(questionId)))
    await this.forgetOld()
    wake()
    return context.json({ results })
  }

  private async listed(host: string, question: Question, phones: Device[]): Promise<void> {
    await this.alone(questionId(question), async (tx, id) => {
      await tx.query(
        `INSERT INTO ikarus_question_reports(question_id, host_fingerprint, listed_at) VALUES (?, ?, ?)
         ON CONFLICT(question_id, host_fingerprint) DO UPDATE SET listed_at = excluded.listed_at, left_at = NULL`,
        [id, host, this.now()]
      )
      for (const device of phones) await this.tell(tx, id, host, question, device)
    })
  }

  private async tell(tx: CloudDatabase, id: string, host: string, question: Question, device: Device): Promise<void> {
    const phone = createHash('sha256').update(JSON.stringify([device.platform, device.apnsEnvironment, device.token])).digest('hex')
    const [told] = await tx.query(
      `SELECT sent_at, taken_at, EXISTS (SELECT 1 FROM push_delivery_batches b WHERE b.batch_id = n.batch_id) AS waits
       FROM ikarus_question_notices n WHERE question_id = ? AND phone = ?`,
      [id, phone]
    )
    // Not sent and no longer in the queue: the first send failed for good.
    if (told && (told.sent_at != null || told.taken_at != null || Number(told.waits))) return
    const [batchId, epoch] = [randomUUID(), randomUUID()]
    const notification = questionNotice(question, epoch, 'alert')
    const { status } = await acceptNotification(tx, { batchId, host, registrationId: device.registrationId, notification, now: this.now() })
    if (status !== 'queued') return
    await tx.query('DELETE FROM ikarus_question_notices WHERE question_id = ? AND phone = ?', [id, phone])
    await tx.query(
      'INSERT INTO ikarus_question_notices(question_id, phone, host_fingerprint, registration_id, epoch, batch_id) VALUES (?, ?, ?, ?, ?, ?)',
      [id, phone, host, device.registrationId, epoch, batchId]
    )
  }

  private async leftOut(host: string, listed: Set<string>): Promise<void> {
    const reports = await this.database.query('SELECT question_id FROM ikarus_question_reports WHERE host_fingerprint = ?', [host])
    for (const question of reports.map((row) => String(row.question_id)).filter((id) => !listed.has(id))) {
      await this.alone(question, async (tx, id) => {
        await tx.query(
          'UPDATE ikarus_question_reports SET left_at = ? WHERE question_id = ? AND host_fingerprint = ? AND left_at IS NULL',
          [this.now(), id, host]
        )
        const others = await tx.query(
          'SELECT 1 FROM ikarus_question_reports WHERE question_id = ? AND left_at IS NULL AND listed_at > ?',
          [id, this.now() - SILENT_MS]
        )
        if (others.length === 0) await this.takeBack(tx, id)
      })
    }
  }

  // The phone removes only what came from the same computer in the same epoch, so it goes the way of the first notice.
  private async takeBack(tx: CloudDatabase, id: string): Promise<void> {
    const [, number, key] = id.split(':') as [string, string, string]
    // A take-back that Apple or the queue refused is neither sent nor in the queue, and goes again with the next list.
    const told = await tx.query(
      `SELECT * FROM ikarus_question_notices n WHERE question_id = ? AND (taken_at IS NULL
       OR (sent_at IS NULL AND NOT EXISTS (SELECT 1 FROM push_delivery_batches b WHERE b.batch_id = n.batch_id)))`,
      [id]
    )
    for (const row of told) {
      const batchId = randomUUID()
      const at = Math.max(this.now(), Number(row.taken_at ?? 0) + 1)
      await acceptNotification(tx, {
        batchId,
        host: String(row.host_fingerprint),
        registrationId: String(row.registration_id),
        notification: questionNotice({ number: Number(number), key }, String(row.epoch), 'dismiss', at),
        now: this.now()
      })
      await tx.query('UPDATE ikarus_question_notices SET taken_at = ?, sent_at = NULL, batch_id = ? WHERE question_id = ? AND phone = ?', [at, batchId, id, String(row.phone)])
    }
  }

  // The queue passes over a row that waited longer than a usual notice lives, for example while the server was off.
  // Only ours live that long, and one left there would hold back everything behind it for a day.
  private async wakeOldRows(): Promise<void> {
    const old = "state = 'pending' AND due_at <= ? AND expires_at > ? AND lease_until <= ?"
    const times = [this.now() - DELIVERY_TTL_MS, this.now(), this.now()]
    for (const { registration_id } of await this.database.query(`SELECT DISTINCT registration_id FROM push_delivery_batches WHERE ${old}`, times)) {
      await this.database.transaction(async (tx) => {
        await lockRegistration(tx, String(registration_id))
        await tx.query(`UPDATE push_delivery_batches SET due_at = ? WHERE registration_id = ? AND ${old}`, [this.now(), registration_id, ...times])
        await seatHead(tx, String(registration_id), this.now())
      })
    }
  }

  // Two lists with the same question wait for each other, whichever computers they come from.
  private async alone(id: string, work: (tx: CloudDatabase, id: string) => Promise<void>): Promise<void> {
    await this.database.transaction(async (tx) => {
      await tx.lockQuotaScope(id)
      await work(tx, id)
    })
  }

  private async forgetOld(): Promise<void> {
    await this.database.query('DELETE FROM ikarus_question_reports WHERE left_at < ? OR listed_at < ?', [this.now() - DAY_MS, this.now() - 30 * DAY_MS])
    await this.database.query(
      'DELETE FROM ikarus_question_notices WHERE NOT EXISTS (SELECT 1 FROM ikarus_question_reports r WHERE r.question_id = ikarus_question_notices.question_id)'
    )
  }
}
