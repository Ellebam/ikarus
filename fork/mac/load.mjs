// Loads the files of fork/mac/load.json into a folder and runs nothing of them: node fork/mac/load.mjs <folder> [list]
// A file counts only with the checksum of the list. One that is there already and right is not loaded again.
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const sum = (bytes) => createHash('sha256').update(bytes).digest('hex')

/** Where a file goes. Electron's own loader looks below the checksum of the folder in the address. */
export const placeOf = ({ address, place }) => place.replace('@address', sum(address.slice(0, address.lastIndexOf('/'))))

async function load({ address, sha256 }) {
  let last
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    try {
      const answer = await fetch(address, { signal: AbortSignal.timeout(300000) })
      if (!answer.ok) throw new Error(`answer ${answer.status}`)
      const bytes = Buffer.from(await answer.arrayBuffer())
      if (sum(bytes) !== sha256) throw new Error(`has the checksum ${sum(bytes)}`)
      return bytes
    } catch (error) {
      last = error
      if (attempt < 3) await new Promise((done) => setTimeout(done, attempt * 1000))
    }
  }
  throw new Error(`${address} ${last.message}, and not the file of the list`)
}

export async function loadAll(folder, { files }) {
  for (const file of files) {
    const to = join(folder, placeOf(file))
    try {
      if (sum(readFileSync(to)) === file.sha256) continue
    } catch {}
    const bytes = await load(file)
    mkdirSync(dirname(to), { recursive: true })
    // Under its name only when it is whole.
    writeFileSync(`${to}.part`, bytes)
    renameSync(`${to}.part`, to)
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [folder, list = join(dirname(fileURLToPath(import.meta.url)), 'load.json')] = process.argv.slice(2)
  if (!folder) {
    console.error('usage: node fork/mac/load.mjs <folder> [list]')
    process.exit(1)
  }
  const wanted = JSON.parse(readFileSync(list, 'utf8'))
  try {
    await loadAll(folder, wanted)
  } catch (error) {
    console.error(`Stopped: ${error.message}`)
    process.exit(1)
  }
  console.log(`${wanted.files.length} files for the Mac are there`)
}
