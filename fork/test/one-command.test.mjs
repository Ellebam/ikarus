// The names that the commands of the app have behind `ikarus`, and who reads them.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath, pathToFileURL } from 'node:url'

const tree = process.env.IKARUS_TREE ?? '/src/ikarus'
const src = (file) => path.join(tree, 'src', file)
/** The files of the release name each other without their ending. */
registerHooks({
  resolve: (name, context, next) => {
    const from = context.parentURL?.startsWith('file:') ? path.dirname(fileURLToPath(context.parentURL)) : tree
    const place = name.startsWith('#shared/') ? src(`shared/${name.slice(8)}`) : name.startsWith('.') ? path.join(from, name) : null
    const file = place && [place, `${place}.ts`, `${place}/index.ts`, place.replace(/\.js$/, '.ts')].find((one) => fs.existsSync(one) && fs.statSync(one).isFile())
    return next(file ? pathToFileURL(file).href : name, context)
  },
  load: (url, context, next) =>
    url.endsWith('.ts') ? { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(fs.readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) } : next(url, context)
})
const load = (file) => import(pathToFileURL(src(file)).href)
/** This file once more, as a command of the app that starts with these marks. */
if (process.env.ASKED_AS_COMMAND) {
  const { reenterPackagedElectron } = await load('cli/runtime/app-launch/packaged-cli-interpreter.ts')
  const marks = (env) => Object.keys(env).filter((name) => /^IKARUS_(TYPED|APP_HOP)$/.test(name))
  const left = marks(process.env)
  const { resolveInvokedCliCommand, withInvokedCliCommand } = await load('cli/orchestration/recovery/runtime-compatibility.ts')
  let again
  process.execve = (_program, _words, env) => (again = marks(env))
  reenterPackagedElectron()
  console.log(JSON.stringify({ name: resolveInvokedCliCommand(), text: withInvokedCliCommand('Run `orca worktree ps`.'), left, again }))
  process.exit(0)
}
const { COMMAND_SPECS } = await load('cli/specs/index.ts')
const { specPaths } = await load('cli/discovery/command-spec.ts')
const { findCommandSpec, normalizeCommandPositionals, parseArgs } = await load('cli/arguments/args.ts')
const { formatCommandHelp, formatGroupHelp } = await load('cli/discovery/help.ts')
const { CLI_COMMAND_NAMES } = await load('main/startup/cli-launch/cli-command-names.ts')
const { asOrca } = await load('shared/ikarus/one-command.ts')

const short = {
  'mail check': 'orchestration check', 'mail inbox': 'orchestration inbox', 'mail reply': 'orchestration reply',
  ...Object.fromEntries(['abandon', 'keep-open', 'list', 'read', 'release', 'retain', 'show', 'start', 'stop'].map((one) => [`worker ${one}`, `orchestration worker-${one}`]))
}

test('a short name is the command itself, with its words and its help', () => {
  const paths = COMMAND_SPECS.flatMap(specPaths)
  for (const [name, long] of Object.entries(short)) {
    const spec = findCommandSpec(COMMAND_SPECS, name.split(' '))
    assert.equal(spec?.path.join(' '), long, name)
    assert.equal(formatCommandHelp(spec).split('\n')[0], `orca ${long}`)
    const parsed = normalizeCommandPositionals(COMMAND_SPECS, parseArgs([...name.split(' '), '--json'], paths, COMMAND_SPECS))
    assert.deepEqual([parsed.commandPath.join(' '), parsed.flags.get('json')], [long, true], name)
  }
  const all = paths.map((one) => one.join(' '))
  assert.equal(new Set(all).size, all.length, 'one name leads to two commands')
  assert.deepEqual(all.filter((one) => /^(mail|worker)( |$)/.test(one)).sort(), Object.keys(short).sort())
  assert.match(formatGroupHelp(COMMAND_SPECS, ['mail']), /\n {2}check .*\n/)
  assert.match(formatGroupHelp(COMMAND_SPECS, ['worker']), /\n {2}worker-start .*\n/)
})

test('the packed app knows each first word', () => {
  const first = COMMAND_SPECS.flatMap(specPaths).map((one) => one[0])
  assert.deepEqual([...CLI_COMMAND_NAMES].sort(), [...new Set([...first, 'agent-teams-tmux'])].sort())
})

test('a command behind ikarus is read as the command of Orca that it is, and one of ours is not', () => {
  const read = (line) => asOrca(line.split(' ')).join(' ')
  for (const [line, expected] of [
    ['ikarus worktree ps --json', 'orca worktree ps --json'],
    ['ikarus app worktree ps', 'orca worktree ps'],
    ['ikarus mail inbox', 'orca orchestration inbox'],
    ['ikarus app mail inbox', 'orca orchestration inbox'],
    ['ikarus worker list', 'orca orchestration worker-list'],
    ['ikarus account list', 'orca account list'],
    ['ikarus app account status', 'orca account status'],
    ['ikarus app check', 'orca check'],
    ['orca worktree ps', 'orca worktree ps'],
    ...['ikarus', 'ikarus app', 'ikarus check', 'ikarus mail send', 'ikarus worker watch', 'ikarus account status', 'ikarus workspace remove x', 'ikarus --json worktree ps', 'ikarus app --json worktree ps', './ikarus worktree ps', 'slop worktree ps', 'mail inbox'].map((one) => [one, one])
  ]) assert.equal(read(line), expected, line)
})

