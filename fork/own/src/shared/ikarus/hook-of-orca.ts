import { BRAND } from './brand'

/** The script that the hook of Orca runs for Claude, below the home. Without it that hook does nothing. */
export const HOOK_OF_ORCA = '.orca/agent-hooks/claude-hook.sh'

/** Shell words that are true while no other hook tells the same event: one of Orca whose script runs, or our own in the settings of an account. */
export function nobodyElseTells(hooksOfOrca: string): string {
  const ours = `${BRAND.folders.user.slice(2).replaceAll('.', '\\.')}/agent-hooks/claude-hook\\.`
  return `{ others='${ours}'; ! [ -x "\${HOME-}/${HOOK_OF_ORCA}" ] || others="$others|"'${hooksOfOrca}'; ! LC_ALL=C grep -qsE "$others" "\${CLAUDE_CONFIG_DIR:-\${HOME-}/.claude}/settings.json"; }`
}
