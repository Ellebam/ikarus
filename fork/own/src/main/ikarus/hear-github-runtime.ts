// Binds the silent look at GitHub to the minute of the automations, as Orca does it for Google.
import { dirname, join } from 'node:path'
import type { AutomationService } from '../automations/automation-service'
import type { Store } from '../persistence/loading-store/store'
import { ghExecFileAsync } from '../git/command-runner/hosted-cli/gh-exec-file'
import { getDataFile } from '../persistence/loading-store/user-data-path'
import { GitHubQuestions } from './ask-github'
import { HearGitHub } from './hear-github'
import { heardFiles } from './heard-files'

const MOST_TEXT = 64 * 1024 * 1024

export function hearGitHub(
  service: Pick<AutomationService, 'onTick'>,
  store: Pick<Store, 'listAutomations'>
): void {
  let ear: HearGitHub | null = null
  const before = service.onTick
  service.onTick = () => {
    before?.()
    const listens = store.listAutomations().some((one) => one.on?.some((rule) => rule.source === 'github'))
    if (!ear && !listens) {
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
        ...heardFiles(dirname(getDataFile()))
      })
    }
    void ear.look().catch((error: unknown) => console.warn('[ikarus] the look at GitHub failed', error))
  }
}
