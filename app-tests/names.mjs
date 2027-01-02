// Gives the tests of Orca our name for a folder, in the copies inside the container. So they guard the folder of Ikarus too.

/**
 * names is names.json, texts are all test files that carry one of the names, as file -> text. Returns the changed texts.
 * Throws when a name stands in more or fewer places or files than saved, so a new release cannot slip past the list.
 */
export function rename(names, texts) {
  const changed = {}
  for (const { from, to, places, files, only } of names) {
    // Only the whole word: no letter, digit or dash joins it.
    const word = new RegExp(`(?<![\\w-])${from.replaceAll('.', '\\.')}(?![\\w-])`, 'g')
    let [found, held] = [0, 0]
    for (const file of only ?? Object.keys(texts)) {
      const text = changed[file] ?? texts[file] ?? ''
      const here = [...text.matchAll(word)].length
      if (!here) continue
      changed[file] = text.replace(word, to)
      found += here
      held++
    }
    if (found !== places || held !== files) {
      throw new Error(`${from} stands in ${found} places of ${held} test files, and app-tests/names.json says ${places} of ${files}. Read the new ones and repair the list`)
    }
  }
  return changed
}
