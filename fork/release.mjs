// Publishes the files of one build, and only when all of them are there and GitHub proves where they come from.
//   node fork/release.mjs <tag> <commit> <folder with the files> [--dry]
// A release is a draft until GitHub holds each file of fork/release.json with the right checksum. After a fault it stays a draft.
// It is never the newest release of the repository, because the install line of the command reads that one. --dry changes nothing at GitHub.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { lstatSync, readdirSync, readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const WORKFLOW = '.github/workflows/fork-mac.yml'
const gh = (...args) => {
  const { status, stdout, stderr } = spawnSync('gh', args, { encoding: 'utf8', maxBuffer: 1e8 })
  if (status !== 0) throw new Error(`gh ${args.slice(0, 2).join(' ')} failed: ${stderr?.trim().split('\n').at(-1)}`)
  return stdout
}

try {
  const args = process.argv.slice(2)
  const dry = args.includes('--dry')
  const [tag, commit, from, ...rest] = args.filter((one) => one !== '--dry')
  const repo = process.env.GITHUB_REPOSITORY
  const version = /^ikarus-v(\d+\.\d+\.\d+(?:-[0-9a-z.]+)?)$/.exec(tag ?? '')?.[1]
  if (!version || !/^[0-9a-f]{40}$/.test(commit ?? '') || !from || rest.length || !repo) throw new Error('usage: GITHUB_REPOSITORY=<owner/name> node fork/release.mjs ikarus-v<version> <whole commit> <folder> [--dry]')

  const folder = resolve(from)
  const wanted = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'release.json'), 'utf8')).files.map((name) => name.replace('%version%', version)).sort()
  const there = readdirSync(folder).sort()
  const missing = wanted.filter((name) => !there.includes(name))
  const more = there.filter((name) => !wanted.includes(name))
  if (missing.length) throw new Error(`missing for the release: ${missing.join(', ')}`)
  if (more.length) throw new Error(`not in fork/release.json: ${more.join(', ')}`)
  const sums = new Map(wanted.map((name) => {
    const file = join(folder, name)
    if (!lstatSync(file).isFile() || lstatSync(file).size === 0) throw new Error(`${name} is empty or no file`)
    return [name, `sha256:${createHash('sha256').update(readFileSync(file)).digest('hex')}`]
  }))
  // The proof says which workflow made the file, from which branch and from which commit.
  for (const name of wanted) {
    gh('attestation', 'verify', join(folder, name), '--repo', repo, '--signer-workflow', `${repo}/${WORKFLOW}`, '--source-ref', 'refs/heads/main', '--source-digest', commit)
    console.log(`${name} is proven to come from ${commit}`)
  }
  if (dry) {
    console.log(`dry run: ${tag} would be a draft with ${wanted.length} files and then public. Nothing was changed`)
  } else {
    gh('release', 'create', tag, '--repo', repo, '--draft', '--target', commit, '--title', `Ikarus ${version}`, '--notes', `Built from ${commit}.`, '--latest=false')
    console.log(`${tag} is a draft`)
    gh('release', 'upload', tag, '--repo', repo, ...wanted.map((name) => join(folder, name)))
    // What GitHub holds counts, not what was sent.
    const held = JSON.parse(gh('release', 'view', tag, '--repo', repo, '--json', 'isDraft,targetCommitish,assets'))
    const wrong = [
      ...wanted.filter((name) => held.assets.find((one) => one.name === name)?.digest !== sums.get(name)),
      ...held.assets.filter((one) => !sums.has(one.name)).map((one) => one.name)
    ]
    if (wrong.length) throw new Error(`GitHub does not hold the right files, so ${tag} stays a draft: ${wrong.join(', ')}`)
    if (!held.isDraft || held.targetCommitish !== commit) throw new Error(`${tag} is not the draft of ${commit}`)
    gh('release', 'edit', tag, '--repo', repo, '--draft=false', '--latest=false')
    console.log(`${tag} is public`)
  }
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
