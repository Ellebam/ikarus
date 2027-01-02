/** Names the file with the arguments that give Codex our hook for one start. Each line is the value of one `-c`. */
export const CODEX_START = 'IKARUS_CODEX_START'

// True while a hook of Orca tells the same, so its entry is there and the script that it names too.
const SCRIPT_OF_ORCA = `test -r "$HOME/.orca/agent-hooks/codex-hook.sh" -a -x "$HOME/.orca/agent-hooks/codex-hook.sh"`
const ENTRY_OF_ORCA = `grep -qs 'agent-hooks/codex-hook[.]'`

/** Ours go first, so a hook or a ban that the person gives on the command line wins. For bash and zsh. */
export const posixCodexStart = `    if [[ "$__orca_codex_identity" != 0 && -r "\${${CODEX_START}:-}" ]] && ! { ${SCRIPT_OF_ORCA} && ${ENTRY_OF_ORCA} "\${CODEX_HOME:-$HOME/.codex}/hooks.json"; }; then
      local __ikarus_line
      local -a __ikarus_start
      __ikarus_start=()
      while IFS= read -r __ikarus_line; do __ikarus_start+=(-c "$__ikarus_line"); done < "$${CODEX_START}"
      set -- "\${__ikarus_start[@]}" "$@"
    fi`

export const fishCodexStart = (sharedServer: string): string => `    set -l __ikarus_home "$CODEX_HOME"
    test -n "$__ikarus_home"; or set __ikarus_home "$HOME/.codex"
    if test "$ORCA_CODEX_ISOLATE" != 0; and test -r "$${CODEX_START}"; and not string match -qr -- '${sharedServer}' $argv; and not begin; ${SCRIPT_OF_ORCA}; and ${ENTRY_OF_ORCA} "$__ikarus_home/hooks.json"; end
      set -l __ikarus_start
      while read -l __ikarus_line
        set __ikarus_start $__ikarus_start -c "$__ikarus_line"
      end < "$${CODEX_START}"
      set argv $__ikarus_start $argv
    end`
