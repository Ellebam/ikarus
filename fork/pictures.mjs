// Puts our icon and our mark in the place of each picture of Orca: node fork/pictures.mjs <folder of the release>
// All of them are made from fork/icon. To change the icon, change icon.svg and mark.svg there and run fork/icon/render.sh.
import { createHash } from 'node:crypto'
import { existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { crc32, deflateSync, inflateSync } from 'node:zlib'

const source = join(dirname(fileURLToPath(import.meta.url)), 'icon')
const DAY = [126, 178, 221]
const SAND = [240, 226, 200]

/** The shape of an app on the Mac: a rounded square of 824 on a clear field of 1024. */
const onMac = (size, ground) => (art) => art.shape(size, 824 / 1024, 0.225, ground)
const square = (size) => (art) => art.scale(art.icon, size, size)
const mark = (width, height, share, colour) => (art) => art.place(width, height, share, colour)

const PICTURES = {
  'resources/build/icon.png': onMac(1024),
  'resources/build/icon.icns': (art) => art.icns(),
  'resources/build/icon.ico': (art) => art.ico(),
  'resources/build/dmg-background.png': (art) => art.place(600, 360, 0.2, [214, 160, 60], SAND),
  'resources/build/dmg-background@2x.png': (art) => art.place(1200, 720, 0.2, [214, 160, 60], SAND),
  'resources/icon.png': onMac(256),
  'resources/icon-dev.png': onMac(256, DAY),
  'resources/icon-dev-mac.png': onMac(256, DAY),
  'resources/app-icons/orca-blue.png': onMac(1024, DAY),
  'resources/app-icons/orca-watercolor.png': onMac(1024, SAND),
  'resources/app-icons/orca-watercolor-mac.png': onMac(1024, SAND),
  'resources/tray/orca-menu-barTemplate.png': mark(22, 14, 1, [0, 0, 0]),
  'resources/tray/orca-menu-barTemplate@2x.png': mark(44, 28, 1, [0, 0, 0]),
  'mobile/assets/icon.png': square(1024),
  'mobile/assets/adaptive-icon.png': mark(1024, 1024, 0.5, [255, 209, 102]),
  'mobile/assets/splash-icon.png': mark(400, 255, 1, [255, 209, 102]),
  'mobile/assets/favicon.png': square(48),
  'mobile/assets/notification-icon.png': mark(56, 56, 1, [255, 255, 255])
}
/** These go. The layered icon of newer Macs can only be made with the tools of Apple, and without it the Mac takes icon.icns.
 * The two small ones are not loaded any more (fork/seam/pictures), and a build that still asks for one stops. */
const GONE = ['resources/build/Assets.car', 'src/renderer/src/assets/app-icons/orca-blue-preview.webp', 'src/renderer/src/assets/app-icons/orca-watercolor-preview.webp']
/** In these folders each picture shows the mark of the app, so a new one there is a new one for us too. */
const ONLY_MARKS = ['resources/app-icons', 'resources/tray', 'resources/build', 'src/renderer/src/assets/app-icons']
const LOGO = 'resources/logo.svg'
/** The start and the size of the old drawing, also with shorter numbers. */
const DRAWN = /177\.81?\d*[ ,]+248\.3|318\.6\d*[ ,/]+202\.6/

const PNG = Buffer.from('\x89PNG\r\n\x1a\n', 'latin1')
/** Reads the two pictures that render.sh draws: 8 bits for each colour, with or without the clear part. */
function read(name) {
  const bytes = readFileSync(join(source, name))
  const [width, height] = [bytes.readUInt32BE(16), bytes.readUInt32BE(20)]
  const colours = { 2: 3, 6: 4 }[bytes[25]]
  if (!bytes.subarray(0, 8).equals(PNG) || bytes[24] !== 8 || !colours || bytes[28] !== 0) throw new Error(`fork/icon/${name} is no picture of fork/icon/render.sh`)
  const parts = []
  for (let at = 8; at < bytes.length; at += bytes.readUInt32BE(at) + 12) if (bytes.toString('latin1', at + 4, at + 8) === 'IDAT') parts.push(bytes.subarray(at + 8, at + 8 + bytes.readUInt32BE(at)))
  const raw = inflateSync(Buffer.concat(parts))
  const row = width * colours
  const lines = Buffer.alloc(row * height)
  for (let y = 0; y < height; y++) for (let x = 0; x < row; x++) {
    const at = y * row + x
    const left = x < colours ? 0 : lines[at - colours]
    const up = y === 0 ? 0 : lines[at - row]
    const corner = x < colours || y === 0 ? 0 : lines[at - row - colours]
    const [a, b, c] = [Math.abs(up - corner), Math.abs(left - corner), Math.abs(left + up - 2 * corner)]
    const guess = [0, left, up, (left + up) >> 1, a <= b && a <= c ? left : b <= c ? up : corner][raw[y * (row + 1)]]
    lines[at] = raw[y * (row + 1) + 1 + x] + guess
  }
  const data = Buffer.alloc(width * height * 4, 255)
  for (let i = 0; i < width * height; i++) lines.copy(data, i * 4, i * colours, (i + 1) * colours)
  return { width, height, data }
}
function write({ width, height, data }) {
  const part = (kind, body) => {
    const named = Buffer.concat([Buffer.from(kind, 'latin1'), body])
    const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)]
    size.writeUInt32BE(body.length)
    sum.writeUInt32BE(crc32(named))
    return Buffer.concat([size, named, sum])
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(width)
  head.writeUInt32BE(height, 4)
  head.set([8, 6], 8)
  const lines = Buffer.alloc((width * 4 + 1) * height)
  for (let y = 0; y < height; y++) data.copy(lines, y * (width * 4 + 1) + 1, y * width * 4, (y + 1) * width * 4)
  return Buffer.concat([PNG, part('IHDR', head), part('IDAT', deflateSync(lines, { level: 9 })), part('IEND', Buffer.alloc(0))])
}

