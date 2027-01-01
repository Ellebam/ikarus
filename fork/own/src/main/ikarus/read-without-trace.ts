// SQLite puts two files beside a database that it only reads, and the file functions of Node do not see it.
import fs from 'node:fs'
import { pathToFileURL } from 'node:url'
import { BRAND } from '#shared/ikarus/brand'

const filled = (place: string): boolean => (fs.statSync(place, { throwIfNoEntry: false })?.size ?? 0) > 0

/** Every database of the app is opened with the place that this gives back. */
export function withoutTrace<Place>(place: Place, readOnly: boolean): Place | URL {
  const isShared: unknown = Reflect.get(fs, Symbol.for('ikarus.keepSharedFiles'))
  if (typeof place !== 'string' || !place || place === ':memory:' || typeof isShared !== 'function' || !isShared(place)) {
    return place
  }
  if (!readOnly) {
    throw Object.assign(new Error(`EROFS: ${BRAND.name} does not change files that Orca uses too, open '${place}'`), {
      code: 'EROFS',
      path: place
    })
  }
  // While an agent has it open, both files are there and a plain read adds none.
  if (filled(`${place}-wal`)) {
    if (filled(`${place}-shm`)) {
      return place
    }
    // Without a trace SQLite would leave these entries out and show an old state as the present one.
    throw Object.assign(
      new Error(`${BRAND.name} cannot read the newest entries of '${place}' without changing it, because its file -shm is missing. Start the program that owns it once.`),
      { code: 'ERR_SQLITE_ERROR', path: place }
    )
  }
  const address = pathToFileURL(place)
  address.searchParams.set('immutable', '1')
  return address
}
