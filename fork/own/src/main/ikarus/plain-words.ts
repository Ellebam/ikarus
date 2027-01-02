// Words of other people for a turn of an agent. Some agents start a command, a skill or a file by a sign in front of a
// word, wherever it stands. A space between the sign and the word keeps them text that everybody can still read.
export function plainWords(text: string): string {
  return (
    text
      // A mail address and the middle of a link stay as they are.
      .replace(/(?<![\p{L}\p{N}_./=-])@(?=[^\s@])/gu, '@ ')
      // Some agents look for this sign anywhere, also inside quotes and words.
      .replace(/\$(?=[\p{L}_{(])/gu, '$ ')
      .replace(/(?<![^\s"'`([{<*_>,;:|~])\/(?=[\p{L}_])(?![\w.-]*\/)/gu, '/ ')
      // A shell command starts with any sign. A picture, a row of marks and "not equal" are none.
      .replace(/(?<![^\s"'`([{<*_>,;:|~])!(?!!*(?:[\s=]|$)|\[[^\]\n]*\]\()/gu, '! ')
  )
}