test('the two judges of a reading command give the new name the answer of the old one', async () => {
  const { toolCallHasSideEffects } = await load('shared/agent-session/requests/tool-call-side-effects.ts')
  const reads = (command) => !toolCallHasSideEffects('Bash', { command })
  // The other judge takes too much of the release with it, so the line that reads the words is run alone.
  const policy = fs.readFileSync(src('main/bots/bot-look-around-policy.ts'), 'utf8')
  const line = policy.match(/^ *const \[program, \.\.\.rest\] = (.*parsed\.map.*)$/m)[1]
  const words = new Function('asOrca', 'parsed', `return ${line}`)
  for (const [command, old] of [
    ['ikarus worktree ps', 'orca worktree ps'], ['ikarus app repo list', 'orca repo list'], ['ikarus worker list', 'orca orchestration worker-list'],
    ['ikarus worktree rm x', 'orca worktree rm x'], ['ikarus bot chats open x', 'orca bot chats open x'], ['ikarus terminal send --text x', 'orca terminal send --text x'],
    ['ikarus mail reply --id x', 'orca orchestration reply --id x']
  ]) {
    assert.equal(reads(command), reads(old), command)
    assert.deepEqual(words(asOrca, command.split(' ').map((text) => ({ text }))), old.split(' '), command)
  }
  assert.ok(reads('ikarus worktree ps') && !reads('ikarus deliver') && !reads('ikarus workspace remove x') && !reads('ikarus'))
})

test('the help names the command that was typed, and nothing that the command starts has the marks', () => {
  const asked = (marks) => {
    const { IKARUS_TYPED, IKARUS_APP_HOP, ORCA_CLI_COMMAND, NODE_TEST_CONTEXT, ...env } = process.env
    const said = spawnSync(process.execPath, ['--disable-warning=ExperimentalWarning', fileURLToPath(import.meta.url)], {
      env: { ...env, ASKED_AS_COMMAND: '1', ORCA_CLI_ELECTRON_EXECUTABLE: process.execPath, ...marks }, encoding: 'utf8'
    })
    assert.equal(said.status, 0, said.stderr)
    return JSON.parse(said.stdout)
  }
  const before = asked({})
  assert.notEqual(before.name, 'ikarus')
  assert.deepEqual([before.left, before.again], [[], []])
  for (const IKARUS_TYPED of ['', '0', 'rm -rf x']) assert.deepEqual(asked({ IKARUS_TYPED, IKARUS_APP_HOP: '7' }), before)
  const typed = asked({ IKARUS_TYPED: '1', IKARUS_APP_HOP: '7', ORCA_CLI_COMMAND: '/x/cli/bin/orca' })
  // Another program of the app that goes on with the same call still knows how it was typed.
  assert.deepEqual(typed, { name: 'ikarus', text: 'Run `ikarus worktree ps`.', left: [], again: ['IKARUS_TYPED'] })
})

test('a terminal on a Mac names its own command, so the full path of Orca leads back to it', () => {
  const file = fs.readFileSync(src('main/cli/launchers/orca-cli-child-path.ts'), 'utf8')
  const branch = file.slice(file.indexOf("if (platform === 'darwin') {\n      env.ORCA_CLI_BIN_DIR"))
  assert.match(branch.slice(0, branch.indexOf('}')), /env\.ORCA_CLI_COMMAND = join\(bundledCliBin, 'orca'\)/)
})

test('a wait for workers and their start are seen behind ikarus as behind orca', async () => {
  const { runsOrcaOrchestrationWait: waits, runsOrcaOrchestrationWorkerStart: starts, orcaCliInvocations } = await load('shared/cli/orca-cli-invocations.ts')
  for (const program of ['orca orchestration', 'ikarus orchestration', 'ikarus app orchestration']) {
    assert.deepEqual([waits(`cd x && ${program} check --wait`), waits(`${program} check`), starts(`${program} worker-start --spec x`)], [true, false, true], program)
  }
  for (const program of ['ikarus', 'ikarus app', 'X=1 timeout 5 ikarus']) {
    assert.deepEqual([waits(`${program} mail check --wait`), waits(`${program} mail inbox`), starts(`${program} worker start`), starts(`${program} worker list`)], [true, false, true, false], program)
  }
  for (const line of ['echo "ikarus mail check --wait"', 'ikarus deliver --wait', 'ikarus mail send --wait', 'ikarus']) assert.equal(waits(line), false, line)
  assert.deepEqual(orcaCliInvocations('ikarus deliver; ikarus browser check; orca status'), [['browser', 'check'], ['status']])
})

test('our program knows each command of the release by its name', () => {
  const list = fs.readFileSync(new URL('../../crates/slop-core/src/app/commands.txt', import.meta.url), 'utf8')
  const names = COMMAND_SPECS.map((spec) => spec.path.join(' ')).sort()
  assert.deepEqual(list.trimEnd().split('\n'), names)
})
