// The pictures program on the real release: IKARUS_TREE=<release with our changes and its dependencies> node --test fork/test/pictures.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { after, test } from 'node:test'

const fork = dirname(dirname(fileURLToPath(import.meta.url)))
const real = process.env.IKARUS_TREE && resolve(process.env.IKARUS_TREE)
let PNG
try {
  PNG = real && createRequire(join(real, 'package.json'))('pngjs').PNG
} catch {}
// The program reads and writes its pictures without any package. The reader of the release judges them here.
const needs = { skip: PNG ? false : 'needs IKARUS_TREE with its dependencies' }
const sum = (bytes) => createHash('sha256').update(bytes).digest('hex')

/** A small copy of the release with every place that the program changes. */
function world() {
  const root = mkdtempSync(join(tmpdir(), 'ikarus-pictures-'))
  after(() => rmSync(root, { recursive: true }))
  for (const name of ['pictures.mjs', 'icon']) cpSync(join(fork, name), join(root, 'fork', name), { recursive: true })
  const tree = join(root, 'tree')
  const old = { drawing: 'm 177.81311,248.33334 c 1,2 3,4 5,6 z', view: '0 0 318.60232 202.66667' }
  const put = (path, text) => {
    mkdirSync(dirname(join(tree, path)), { recursive: true })
    writeFileSync(join(tree, path), text)
  }
  put('package.json', '{}')
  put('resources/logo.svg', `<svg viewBox="${old.view}"><path d="${old.drawing}"/></svg>`)
  put('resources/build/Assets.car', 'old')
  for (const name of ['blue', 'watercolor']) put(`src/renderer/src/assets/app-icons/orca-${name}-preview.webp`, 'old')
  put('src/a/Logo.tsx', `<svg viewBox="${old.view}">\n  <g transform="translate(-6.6666669,-70.666669)">\n    <path d="${old.drawing}" />\n</g></svg>\n`)
  put('mobile/src/Logo.tsx', `const aspectRatio = 318.6 / 202.67\n<Svg viewBox="${old.view}"><Path d="${old.drawing}" /></Svg>\n`)
  for (const path of spawnSync(process.execPath, [join(root, 'fork/pictures.mjs'), '--list'], { encoding: 'utf8' }).stdout.trim().split('\n')) if (!existsSync(join(tree, path))) put(path, 'old')
  const run = () => spawnSync(process.execPath, [join(root, 'fork/pictures.mjs'), tree], { encoding: 'utf8' })
  return { root, tree, put, run, read: (path) => readFileSync(join(tree, path)) }
}

test('every picture is ours and has the size that the release expects', needs, () => {
  const w = world()
  const result = w.run()
  assert.equal(result.status, 0, result.stderr)
  const size = (path) => { const { width, height } = PNG.sync.read(w.read(path)); return `${width}x${height}` }
  assert.equal(size('resources/build/icon.png'), '1024x1024')
  assert.equal(size('resources/icon.png'), '256x256')
  assert.equal(size('resources/tray/orca-menu-barTemplate@2x.png'), '44x28')
  assert.equal(size('resources/build/dmg-background@2x.png'), '1200x720')
  const icon = PNG.sync.read(w.read('resources/build/icon.png'))
  const at = (x, y) => [...icon.data.subarray((y * 1024 + x) * 4, (y * 1024 + x) * 4 + 4)]
  assert.deepEqual(at(20, 20), [0, 0, 0, 0], 'the Mac shape has a clear margin')
  assert.deepEqual(at(512, 512), [255, 209, 102, 255], 'the sun is in the middle')
  const tray = PNG.sync.read(w.read('resources/tray/orca-menu-barTemplate.png'))
  assert.ok(tray.data.some((value, i) => i % 4 === 3 && value > 0), 'the menu bar shows something')
  assert.ok(tray.data.every((value, i) => i % 4 === 3 || value === 0), 'and only in black, the system colours it')
  const icns = w.read('resources/build/icon.icns')
  assert.equal(icns.toString('latin1', 0, 4), 'icns')
  assert.equal(icns.readUInt32BE(4), icns.length)
  const ico = w.read('resources/build/icon.ico')
  assert.equal(ico.readUInt16LE(4), 6)
})

