import { accessSync, constants, readFileSync } from 'node:fs'

/**
 * The words before a command that make the kernel stop it before the server when memory runs out.
 * A shell would do the same, but a small one drops entries of the environment, such as exported functions.
 */
export function stopFirst(now = '/proc/self/oom_score_adj', tool = '/usr/bin/choom'): string[] {
  try {
    accessSync(tool, constants.X_OK)
    // Nobody may lower the number, and the tool would then start nothing.
    return [tool, '-n', String(Math.max(500, Number(readFileSync(now, 'utf8')))), '--']
  } catch {
    return []
  }
}
