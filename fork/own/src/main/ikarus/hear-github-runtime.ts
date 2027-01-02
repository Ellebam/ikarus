// Binds the silent look at GitHub to the minute of the automations, as Orca does it for Google.
import { dirname, join } from 'node:path'
import type { AutomationService } from '../automations/automation-service'
import type { Store } from '../persistence/loading-store/store'
import { ghExecFileAsync } from '../git/command-runner/hosted-cli/gh-exec-file'
import { acquireOrcadInstanceLock } from '../orcad/instance-lock/orcad-instance-lock'
import { getDataFile } from '../persistence/loading-store/user-data-path'
import { GitHubQuestions } from './ask-github'
import { HearGitHub } from './hear-github'
import { heardFiles } from './heard-files'

const MOST_TEXT = 64 * 1024 * 1024

export function hearGitHub(
  service: Pick<AutomationService, 'onTick' | 'stop'>,
  store: Pick<Store, 'listAutomations'>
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
        ...files
      })
    }
    const look = ear.look().catch((error: unknown) => console.warn('[ikarus] the look at GitHub failed', error))
    looking = Promise.all([looking, look]).then(() => {})
  }
}
