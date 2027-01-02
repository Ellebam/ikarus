// Names of fields whose value never belongs in a log, whoever wrote the line.
const FIELD =
  /(\b\w*(?:token|ticket|secret|password|nonce|proof|credential|(?:secret|private|public|shared)key)(?:b64|hash)?["']?\s*[:=]\s*)(?:(["'])(?:\\.|(?!\2)[^\\\r\n])*(\2?)|(?:Bearer\s+)?[^\s;,&}"'#]+)/gi
const PAIRING_LINK = /\b(orca|ikarus(?:-\w+)?):\/\/pair[^\s"']*/gi

/** Goes over a line of the log before the rules of the release do. */
export function hideMore(text: string): string {
  return text
    .replace(PAIRING_LINK, '$1://pair[redacted]')
    .replace(FIELD, (_match, name: string, quote = '', end = '') => `${name}${quote}[redacted]${end}`)
}
