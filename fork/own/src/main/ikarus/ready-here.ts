// Asks the real programs of this computer. Only the one who wants to know waits for it, every other caller of preflight.check starts no program.
import { lstat } from 'node:fs/promises'
import { homedir } from 'node:os'
import path from 'node:path'
import { runProcess } from '@orca/process-host'
import { getSystemCliInstallDirectories } from '#shared/shell/command-resolution/system-cli-install-dirs'
import type { ReadyProgram } from '#shared/ikarus/ready'
import { listLocalCommandPaths } from '../command-path/command-path-resolver'
import { withConfiguredProxyEnv } from '../network/configured-proxy-child-env'
import { buildLocalPreflightEnv } from '../preflight/preflight-local-env'
import { readPrograms, type Ask } from './ready'

const isThere = (place: string): Promise<boolean> =>
  lstat(place).then(() => true, (error: NodeJS.ErrnoException) => error.code !== 'ENOENT' && error.code !== 'ENOTDIR')

const ask: Ask = async (program, args, { env, seconds, doors }) => {
  const own = (await buildLocalPreflightEnv()) ?? process.env
  // An app that the desktop starts has a short search path, so the usual places count too.
  const places = [own.PATH ?? '', ...getSystemCliInstallDirectories(process.platform, homedir())].join(path.delimiter)
  const [file] = await listLocalCommandPaths(program, { env: { ...own, PATH: places }, maxResults: 1 })
  if (!file) return null
  if ((await Promise.all(doors.map(isThere))).includes(true)) return { code: null, stdout: '', stderr: '' }
  const result = await runProcess({
    program: file,
    args,
    env: { ...(withConfiguredProxyEnv(own) ?? own), ...env },
    timeoutMs: seconds * 1000,
    maxOutputBytes: 1024 * 1024
  })
  return { code: result.timedOut || result.outputTruncated ? null : result.code, stdout: result.stdout, stderr: result.stderr }
}

let running: Promise<ReadyProgram[]> | undefined

/** Adds the state of the programs to an answer. Two who ask at the same time share one round. */
export async function withPrograms<T extends object>(wanted: boolean | undefined, status: Promise<T>): Promise<T & { programs?: ReadyProgram[] }> {
  if (!wanted) return status
  running ??= readPrograms(ask).finally(() => (running = undefined))
  const [answer, programs] = await Promise.all([status, running])
  return { ...answer, programs }
}
