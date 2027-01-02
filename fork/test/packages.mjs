// Installs the packages of Ikarus and Orca beside each other, in both orders, and takes that of Ikarus away: node fork/test/packages.mjs <deb or rpm> <package of Ikarus> <package of Orca>
// Runs as root in a throwaway container without a network, because it installs for real.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

const [kind, ikarus, orca] = process.argv.slice(2)
if (!['deb', 'rpm'].includes(kind) || !fs.existsSync(ikarus ?? '') || !fs.existsSync(orca ?? '')) throw new Error('usage: node fork/test/packages.mjs <deb or rpm> <package of Ikarus> <package of Orca>')
if (!fs.existsSync('/.dockerenv') || process.getuid() !== 0) throw new Error('runs as root in a container')
if (fs.existsSync('/opt/Orca') || fs.existsSync('/opt/Ikarus')) throw new Error('needs a container without the two apps')

let red = 0
let all = 0
function check(name, ok, detail = '') {
  all++
  if (!ok) red++
  console.log(`${ok ? 'ok ' : 'RED'} packages, ${kind}, ${name}${ok ? '' : `: ${String(detail).slice(0, 500)}`}`)
}
function run(line) {
  const done = spawnSync(line[0], line.slice(1), { encoding: 'utf8', maxBuffer: 1 << 28 })
  return { ok: done.status === 0, out: done.stdout, said: `${done.stdout}${done.stderr}`.trim().slice(-500) }
}
// An rpm finds no books of its own on Debian, so only there its needs do not count. The plugin that gives its scripts a room of their own needs a right that no container has.
const tools = {
  deb: { add: (file) => ['dpkg', '-i', file], again: (file) => ['dpkg', '-i', file], remove: (name) => ['dpkg', '--purge', name], name: (file) => ['dpkg-deb', '-f', file, 'Package'], list: (name) => ['dpkg-query', '-L', name], whole: (name) => ['dpkg', '--verify', name] },
  rpm: { add: (file) => ['rpm', '-U', '--nodeps', '--noplugins', file], again: (file) => ['rpm', '-U', '--replacepkgs', '--nodeps', '--noplugins', file], remove: (name) => ['rpm', '-e', '--nodeps', '--noplugins', name], name: (file) => ['rpm', '-qp', '--qf', '%{NAME}', file], list: (name) => ['rpm', '-ql', name], whole: (name) => ['rpm', '-V', '--nodeps', name] }
}[kind]
const name = { ikarus: run(tools.name(ikarus)).out.trim(), orca: run(tools.name(orca)).out.trim() }

/** A file with the same number, size and time of change was not written since, so it is read only once. */
const known = new Map()
function content(place, { ino, size, ctimeMs }) {
  const key = `${ino} ${size} ${ctimeMs}`
  if (!known.has(key)) known.set(key, createHash('sha256').update(fs.readFileSync(place)).digest('hex'))
  return known.get(key)
}
/** All files of the system with rights, owner and content, without the books of the package manager. */
function system() {
  const seen = new Map()
  const walk = (folder) => {
    for (const entry of fs.readdirSync(folder, { withFileTypes: true })) {
      const place = path.join(folder, entry.name)
      if (/^\/(proc|sys|dev|tmp|run|var\/(lib\/(dpkg|rpm)|log|cache))$/.test(place) || place === '/opt/Ikarus') continue
      const stat = fs.lstatSync(place)
      const what = entry.isSymbolicLink() ? fs.readlinkSync(place) : entry.isFile() ? content(place, stat) : 'folder'
      seen.set(place, `${stat.mode.toString(8)} ${stat.uid}:${stat.gid} ${what}`)
      if (entry.isDirectory()) walk(place)
    }
  }
  for (const folder of ['/etc', '/usr', '/opt', '/var', '/root', '/home']) walk(folder)
  return seen
}
const differ = (before, after) => [...new Set([...before.keys(), ...after.keys()])].filter((place) => before.get(place) !== after.get(place))
/** Files that the system makes again for all menus and types. They hold no word of their own. */
const made = (place) => /^\/usr\/share\/(applications\/mimeinfo\.cache|icons\/hicolor\/icon-theme\.cache|mime\/)/.test(place)
/** For a package that is not there rpm answers with a sentence, and that is no file. */
function filesOf(which) {
  const list = run(tools.list(name[which]))
  return new Set(list.ok ? list.out.split('\n').filter((place) => place && !(fs.existsSync(place) && fs.lstatSync(place).isDirectory())) : [])
}
const handlers = (word) => fs.readdirSync('/usr/share/applications').filter((file) => file.endsWith('.desktop') && fs.readFileSync(`/usr/share/applications/${file}`, 'utf8').includes(`x-scheme-handler/${word};`))
/** The script of each package gives the helper of the window its rights after the files came in, and only rpm counts that as a change. */
const whole = (which) => run(tools.whole(name[which])).said.split('\n').every((line) => /^(\.M\.+ +\S+\/chrome-sandbox)?$/.test(line.trim()))
const works = (app, which) => run(['env', 'ELECTRON_RUN_AS_NODE=1', `${app}/orca-ide`, '-e', 'console.log("yes")']).out?.trim() === 'yes' && fs.statSync(`${app}/chrome-sandbox`).mode % 0o10000 === 0o4755 && whole(which)

