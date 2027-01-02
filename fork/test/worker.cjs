#!/usr/bin/env node
// Stands in for Claude as a worker that gets its task from another computer: takes the brief, asks one question, waits for the answer and reports once.
// It can also look for a note with the command ikarus, add a line and save it.
// It writes down each thing that reaches it, so a text that comes twice is seen: seen/worker.jsonl in the home.
const { spawnSync } = require('node:child_process')
const fs = require('node:fs')
const path = require('node:path')

const words = process.argv.slice(2)
if (words[0] === '--version') {
  console.log('2.1.300')
  process.exit(0)
}
if (words.some((word) => ['--help', 'app-server'].includes(word))) process.exit(1)

const note = (what, more = {}) => fs.appendFileSync(path.join(process.env.HOME, 'seen/worker.jsonl'), `${JSON.stringify({ at: Date.now(), pid: process.pid, app: /ikarus-desktop/.test(process.env.ORCA_USER_DATA_PATH ?? '') ? 'ikarus' : 'orca', what, ...more })}\n`)
const orca = (...line) => {
  const answer = spawnSync(process.env.ORCA_CLI_COMMAND, [...line, '--json'], { encoding: 'utf8', timeout: 60000 })
  try {
    return JSON.parse(answer.stdout)
  } catch {
    return { ok: false, error: answer.stderr || answer.stdout || String(answer.error) }
  }
}

// The word of a task can plant a fault.
const fault = (name) => task.word.startsWith(name)
function writeNote(word) {
  const ikarus = (...line) => spawnSync('ikarus', ['mainframe', ...line], { encoding: 'utf8' })
  const found = spawnSync('grep', ['-rl', 'Heron', path.join(process.env.HOME, '.slop/cellar/fields')], { encoding: 'utf8' }).stdout.trim()
  if (found) spawnSync('tee', ['-a', found], { input: `\nSeen by ${word}.\n` })
  const saved = ikarus('commit', `Note of ${word}`, '--', 'fields/garden/door.md')
  note('note', { task: task.id, found, ended: saved.status, said: `${saved.stdout}${saved.stderr}`.slice(0, 300) })
}

/** Runs the hooks in the settings of the user, as Claude does. After its own restart an app knows only from them that an agent rests. */
function report(event, more = {}) {
  const settings = path.join(process.env.HOME, '.claude/settings.json')
  const groups = fs.existsSync(settings) ? (JSON.parse(fs.readFileSync(settings, 'utf8')).hooks?.[event] ?? []) : []
  const input = JSON.stringify({ session_id: `00000000-0000-4000-8000-${String(process.pid).padStart(12, '0')}`, hook_event_name: event, cwd: process.cwd(), transcript_path: path.join(process.env.HOME, 'none.jsonl'), ...more })
  for (const { command } of groups.flatMap((group) => group.hooks)) spawnSync('/bin/sh', ['-c', command], { input, timeout: 10000 })
}

// The app types only when it sees the title and the input line of a Claude that rests.
let draft = ''
const paint = (title) => process.stdout.write(`\x1b[?2004h\x1b[?2031h\x1b]0;${title} Claude Code\x07\x1b[2J\x1b[H${'─'.repeat(40)}\r\n❯\u00a0${draft.slice(-60).replace(/\s+/g, ' ')}\r\n${'─'.repeat(40)}\x1b[2;3H`)

let task
function take(text) {
  const brief = /Your task ID is: (\S+)/.exec(text)
  if (brief) {
    note('brief', { task: brief[1], text })
    if (task) return
    task = { id: brief[1], dispatch: /--dispatch-id (\S+)/.exec(text)?.[1], word: /The word of this task is (\w+)/.exec(text)?.[1] }
    if (/Look for the note with the word Heron/.test(text)) writeNote(task.word)
    for (let i = fault('AskTwice') ? 2 : 1; i > 0; i--) note('asked', { task: task.id, answer: orca('orchestration', 'ask', '--question', `Which colour for ${task.word}?`) })
    return
  }
  note('typed', { text })
  const mail = orca('orchestration', 'check', '--terminal', process.env.ORCA_TERMINAL_HANDLE)
  const messages = mail.result?.messages ?? []
  // The app holds a repeated answer back, so this fault doubles it where the agent reads.
  for (const message of task && fault('AnswerTwice') ? [...messages, ...messages] : messages) {
    note('mail', { task: task?.id, message })
    const colour = /The colour is (\w+)/.exec(message.body ?? '')?.[1]
    if (!task || task.done || !colour) continue
    task.done = true
    const report = ['orchestration', 'send', '--type', 'worker_done', '--outcome', 'succeeded', '--task-id', task.id, '--dispatch-id', task.dispatch, '--subject', `Done ${task.word}`, '--body', `${task.word} is ${fault('WrongColour') ? 'blue' : colour}`]
    for (let i = fault('ReportTwice') ? 2 : 1; i > 0; i--) note('reported', { task: task.id, answer: orca(...report) })
  }
}

if (process.stdin.isTTY) process.stdin.setRawMode(true)
note('started', { words })
report('SessionStart')
paint('✳')
let pasting = false
process.stdin.on('data', (bytes) => {
  for (const part of String(bytes).split(/(\x1b\[20[01]~|\r)/)) {
    if (part === '\x1b[200~') pasting = true
    else if (part === '\x1b[201~') pasting = false
    else if (part !== '\r' || pasting) draft += part === '\r' ? '\n' : part
    else if (draft.trim()) {
      const text = draft
      draft = ''
      paint('⠐')
      report('UserPromptSubmit', { prompt: text })
      take(text)
      report('Stop')
    }
  }
  // Other keys, such as the answers of a terminal to a question of the app, are no text.
  draft = draft.replace(/\x1b\[[?>\d;]*[A-Za-z]/g, '')
  paint('✳')
})
