import { accessSync, constants, readFileSync } from 'node:fs'

/** The server has 200. A small limit, such as 1 GB, needs this distance, because the server itself takes half of it. */
const MORE = 900

/**
 * The words before a command that make the kernel stop it before the server when memory runs out.
 * A shell would do the same, but a small one drops entries of the environment, such as exported functions.
 */
export function stopFirst(now = '/proc/self/oom_score_adj', tool = '/usr/bin/choom'): string[] {
  try {
    accessSync(tool, constants.X_OK)
    // Nobody may lower the number, and the tool would then start nothing.
    return [tool, '-n', String(Math.max(MORE, Number(readFileSync(now, 'utf8')))), '--']
  } catch {
    return []
  }
}

/** The same for an agent that the server starts itself, without a terminal and in its own group. */
export function stopAgentFirst<Spec extends { program: string; args: string[] }>(spec: Spec, before = stopFirst()): Spec {
  const [program, ...words] = before
  return program ? { ...spec, program, args: [...words, spec.program, ...spec.args] } : spec
}
