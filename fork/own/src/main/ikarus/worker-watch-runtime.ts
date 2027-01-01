import type { AgentHookServer } from '../agent-hooks/server/agent-hook-server'
import { prependOrcaCliDirToChildPath } from '../cli/launchers/orca-cli-child-path'
import { getAppEnvironment } from '#shared/app-lifecycle/app-environment'
import { watchWorkers } from './worker-watch'

/** With or without a window, on each computer the app compares the agents it heard itself. */
export function watchWorkersOf(server: Pick<AgentHookServer, 'getStatusSnapshot'>, folder: string): () => void {
  return watchWorkers({
    rows: () => server.getStatusSnapshot(),
    folder,
    env: () => {
      const env = Object.fromEntries(Object.entries(process.env).filter((one): one is [string, string] => one[1] !== undefined))
      prependOrcaCliDirToChildPath(env, { isPackaged: getAppEnvironment().isPackaged(), userDataPath: folder, resourcesPath: process.resourcesPath ?? null })
      return env
    }
  })
}
