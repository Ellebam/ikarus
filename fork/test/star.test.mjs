// The star on the real release: IKARUS_TREE=<release with our changes> node --test fork/test/star.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { test } from 'node:test'

const tree = process.env.IKARUS_TREE && resolve(process.env.IKARUS_TREE)
const needs = { skip: tree ? false : 'needs IKARUS_TREE' }
const OURS = 'https://github.com/Ellebam/ikarus'
/** Each place that a person clicks to give a star, with the line that only the click reaches. */
const CLICKS = {
  'src/renderer/src/components/onboarding/landing/Landing.tsx': /window\.api\.gh\.starOrca\('landing'\)/,
  'src/renderer/src/components/settings/general/GeneralSupportSection.tsx': /window\.api\.gh\.starOrca\('settings'\)/,
  'src/renderer/src/components/star-nag/StarNagCardBody.tsx': /window\.api\.starNag\.starOrca\(\)/
}
/** Our own list of the calls that are closed. It has to name the makers. */
const CLOSED = 'src/shared/ikarus/calls.ts'
/** Without the folders of packages. Their links lead in circles, and a recursive listing follows them. */
const files = (folder) =>
  readdirSync(join(tree, folder), { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    return entry.isDirectory() ? (entry.name === 'node_modules' ? [] : files(path)) : [path]
  })
const code = () =>
  ['src', 'mobile/src', 'mobile/app']
    .flatMap(files)
    .filter((path) => /\.tsx?$/.test(path) && !/\.test\.|fixture/.test(path) && path !== CLOSED)
    .map((path) => ({ path, text: readFileSync(join(tree, path), 'utf8') }))

test('no place that reads or gives a star names the repository of the makers', needs, () => {
  const about = code().filter(({ text }) => /user\/starred|starOrca|checkOrcaStarred|<Star\b|StarNag/.test(text))
  assert.ok(about.length > 15, `only ${about.length} places found`)
  assert.deepEqual(about.filter(({ text }) => /stablyai\/orca/.test(text)).map(({ path }) => path), [])
  const leads = about.filter(({ text }) => text.includes(`'${OURS}'`)).map(({ path }) => path.split('/').at(-1))
  assert.deepEqual(leads.sort(), ['GeneralSupportSection.tsx', 'Landing.tsx', 'StarNagCard.tsx'])
})

test('only one file speaks with GitHub about stars, and only about ours', needs, () => {
  const asks = code().filter(({ text }) => text.includes('user/starred'))
  assert.deepEqual(asks.map(({ path }) => path), ['src/main/github/client/fetch/orca-star.ts'])
  assert.match(asks[0].text, /^export const ORCA_REPO = 'Ellebam\/ikarus'$/m)
  for (const [, whose] of asks[0].text.matchAll(/user\/starred\/([^`'"]*)/g)) assert.equal(whose, '${ORCA_REPO}')
})

test('a star is given only by a click', needs, () => {
  const gives = code().filter(({ path, text }) => path.startsWith('src/renderer/') && /\.starOrca\(/.test(text))
  assert.deepEqual(gives.map(({ path }) => path).sort(), Object.keys(CLICKS))
  for (const { path, text } of gives) {
    assert.equal(text.match(/\.starOrca\(/g).length, 1, path)
    const [before] = text.split(CLICKS[path])
    const handler = [...before.matchAll(/const (\w+) = async \(/g)].findLast(([, name]) => /^handle/.test(name))?.[1]
    assert.ok(handler, `${path} gives the star outside of a handler`)
    const uses = [...text.matchAll(new RegExp(`.*\\b${handler}\\b.*`, 'g'))].map(([line]) => line.trim()).filter((line) => !line.startsWith(`const ${handler}`))
    assert.ok(uses.length > 0 && uses.every((line) => line.startsWith('onClick=')), `${path}: ${uses.join(' | ')}`)
  }
})

test('the help menu and the feedback window lead to our repository', needs, () => {
  const places = { 'chrome/HelpMenuItems.tsx': [/^const GITHUB_URL = '(.*)'$/m, OURS], 'sidebar-feedback/SidebarFeedbackDialog.tsx': [/^const GITHUB_ISSUES_URL = '(.*)'$/m, `${OURS}/issues/`] }
  for (const [path, [link, wanted]] of Object.entries(places)) {
    assert.equal(link.exec(readFileSync(join(tree, 'src/renderer/src/components/sidebar', path), 'utf8'))?.[1], wanted, path)
  }
})
