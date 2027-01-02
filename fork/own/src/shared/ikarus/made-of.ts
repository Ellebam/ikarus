import source from './source.json'

/** The release, its tree, our commit and our changes, as the build wrote them down. */
export function madeOf(): string {
  const open = source.open.length > 0 ? ` and ${source.open.length} open files` : ''
  return [
    `Made from Orca ${source.release}, tree ${source.tree.slice(0, 12)}`,
    `Commit ${source.commit.slice(0, 12)}, changes ${source.changes.slice(0, 12)}${open}`
  ].join('\n')
}
