#!/usr/bin/env node
// Stands in for an agent program in a chat. It speaks the lines of the real one. A message with "slow" takes 20 seconds, one with "hang" never ends, "may I" asks for a permission.
// The file ~/chat-size says how many MB it holds, and with ~/chat-mute it never answers, like an agent that is still starting.
const { randomUUID } = require('node:crypto')
const fs = require('node:fs')
const words = process.argv.slice(2).flatMap((word) => (/^--(session-id|resume)=/.test(word) ? word.split('=') : [word]))
if (words[0] === '--version') {
  console.log('2.1.300 (Claude Code)')
  process.exit(0)
}
if (words.includes('--help') || !words.some((word) => word.endsWith('stream-json'))) process.exit(1)
const after = (word) => (words.includes(word) ? words[words.indexOf(word) + 1] : undefined)
const session = after('--resume') ?? after('--session-id') ?? randomUUID()
const note = (text) => fs.appendFileSync(`${process.env.HOME}/chat-seen`, `${process.pid} ${text}\n`)
const out = (line) => process.stdout.write(`${JSON.stringify({ session_id: session, uuid: randomUUID(), ...line })}\n`)
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const usage = { input_tokens: 1, output_tokens: 1 }
const size = `${process.env.HOME}/chat-size`
// As large as a real one, when a case says so. Held until the end.
if (fs.existsSync(size)) globalThis.held = Buffer.alloc(Number(fs.readFileSync(size, 'utf8')) * 1e6, 1)
const say = (content) => out({ type: 'assistant', parent_tool_use_id: null, message: { id: `msg_${randomUUID()}`, type: 'message', role: 'assistant', model: 'claude-opus-5-6', content, stop_reason: null, usage } })
async function turn(text) {
  note(`began ${text}`)
  out({ type: 'system', subtype: 'init', cwd: process.cwd(), model: 'claude-opus-5-6', permissionMode: 'default', tools: ['Bash'], mcp_servers: [], slash_commands: [], apiKeySource: 'none', claude_code_version: '2.1.300' })
  if (text.includes('may I')) {
    const [id, input] = [randomUUID(), { command: 'rm old.txt', description: 'Remove an old file' }]
    say([{ type: 'tool_use', id, name: 'Bash', input }])
    out({ type: 'control_request', request_id: id, request: { subtype: 'can_use_tool', tool_name: 'Bash', input, tool_use_id: id } })
    return
  }
  await wait(text.includes('hang') ? 2 ** 31 - 1 : text.includes('slow') ? 20000 : 500)
  note(`ended ${text}`)
  say([{ type: 'text', text: `heard ${text}` }])
  out({ type: 'result', subtype: 'success', is_error: false, result: `heard ${text}`, num_turns: 1, duration_ms: 1, duration_api_ms: 1, total_cost_usd: 0, usage, permission_denials: [] })
}
const lines = require('node:readline').createInterface({ input: process.stdin })
lines.on('line', (line) => {
  const message = JSON.parse(line)
  if (fs.existsSync(`${process.env.HOME}/chat-mute`)) return
  if (message.type === 'control_request') {
    const response = message.request?.subtype === 'initialize' ? { commands: [], models: [{ value: 'default', displayName: 'Default', description: 'Made up' }], account: {}, output_style: 'default', available_output_styles: ['default'] } : {}
    out({ type: 'control_response', response: { subtype: 'success', request_id: message.request_id, response } })
  } else if (message.type === 'user') {
    if (words.includes('--replay-user-messages')) out({ ...message, isReplay: true })
    const { content } = message.message
    turn(typeof content === 'string' ? content : content.map((part) => part.text ?? '').join(' '))
  }
})
lines.on('close', () => process.exit(0))