function artist() {
  const icon = read('icon.png')
  const shape = read('mark.png')
  const empty = (width, height) => ({ width, height, data: Buffer.alloc(width * height * 4) })
  /** Each new point is the middle of the area that it covers in the old picture. */
  function scale(from, width, height) {
    const to = empty(width, height)
    const spans = (small, big) => Array.from({ length: small }, (_, i) => {
      const [a, b] = [i * big / small, (i + 1) * big / small]
      const parts = []
      for (let at = Math.floor(a); at < Math.min(Math.ceil(b), big); at++) parts.push([at, Math.min(b, at + 1) - Math.max(a, at)])
      return parts
    })
    const columns = spans(width, from.width)
    spans(height, from.height).forEach((rows, y) => columns.forEach((cells, x) => {
      let [red, green, blue, alpha, area] = [0, 0, 0, 0, 0]
      for (const [row, tall] of rows) for (const [column, wide] of cells) {
        const at = (row * from.width + column) * 4
        const part = tall * wide
        const seen = part * from.data[at + 3]
        red += from.data[at] * seen
        green += from.data[at + 1] * seen
        blue += from.data[at + 2] * seen
        alpha += seen
        area += part
      }
      if (alpha > 0) to.data.set([red / alpha, green / alpha, blue / alpha, alpha / area].map(Math.round), (y * width + x) * 4)
    }))
    return to
  }
  /** Puts one picture over another. */
  function over(below, above, left, top) {
    for (let y = 0; y < above.height; y++) for (let x = 0; x < above.width; x++) {
      const [a, b] = [(y * above.width + x) * 4, ((y + top) * below.width + x + left) * 4]
      const seen = above.data[a + 3] / 255
      const rest = (below.data[b + 3] / 255) * (1 - seen)
      if (seen + rest === 0) continue
      for (let i = 0; i < 3; i++) below.data[b + i] = Math.round((above.data[a + i] * seen + below.data[b + i] * rest) / (seen + rest))
      below.data[b + 3] = Math.round((seen + rest) * 255)
    }
    return below
  }
  const filled = (width, height, colour) => {
    const picture = empty(width, height)
    for (let at = 0; at < picture.data.length; at += 4) picture.data.set([...colour, 255], at)
    return picture
  }
  function marked(width, height, share, colour, ground) {
    const size = Math.round(Math.min(width, height) * share)
    const small = scale(shape, size, size)
    for (let at = 0; at < small.data.length; at += 4) if (small.data[at + 3] > 0) small.data.set(colour, at)
    return over(ground ? filled(width, height, ground) : empty(width, height), small, Math.floor((width - size) / 2), Math.floor((height - size) / 2))
  }
  function rounded(size, share, corner, ground) {
    const inner = Math.round(size * share)
    const picture = ground ? marked(inner, inner, 0.7, icon.data.subarray(0, 3), ground) : scale(icon, inner, inner)
    const radius = inner * corner
    for (let y = 0; y < inner; y++) for (let x = 0; x < inner; x++) {
      const far = (at) => Math.max(radius - at - 0.5, at + 0.5 - (inner - radius), 0)
      const inside = Math.min(1, Math.max(0, radius + 0.5 - Math.hypot(far(x), far(y))))
      picture.data[(y * inner + x) * 4 + 3] *= inside
    }
    const edge = Math.floor((size - inner) / 2)
    return over(empty(size, size), picture, edge, edge)
  }
  const big = rounded(1024, 824 / 1024, 0.225)
  const sized = (size) => write(size === 1024 ? big : scale(big, size, size))
  return {
    icon,
    scale: (...all) => write(scale(...all)),
    place: (...all) => write(marked(...all)),
    shape: (...all) => write(rounded(...all)),
    icns() {
      const parts = [['ic11', 32], ['ic12', 64], ['ic07', 128], ['ic13', 256], ['ic08', 256], ['ic14', 512], ['ic09', 512], ['ic10', 1024]].map(([kind, size]) => {
        const bytes = sized(size)
        const head = Buffer.alloc(8)
        head.write(kind, 'latin1')
        head.writeUInt32BE(bytes.length + 8, 4)
        return Buffer.concat([head, bytes])
      })
      const head = Buffer.from('icns\0\0\0\0', 'latin1')
      head.writeUInt32BE(8 + parts.reduce((sum, part) => sum + part.length, 0), 4)
      return Buffer.concat([head, ...parts])
    },
    ico() {
      const all = [256, 128, 64, 48, 32, 16].map((size) => [size, write(rounded(size, 0.96, 0.225))])
      const head = Buffer.alloc(6 + 16 * all.length)
      head.writeUInt16LE(1, 2)
      head.writeUInt16LE(all.length, 4)
      let at = head.length
      all.forEach(([size, bytes], i) => {
        const entry = 6 + 16 * i
        head.set([size % 256, size % 256, 0, 0, 1, 0, 32, 0], entry)
        head.writeUInt32LE(bytes.length, entry + 8)
        head.writeUInt32LE(at, entry + 12)
        at += bytes.length
      })
      return Buffer.concat([head, ...all.map(([, bytes]) => bytes)])
    }
  }
}

