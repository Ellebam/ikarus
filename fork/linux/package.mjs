// Makes a changed copy of a built package, for faults.mjs and for the update in service.mjs.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { computeOrcadFullVersion } from '/srv/version/config/scripts/orcad-distribution/server-bundle/orcad-artifact-version.mjs'

export const PLACE = '/srv/faults'
export const SERVER = 'orcad/orcad-server.js'
export const sha = (file) => createHash('sha256').update(fs.readFileSync(file)).digest('hex')
/** Puts a changed text into a file. A text that is not there exactly once stops the run, so no fault is planted into nothing. */
function replace(file, from, to, often = false) {
  const parts = fs.readFileSync(file, 'latin1').split(from)
  if (often ? parts.length < 2 : parts.length !== 2) throw new Error(`${file} has ${parts.length - 1} places with ${from}`)
  fs.writeFileSync(file, parts.join(to), 'latin1')
}
/** The same package with other texts in it and the version that belongs to them. */
export function changed(app, name, places) {
  const folder = `${PLACE}/${name}/${app}`
  fs.mkdirSync(folder, { recursive: true })
  execFileSync('tar', ['-C', folder, '--strip-components=1', '-xf', `/srv/packages/${app}.tar.gz`])
  const chain = [SERVER, 'orcad/orcad-boot.js', 'orcad/orcad.js'].map((file) => path.join(folder, file))
  const known = chain.map(sha)
  const version = () => computeOrcadFullVersion(path.join(folder, 'orcad'), { target: 'linux-x64-glibc' })
  const stated = path.join(folder, 'orcad/.version')
  if (fs.readFileSync(stated, 'utf8').trim() !== version()) throw new Error(`the version of ${app} is made in another way`)
  for (const [file, from, to] of places) replace(path.join(folder, file), from, to)
  // Each start file knows the checksum of the next one.
  for (const at of [0, 1]) if (sha(chain[at]) !== known[at]) replace(chain[at + 1], known[at], sha(chain[at]), true)
  fs.writeFileSync(stated, version())
  const archive = `${PLACE}/${name}/${app}.tar.gz`
  execFileSync('tar', ['-C', path.dirname(folder), '-I', 'gzip -1', '-cf', archive, app])
  fs.rmSync(folder, { recursive: true })
  return archive
}
