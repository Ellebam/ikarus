// The pictures program on the real release: IKARUS_TREE=<release with our changes and its dependencies> node --test fork/test/pictures.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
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
  assert.deepEqual(at(200, 300), [255, 207, 70, 255], 'a wing is at its place')
  const light = PNG.sync.read(w.read('resources/app-icons/orca-watercolor.png'))
  assert.deepEqual([...light.data.subarray((140 * 1024 + 512) * 4, (140 * 1024 + 512) * 4 + 4)], [240, 238, 231, 255], 'the light place has the light drawing')
  const tray = PNG.sync.read(w.read('resources/tray/orca-menu-barTemplate.png'))
  assert.ok(tray.data.some((value, i) => i % 4 === 3 && value > 0), 'the menu bar shows something')
  assert.ok(tray.data.every((value, i) => i % 4 === 3 || value === 0), 'and only in black, the system colours it')
  const columns = Array.from({ length: 22 }, (_, x) => Array.from({ length: 14 }, (_, y) => tray.data[(y * 22 + x) * 4 + 3]).some((value) => value > 0))
  assert.ok(columns.filter(Boolean).length >= 20, 'and it fills the width that the menu bar gives')
  const icns = w.read('resources/build/icon.icns')
  assert.equal(icns.toString('latin1', 0, 4), 'icns')
  assert.equal(icns.readUInt32BE(4), icns.length)
  const ico = w.read('resources/build/icon.ico')
  assert.equal(ico.readUInt16LE(4), 6)
  // The small drawing has no body, so it ends higher than the icon.
  const sizes = Array.from({ length: 6 }, (_, i) => [ico[6 + 16 * i] || 256, ico.subarray(ico.readUInt32LE(18 + 16 * i), ico.readUInt32LE(18 + 16 * i) + ico.readUInt32LE(14 + 16 * i))])
  const end = ([side, bytes]) => {
    const { data } = PNG.sync.read(bytes)
    let lowest = 0
    for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) if (data[(y * side + x) * 4] > 200) lowest = y
    return lowest / side
  }
  for (const one of sizes) assert.ok(one[0] <= 32 ? end(one) < 0.75 : end(one) > 0.78, `${one[0]}: the wrong drawing`)
})

test('a drawing in the code is ours too, and the layered icon is gone', () => {
  const w = world()
  assert.equal(w.run().status, 0)
  const source = readFileSync(join(fork, 'icon/mark.svg'), 'utf8')
  const mark = /\bd="([^"]+)"/.exec(source)[1]
  const view = /viewBox="[^"]+"/.exec(source)[0]
  for (const path of ['resources/logo.svg', 'src/a/Logo.tsx', 'mobile/src/Logo.tsx']) {
    const text = w.read(path).toString()
    assert.ok(text.includes(`d="${mark}"`) && text.includes(view) && !/318\.6|177\.81|translate/.test(text), text)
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

test('whatever is new in a folder of our pictures stops, in any form', () => {
  for (const path of ['resources/build/new.PNG', 'resources/tray/new.gif', 'resources/app-icons/new.avif', 'resources/build/icon.icon/icon.json', 'resources/build/new']) {
    const w = world()
    w.put(path, 'new')
    const { status, stderr } = w.run()
    assert.equal(status, 1, path)
    assert.ok(stderr.startsWith(`${path}: a new picture`), stderr)
  }
  const link = world()
  symlinkSync('icon.png', join(link.tree, 'resources/build/link.png'))
  assert.match(link.run().stderr, /^resources\/build\/link\.png: a new picture/)
  const settings = world()
  settings.put('resources/build/entitlements.mac.plist', '<plist/>')
  assert.equal(settings.run().status, 0, 'a file of settings is no picture')
})

test('the old drawing with shorter numbers or in another kind of file stops', () => {
  for (const [path, text] of [['src/b.jsx', '<path d="m 177.81311,248.33334 c 1,2" />'], ['src/b.mjs', "const view = '0 0 318.60232 202.66667'"], ['src/b.tsx', '<svg viewBox="0 0 318.6 202.67" />'], ['src/c.tsx', '<path d="m177.8 248.3c1 2" />']]) {
    const w = world()
    w.put(path, text)
    const { status, stderr } = w.run()
    const changed = status === 0 && !/177\.8|318\.6/.test(w.read(path).toString())
    assert.ok(changed || stderr.includes(`${path}: a drawing of the makers`), `${path} passed unseen`)
  }
})

test('a source that was changed without drawing it again stops', () => {
  const w = world()
  writeFileSync(join(w.root, 'fork/icon/icon.svg'), readFileSync(join(w.root, 'fork/icon/icon.svg'), 'utf8').replace('#03060c', '#ffffff'))
  assert.match(w.run().stderr, /render\.sh/)
})

test('the real release: no picture is the one of the makers', needs, () => {
  const list = spawnSync(process.execPath, [join(fork, 'pictures.mjs'), '--list'], { encoding: 'utf8' }).stdout.trim().split('\n')
  const w = world()
  w.run()
  for (const path of list.filter((one) => one !== 'resources/build/Assets.car')) assert.equal(sum(readFileSync(join(real, path))), sum(w.read(path)), path)
  assert.ok(!readdirSync(join(real, 'resources/build')).includes('Assets.car'))
  assert.deepEqual(readdirSync(join(real, 'src/renderer/src/assets/app-icons')), [], 'the two old previews are gone')
  assert.equal(readFileSync(join(real, 'resources/logo.svg'), 'utf8'), w.read('resources/logo.svg').toString())
  // The drawing in the code, in any form of its numbers. Packages and the source of the layered icon do not go into the app.
  const left = []
  const look = (place) => {
    for (const entry of readdirSync(join(real, place), { withFileTypes: true })) {
      const path = `${place}/${entry.name}`
      if (entry.isDirectory()) { if (entry.name !== 'node_modules' && path !== 'resources/icon-source') look(path) }
      else if (entry.isFile() && /\.([cm]?[jt]sx?|svg|html|css)$/.test(path) && /177\.81?\d*[ ,]+248\.3|318\.6\d*[ ,/]+202\.6/.test(readFileSync(join(real, path), 'utf8'))) left.push(path)
    }
  }
  for (const place of ['src', 'mobile/src', 'mobile/app', 'resources']) look(place)
  assert.deepEqual(left, [])
})

test('the real release: the Mac is not led to the layered icon, and the settings and a browser show our icons', { skip: real ? false : 'needs IKARUS_TREE' }, () => {
  const text = (path) => readFileSync(join(real, path), 'utf8')
  assert.doesNotMatch(text('config/electron-builder.config.cjs'), /CFBundleIconName|'resources\/build\/Assets\.car'/)
  const shown = [...text('src/renderer/src/components/settings/appearance/app-icon-urls.ts').matchAll(/from '(.*)\?url'/g)].map((m) => m[1].replace(/^(\.\.\/)+/, ''))
  assert.deepEqual(shown, ['resources/icon.png', 'resources/app-icons/orca-watercolor.png', 'resources/app-icons/orca-blue.png'])
  assert.match(text('src/renderer/web-index.html'), /<link rel="icon" type="image\/png" href="\.\.\/\.\.\/resources\/icon\.png" \/>/, 'a browser shows our icon too')
})
