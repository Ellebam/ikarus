// Says to whom the Mac gives each saved key without a question: security dump-keychain -a <keychain> | node fork/mac/locks.mjs
// One line for each key: its name, a tab, and the team or the one build it is bound to. The list holds no key itself.
import { readFileSync } from 'node:fs'

for (const item of readFileSync(0, 'utf8').split(/^keychain: /m).slice(1)) {
  const name = /"svce"<blob>="(.*)"/.exec(item)?.[1]
  if (name === undefined) continue
  const bound = /authorizations \(\d+\): partition_id\n(?:(?! {4}entry ).*\n)*? +description: (.*)/.exec(item)?.[1]
  console.log(`${name}\t${bound ?? 'nothing'}`)
}
