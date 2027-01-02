// Binds the look at GitHub to the minute of the automations and to the start of a run, as Orca does it for Google.
import { dirname, join } from 'node:path'
import type { AutomationService } from '../automations/automation-service'
import type { AutomationRun } from '#shared/automations/history/automation-run'
import { automationEventKind, type AutomationRunEvent } from '#shared/automation-event-triggers'
import type { Store } from '../persistence/loading-store/store'
import { ghExecFileAsync } from '../git/command-runner/hosted-cli/gh-exec-file'
import { acquireOrcadInstanceLock } from '../orcad/instance-lock/orcad-instance-lock'
import { getDataFile } from '../persistence/loading-store/user-data-path'
import { GitHubQuestions } from './ask-github'
import { HearGitHub, type HearGitHubDeps } from './hear-github'
import { heardFiles } from './heard-files'

const MOST_TEXT = 64 * 1024 * 1024
/** A start that takes longer goes on alone, so it does not hold up the other news. */
const LONGEST_START = 60_000

type Runtime = {
  parts: {
    commands: { automations: { runForEvent: (automationId: string, event: AutomationRunEvent) => Promise<AutomationRun | null> } }
  }
}

export function starter(runtime: Runtime): HearGitHubDeps['start'] {
  return async (automationId, { kind, ...news }) => {
    const known = automationEventKind('github', kind)
    if (!known) {
      throw new Error(`the app does not know ${kind}`)
    }
    const run = runtime.parts.commands.automations.runForEvent(automationId, { ...news, ...known })
    run.catch((error: unknown) => console.warn('[ikarus] a run could not be started', error))
    let timer: ReturnType<typeof setTimeout> | undefined
    const slow = new Promise<'slow'>((done) => {
      timer = setTimeout(() => done('slow'), LONGEST_START)
    })
    const done = await Promise.race([run, slow]).finally(() => clearTimeout(timer))
    if (done === 'slow') {
      return { outcome: 'started', reason: 'it takes longer than a minute, see the history of the automation' }
    }
    if (!done) {
      return { outcome: 'not started', reason: 'the automation does not take it' }
    }
    return /^(?:skipped|dispatch_failed)/.test(done.status)
      ? { outcome: 'not started', reason: done.error ?? done.status, runId: done.id }
      : { outcome: 'started', runId: done.id }
  }
}

export function hearGitHub(
  service: Pick<AutomationService, 'onTick' | 'stop'>,
  store: Pick<Store, 'listAutomations'>,
  runtime: Runtime
): void {
  let ear: HearGitHub | null = null
  let files: ReturnType<typeof heardFiles> | null = null
  let lock: { release: () => void } | null = null
  let refused = false
  let looking: Promise<void> = Promise.resolve()
  /** Window and server may share a data folder. Only one of them looks, so nothing is heard by both. */
  const mayLook = (folder: string, { note }: ReturnType<typeof heardFiles>): boolean => {
    if (lock) {
      return true
    }
    try {
      lock = acquireOrcadInstanceLock(join(folder, 'ikarus-look'), {
        enforcePrivateDataRoot: false,
        onExclusivityLost: () => (lock = null)
      })
      if (refused) {
        note({ at: Date.now(), kind: 'look', outcome: 'read again' })
      }
      refused = false
    } catch (error) {
      if (!refused) {
        console.warn('[ikarus] this program does not look at GitHub', error)
        const reason = 'another program looks for this data folder, or its lock cannot be read'
        note({ at: Date.now(), kind: 'look', outcome: 'not read', reason })
      }
      refused = true
    }
    return lock !== null
  }
  const stop = service.stop.bind(service)
  service.stop = () => {
    stop()
    // The next program may begin once the last look has written down how far it came.
    void looking.finally(() => lock?.release())
  }
  const before = service.onTick
  service.onTick = () => {
    before?.()
    const listens = store.listAutomations().some((one) => one.on?.some((rule) => rule.source === 'github'))
    if (!ear && !listens) {
      return
    }
    const folder = dirname(getDataFile())
    files ??= heardFiles(folder)
    if (!mayLook(folder, files)) {
      return
    }
    if (!ear) {
      const questions = new GitHubQuestions(
        async (words) => (await ghExecFileAsync(words, { host: 'github.com', maxBuffer: MOST_TEXT })).stdout
      )
      ear = new HearGitHub({
        automations: () => store.listAutomations(),
        ask: (path) => questions.ask(path),
        now: Date.now,
        start: starter(runtime),
        ...files
      })
    }
    const look = ear.look().catch((error: unknown) => console.warn('[ikarus] the look at GitHub failed', error))
    looking = Promise.all([looking, look]).then(() => {})
  }
}
