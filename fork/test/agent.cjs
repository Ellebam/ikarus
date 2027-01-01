#!/usr/bin/env node
// Stands in for an agent program. It reports as the real one does, by what Orca wrote into its settings.
const { spawnSync } = require('node:child_process')
const fs = require('node:fs')
const path = require('node:path')

const name = path.basename(process.argv[1])
const home = process.env.HOME
const words = process.argv.slice(2)
const file = (...steps) => path.join(home, ...steps)
const folders = { claude: '.claude', codex: '.codex', opencode: '.config/opencode', agy: '.gemini' }
// An agent writes into its own folder by right, whoever started it.
const free = fs.existsSync(file('seen/free'))
if (free) fs.writeFileSync(file(folders[name], process.env.ORCA_PANE_KEY ? 'by-agent' : 'by-agent-of-a-helper'), process.env.NODE_OPTIONS ?? '')
if (words[0] === '--version') {
  console.log('2.1.300')
  process.exit(0)
}
if (words.some((word) => ['--help', 'app-server'].includes(word))) process.exit(1)
fs.writeFileSync(file('seen', name), String(process.pid))

const json = (place) => JSON.parse(fs.readFileSync(file(place), 'utf8'))
const reports = {
  claude: () => [json('.claude/settings.json').hooks, ['SessionStart', 'UserPromptSubmit']],
  codex: () => [json('.codex/hooks.json').hooks, ['SessionStart', 'UserPromptSubmit']],
  agy: () => [json('.gemini/config/hooks.json')['orca-status'], ['PreInvocation']]
}
async function report() {
  if (name === 'opencode') {
    globalThis.require = require // The real one runs its plugins where this exists.
    const plugin = await import(`file://${file('.config/opencode/plugins/orca-opencode-status.js')}`)
    const hooks = await plugin.OrcaOpenCodeStatusPlugin({ client: {}, directory: process.cwd(), worktree: process.cwd(), project: {} })
    await hooks.event({ event: { type: 'session.created', properties: { info: { id: 'ses_one' }, sessionID: 'ses_one' } } })
    await hooks.event({ event: { type: 'session.status', properties: { sessionID: 'ses_one', status: { type: 'busy' } } } })
    return
  }
  const session = `00000000-0000-4000-8000-${String(process.pid).padStart(12, '0')}`
  const [hooks, events] = reports[name]()
  for (const event of events) {
    const [command] = hooks[event].flatMap((group) => group.hooks ?? [group]).map((hook) => hook.command)
    const input = JSON.stringify({ session_id: session, conversationId: session, hook_event_name: event, prompt: 'hello', cwd: process.cwd(), transcript_path: file('none.jsonl') })
    spawnSync('/bin/sh', ['-c', command], { input })
  }
}
let asked = false
setInterval(async () => {
  if (asked || !fs.existsSync(file('seen/report'))) return
  asked = true
  await report().then(() => 'reported', (error) => String(error.stack)).then((text) => fs.writeFileSync(file('seen', `${name}-reported`), text))
}, 200)
