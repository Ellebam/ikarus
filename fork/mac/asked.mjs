// Says what the Mac asked a person for an app, from the Mac's own record: log show … | node fork/mac/asked.mjs <id of the app>
// It prints names of rights and answers only. An empty record is no proof that nothing was asked, so that gets a line of its own.
import { readFileSync } from 'node:fs'

const id = process.argv[2]
const questions = new Map()
for (const line of readFileSync(0, 'utf8').split('\n')) {
  const [, kind, message] = /AUTHREQ_([A-Z]+): msgID=([\d.]+)/.exec(line) ?? []
  if (!kind) continue
  const one = questions.get(message) ?? {}
  questions.set(message, one)
  if (line.includes(id)) one.ours = true
  one.right ??= /service="?kTCCService(\w+)/.exec(line)?.[1]
  if (kind === 'CTX') one.looks = line.includes('preflight=yes')
  if (kind === 'PROMPTING') one.asks = true
  if (kind === 'RESULT') one.answer = { 0: 'no', 1: 'not decided', 2: 'yes', 3: 'partly' }[/authValue=(\d)/.exec(line)?.[1]] ?? 'an unknown answer'
}
const seen = new Map()
for (const { ours, right = 'an unnamed right', looks, asks, answer = 'no answer' } of questions.values()) {
  if (!ours) continue
  const what = asks ? `asks a person for ${right}` : looks ? `only looks at ${right} and finds ${answer}` : `answers by itself for ${right} with ${answer}`
  seen.set(what, (seen.get(what) ?? 0) + 1)
}
if (seen.size) for (const [what, count] of seen) console.log(`the system ${what} (${count} times)`)
else if (questions.size) console.log(`the system asks nothing for our app, its record holds ${questions.size} questions of others`)
else console.log('the record of the Mac holds no question at all, so it says nothing about our app')