function files(root, place, links = false) {
  if (!existsSync(join(root, place))) return []
  return readdirSync(join(root, place), { withFileTypes: true }).flatMap((entry) => {
    const path = `${place}/${entry.name}`
    if (entry.name === 'node_modules') return []
    return entry.isDirectory() ? files(root, path, links) : entry.isFile() || links ? [path] : []
  })
}

function main() {
  const root = resolve(process.argv[2] ?? '')
  if (process.argv[2] === '--list') return console.log(Object.keys(PICTURES).join('\n'))
  if (!process.argv[2] || !existsSync(join(root, 'package.json'))) throw new Error('usage: node fork/pictures.mjs <folder of the release> | --list')
  for (const line of readFileSync(join(source, 'drawn-from.txt'), 'utf8').trim().split('\n')) {
    const [sum, name] = line.split(/\s+/)
    if (createHash('sha256').update(readFileSync(join(source, name))).digest('hex') !== sum) throw new Error(`fork/icon/${name} was changed, so run fork/icon/render.sh`)
  }
  const problems = Object.keys(PICTURES).filter((path) => !existsSync(join(root, path))).map((path) => `${path} is not in the release any more`)
  // Nobody can list all kinds of pictures, so everything stops that is not known here.
  for (const path of ONLY_MARKS.flatMap((place) => files(root, place, true))) {
    if (!path.endsWith('.plist') && !GONE.includes(path) && !(path in PICTURES)) problems.push(`${path}: a new picture, say in fork/pictures.mjs what it shows`)
  }
  const drawing = /\bd="([^"]+)"/.exec(readFileSync(join(source, 'mark.svg'), 'utf8'))[1]
  const drawn = new Map()
  for (const path of ['src', 'mobile/src', 'mobile/app', 'resources'].flatMap((place) => files(root, place))) {
    if (!/\.([cm]?[jt]sx?|svg|html|css)$/.test(path) || path.startsWith('resources/icon-source/') || path === LOGO) continue
    const text = readFileSync(join(root, path), 'utf8')
    if (!DRAWN.test(text) && !text.includes('177.81311') && !text.includes('318.60232 202.66667')) continue
    const fresh = text
      .replace(/\bd="m 177\.81311,[^"]*"/g, `d="${drawing}"`)
      .replace(/viewBox="0 0 318\.60232 202\.66667"/g, 'viewBox="0 0 400 400"')
      .replace(/ transform="translate\(-6\.6666669,-70\.666669\)"/g, '')
      .replace('318.6 / 202.67', '1')
    if (DRAWN.test(fresh) || /177\.81311|318\.6/.test(fresh)) problems.push(`${path}: a drawing of the makers in a new shape`)
    drawn.set(path, fresh)
  }
  if (problems.length > 0) throw new Error(problems.join('\n'))
  const art = artist()
  for (const [path, make] of Object.entries(PICTURES)) writeFileSync(join(root, path), make(art))
  for (const [path, text] of drawn) writeFileSync(join(root, path), text)
  // White on dark, as the one before. The app turns it around in the light colours.
  writeFileSync(join(root, LOGO), readFileSync(join(source, 'mark.svg'), 'utf8').replace('<path ', '<path fill="#ffffff" '))
  for (const path of GONE) rmSync(join(root, path), { force: true })
  console.log(`${Object.keys(PICTURES).length} pictures and ${drawn.size} drawings are ours`)
}

try {
  main()
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