test('a drawing in the code is ours too, and the layered icon is gone', () => {
  const w = world()
  assert.equal(w.run().status, 0)
  const mark = /\bd="([^"]+)"/.exec(readFileSync(join(fork, 'icon/mark.svg'), 'utf8'))[1]
  for (const path of ['resources/logo.svg', 'src/a/Logo.tsx', 'mobile/src/Logo.tsx']) {
    const text = w.read(path).toString()
    assert.ok(text.includes(`d="${mark}"`) && text.includes('viewBox="0 0 400 400"') && !/318\.6|177\.81|translate/.test(text), text)
  }
  assert.ok(!existsSync(join(w.tree, 'resources/build/Assets.car')))
  for (const name of ['blue', 'watercolor']) assert.ok(!existsSync(join(w.tree, `src/renderer/src/assets/app-icons/orca-${name}-preview.webp`)), name)
  const before = w.read('src/a/Logo.tsx')
  const again = w.run()
  assert.equal(again.status, 0, again.stderr)
  assert.deepEqual(w.read('src/a/Logo.tsx'), before)
})

test('the phone app keeps what its own build needs', () => {
  const w = world()
  const kept = { 'mobile/assets/fonts/a.ttf': 'font', 'mobile/ikarus/icons/prod.icon/Assets/logo.svg': '<svg id="theirs"/>' }
  for (const [path, text] of Object.entries(kept)) w.put(path, text)
  const logo = 'export function OrcaLogo({ size = 24, color }: { size?: number; color?: string }) {'
  w.put('mobile/src/Logo.tsx', `${logo}\n${w.read('mobile/src/Logo.tsx')}`)
  assert.equal(w.run().status, 0)
  for (const [path, text] of Object.entries(kept)) assert.equal(w.read(path).toString(), text)
  assert.ok(w.read('mobile/src/Logo.tsx').toString().startsWith(logo))
})

test('a picture that the release moved stops, and so does a drawing of a new shape', () => {
  const moved = world()
  rmSync(join(moved.tree, 'resources/icon.png'))
  assert.match(moved.run().stderr, /resources\/icon\.png is not in the release/)
  const shape = world()
  shape.put('src/b.tsx', '<path d="M1 1" /> // 318.60232 202.66667\n')
  assert.match(shape.run().stderr, /src\/b\.tsx: .*drawing/)
  const more = world()
  more.put('resources/app-icons/orca-new.png', 'new')
  assert.match(more.run().stderr, /orca-new\.png: a new picture/)
  const small = world()
  small.put('src/renderer/src/assets/app-icons/orca-new-preview.webp', 'new')
  assert.match(small.run().stderr, /orca-new-preview\.webp: a new picture/)
})

test('a source that was changed without drawing it again stops', () => {
  const w = world()
  writeFileSync(join(w.root, 'fork/icon/icon.svg'), readFileSync(join(w.root, 'fork/icon/icon.svg'), 'utf8').replace('#0d1229', '#ffffff'))
  assert.match(w.run().stderr, /render\.sh/)
})

test('the real release: no picture is the one of the makers', { skip: real ? false : 'needs IKARUS_TREE' }, () => {
  const list = spawnSync(process.execPath, [join(fork, 'pictures.mjs'), '--list'], { encoding: 'utf8' }).stdout.trim().split('\n')
  const w = world()
  w.run()
  for (const path of list.filter((one) => one !== 'resources/build/Assets.car')) assert.equal(sum(readFileSync(join(real, path))), sum(w.read(path)), path)
  assert.ok(!readdirSync(join(real, 'resources/build')).includes('Assets.car'))
})

test('the real release: the Mac is not led to the layered icon, and the settings and a browser show our icons', { skip: real ? false : 'needs IKARUS_TREE' }, () => {
  const text = (path) => readFileSync(join(real, path), 'utf8')
  assert.doesNotMatch(text('config/electron-builder.config.cjs'), /CFBundleIconName|'resources\/build\/Assets\.car'/)
  const shown = [...text('src/renderer/src/components/settings/appearance/app-icon-urls.ts').matchAll(/from '(.*)\?url'/g)].map((m) => m[1].replace(/^(\.\.\/)+/, ''))
  assert.deepEqual(shown, ['resources/icon.png', 'resources/app-icons/orca-watercolor.png', 'resources/app-icons/orca-blue.png'])
  assert.match(text('src/renderer/web-index.html'), /<link rel="icon" type="image\/png" href="\.\.\/\.\.\/resources\/icon\.png" \/>/, 'a browser shows our icon too')
})
