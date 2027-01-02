// Gets what the server build would download itself, so that it can run without a network: node pins.mjs <release> <folder>
// The release names each file with its checksum. This reads those lines as text and runs nothing of the release.
// The files lie where the release looks first: <folder>/node, and <folder>/watchers for out/.orcad-watchers.
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { argv, exit } from 'node:process'
import { fileURLToPath } from 'node:url'

const TARGET = 'linux-x64-glibc'

// What the release pins: where each file lies at its makers, where it goes, and its checksum.
export function pins(release) {
  const node = readFileSync(join(release, 'src/shared/node-runtime/node-runtime-pin.ts'), 'utf8')
  const packages = readFileSync(join(release, 'pnpm-lock.yaml'), 'utf8')
  const find = (text, pattern, what) => pattern.exec(text)?.slice(1) ?? stop(`the release does not say ${what} the way it did, so fork/linux/pins.mjs needs a look`)
  const [version] = find(node, /^ {2}version: '(\d+\.\d+\.\d+)',$/m, 'its version of Node')
  const headers = `node-v${version}-headers.tar.gz`
  const program = `node-v${version}-linux-x64.tar.gz`
  const quoted = (name) => name.replaceAll('.', '\\.')
  const [headersSum] = find(node, new RegExp(`file: '${quoted(headers)}',\\s*sha256: '([0-9a-f]{64})'`), 'the checksum of the headers of Node')
  const [programSum] = find(node, new RegExp(`archive: '${quoted(program)}',\\s*archiveSha256: '([0-9a-f]{64})'`), 'the checksum of the program Node')
  const [watcher, watcherSum] = find(
    packages,
    new RegExp(`^ {2}'@parcel/watcher-${TARGET}@(\\d+\\.\\d+\\.\\d+)':\\n {4}resolution: \\{integrity: sha512-([A-Za-z0-9+/]+=*)\\}$`, 'm'),
    'the checksum of the watcher'
  )
  const ofNode = (name) => `https://nodejs.org/dist/v${version}/${name}`
  return [
    { from: ofNode(headers), to: join('node', headers), sum: ['sha256', 'hex', headersSum] },
    { from: ofNode(program), to: join('node', program), sum: ['sha256', 'hex', programSum] },
    {
      from: `https://registry.npmjs.org/@parcel/watcher-${TARGET}/-/watcher-${TARGET}-${watcher}.tgz`,
      to: join('watchers', watcher, TARGET, 'package.tgz'),
      sum: ['sha512', 'base64', watcherSum]
    }
  ]
}

export async function get({ from, to, sum: [kind, form, wanted] }, folder, ask = fetch) {
  const answer = await ask(from, { signal: AbortSignal.timeout(300_000) })
  if (!answer.ok) stop(`${from} answers ${answer.status}`)
  const bytes = Buffer.from(await answer.arrayBuffer())
  if (createHash(kind).update(bytes).digest(form) !== wanted) stop(`${from} is not the file that the release names`)
  mkdirSync(dirname(join(folder, to)), { recursive: true })
  writeFileSync(join(folder, to), bytes)
}

function stop(message) {
  throw new Error(message)
}

if (argv[1] && fileURLToPath(import.meta.url) === realpathSync(argv[1])) {
  const [release, folder, ...more] = argv.slice(2)
  try {
    if (!folder || more.length) stop('usage: node pins.mjs <release> <folder>')
    await Promise.all(pins(release).map((pin) => get(pin, folder)))
  } catch (error) {
    console.error(error.message)
    exit(1)
  }
}