const empty = system()
check('the two have different names', name.ikarus && name.ikarus !== name.orca, JSON.stringify(name))

let done = run(tools.add(orca))
if (!done.ok) throw new Error(`no Orca: ${done.said}`)
const alone = system()
done = run(tools.add(ikarus))
check('Ikarus comes in beside Orca', done.ok, done.said)
const beside = system()
const ours = filesOf('ikarus')
const theirs = filesOf('orca')
const shared = [...ours].filter((place) => theirs.has(place))
check('no file belongs to both', ours.size > 0 && shared.length === 0, shared.join(', ') || 'no files')
let changed = differ(alone, beside).filter((place) => alone.has(place) && !made(place))
check('no file that was there changed', changed.length === 0, changed.join(', '))
const extra = differ(alone, beside).filter((place) => !alone.has(place) && !made(place) && !ours.has(place) && beside.get(place).split(' ')[2] !== 'folder')
check('Ikarus brought no file that its package does not name', extra.length === 0, extra.join(', '))
check('each of the two runs', works('/opt/Orca', 'orca') && works('/opt/Ikarus', 'ikarus'), `${works('/opt/Orca', 'orca')} ${works('/opt/Ikarus', 'ikarus')}`)
check('orca:// belongs to Orca alone', handlers('orca').join() === 'orca-ide.desktop', handlers('orca').join())
check('ikarus:// belongs to Ikarus alone', handlers('ikarus').length === 1 && handlers('ikarus')[0] !== 'orca-ide.desktop', handlers('ikarus').join())

// The same package once more runs the scripts of an update. Somebody opened a folder of the app for all before.
if (fs.existsSync('/opt/Ikarus/resources')) fs.chmodSync('/opt/Ikarus/resources', 0o777)
done = run(tools.again(ikarus))
changed = differ(beside, system()).filter((place) => !made(place))
check('an update of Ikarus changes nothing else', done.ok && changed.length === 0 && works('/opt/Ikarus', 'ikarus'), `${done.said} ${changed.join(', ')}`)
check('an update closes what was open to all', (fs.existsSync('/opt/Ikarus/resources') ? fs.statSync('/opt/Ikarus/resources').mode & 0o022 : 1) === 0)

done = run(tools.remove(name.ikarus))
changed = differ(alone, system()).filter((place) => !made(place))
check('Ikarus goes and all is as before', done.ok && changed.length === 0 && !fs.existsSync('/opt/Ikarus'), `${done.said} ${changed.join(', ')}`)
check('Orca runs after that', works('/opt/Orca', 'orca'))

run(tools.remove(name.orca))
done = run(tools.add(ikarus))
const first = system()
const second = run(tools.add(orca))
check('Orca comes in beside Ikarus', done.ok && second.ok, `${done.said} ${second.said}`)
changed = differ(first, system()).filter((place) => first.has(place) && !made(place))
check('Orca changed nothing of Ikarus', changed.length === 0 && works('/opt/Ikarus', 'ikarus'), changed.join(', '))
done = run(tools.remove(name.ikarus))
changed = differ(alone, system()).filter((place) => !made(place))
check('Ikarus goes first and Orca is as if alone', done.ok && changed.length === 0 && works('/opt/Orca', 'orca'), `${done.said} ${changed.join(', ')}`)
run(tools.remove(name.orca))
changed = differ(empty, system()).filter((place) => !made(place) && /ikarus/i.test(place))
check('nothing of Ikarus is left in the system', changed.length === 0, changed.join(', '))

console.log(`${all - red} of ${all} ok`)
process.exit(red ? 1 : 0)
