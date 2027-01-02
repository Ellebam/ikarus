// Plants one fault at a time in the package of Ikarus and runs the test of the packages on it: node fork/test/packages-faults.mjs <deb or rpm> <package of Ikarus> <package of Orca> [number ...]
// A fault counts only when exactly its own checks turn red. Runs as root in a throwaway container without a network.
// Without a number all run one after the other, 0 is the control. With numbers each can have a container of its own, all at the same time.
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const [kind, ikarus, orca, ...numbers] = process.argv.slice(2)
const base = fs.mkdtempSync(path.join(os.tmpdir(), 'packages-'))
const add = (file, text) => (root) => fs.appendFileSync(path.join(root, file), text)
// The script that runs after the removal ends with "exit 0", so a fault stands before that.
const onRemoval = (line) => (root) => fs.writeFileSync(path.join(root, 'DEBIAN/postrm'), `#!/bin/bash\n${line}\nexit 0\n`)
/** Both kinds become one folder with the files and the scripts, and a package again. */
const kinds = {
  deb: {
    open: (root) => execFileSync('dpkg-deb', ['-R', ikarus, root]),
    close: (root, file) => execFileSync('dpkg-deb', ['-Znone', '-b', root, file], { stdio: 'ignore' }),
    remove: (one) => spawnSync('dpkg', ['--force-all', '--purge', one])
  },
  rpm: {
    open(root) {
      const ask = (form) => execFileSync('rpm', ['-qp', '--qf', form, ikarus], { encoding: 'utf8', maxBuffer: 1 << 26 })
      fs.mkdirSync(path.join(root, 'DEBIAN'), { recursive: true })
      execFileSync('sh', ['-c', 'cd "$1" && rpm2archive -n - < "$2" | tar -xpf -', 'sh', root, ikarus])
      for (const [script, tag] of [['postinst', 'POSTIN'], ['postrm', 'POSTUN']]) fs.writeFileSync(path.join(root, 'DEBIAN', script), ask(`%{${tag}}`))
      // What the package itself names, also its folders, so only what a fault adds is new.
      fs.writeFileSync(path.join(root, 'DEBIAN/names'), ask('[%{FILENAMES}\n]'))
    },
    close(root, file) {
      const scripts = path.join(root, 'DEBIAN')
      const read = (name) => fs.readFileSync(path.join(scripts, name), 'utf8')
      const named = new Set(read('names').split('\n').filter(Boolean))
      const files = execFileSync('find', [root, '-path', scripts, '-prune', '-o', '-not', '-type', 'd', '-printf', '/%P\n'], { encoding: 'utf8', maxBuffer: 1 << 26 }).split('\n').filter(Boolean)
      const folders = [...named].filter((one) => fs.existsSync(path.join(root, one)) && !fs.lstatSync(path.join(root, one)).isSymbolicLink() && fs.statSync(path.join(root, one)).isDirectory())
      const spec = path.join(base, 'ikarus.spec')
      fs.writeFileSync(path.join(base, 'files'), [...folders.map((one) => `%dir "${one}"`), ...files.map((one) => `"${one}"`)].join('\n'))
      const body = (name) => read(name).replaceAll('%', '%%')
      fs.writeFileSync(spec, `Name: ikarus-desktop\nVersion: 1\nRelease: 1\nSummary: a fault\nLicense: none\nAutoReqProv: no\n%description\na fault\n%post -p /bin/bash\n${body('postinst')}\n%postun -p /bin/bash\n${body('postrm')}\n%files -f ${base}/files\n`)
      const built = path.join(base, 'built')
      fs.renameSync(scripts, path.join(base, 'scripts'))
      execFileSync('rpmbuild', ['-bb', '--quiet', '--noclean', '--buildroot', root, '--define', `_rpmdir ${built}`, '--define', `_topdir ${base}/top`, '--define', '_build_id_links none', '--define', '__os_install_post %{nil}', '--define', '_binary_payload w0.ufdio', spec], { stdio: ['ignore', 'ignore', 'inherit'], maxBuffer: 1 << 26 })
      const [folder] = fs.readdirSync(built)
      fs.renameSync(path.join(built, folder, fs.readdirSync(path.join(built, folder))[0]), file)
      for (const one of ['scripts', 'built', 'top']) fs.rmSync(path.join(base, one), { recursive: true, force: true })
    },
    remove: (one) => spawnSync('rpm', ['-e', '--nodeps', '--noplugins', '--noscripts', one])
  }
}[kind]
const UPDATE = 'an update of Ikarus changes nothing else'
const CLOSED = 'an update closes what was open to all'
const LINK = 'ln -sfn /opt/Ikarus/resources/bin/orca-ide /usr/bin/orca-ide'
const faults = {
  'the command of Orca leads to Ikarus': [add('DEBIAN/postinst', `\n${LINK}\n`), ['no file that was there changed', 'Ikarus goes and all is as before', 'Ikarus goes first and Orca is as if alone']],
  'the removal takes the command of Orca away': [onRemoval('rm -f /usr/bin/orca-ide'), [UPDATE, 'Ikarus goes and all is as before', 'Ikarus goes first and Orca is as if alone']],
  'the packages share an icon': [(root) => {
    const folder = path.join(root, 'usr/share/icons/hicolor/64x64/apps')
    fs.mkdirSync(folder, { recursive: true })
    fs.writeFileSync(path.join(folder, 'orca-ide.png'), '')
    // dpkg and rpm refuse the second package then, so everything that needs both turns red. Only rpm also complains when it shall remove what never came in.
  }, [...(kind === 'rpm' ? ['Ikarus goes and all is as before'] : []), 'Ikarus comes in beside Orca', UPDATE, CLOSED, 'no file belongs to both', 'each of the two runs', 'ikarus:// belongs to Ikarus alone', 'Orca comes in beside Ikarus', 'Ikarus goes first and Orca is as if alone']],
  'Ikarus takes the links of Orca': [(root) => {
    const file = path.join(root, 'usr/share/applications/ikarus-desktop.desktop')
    fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace('x-scheme-handler/ikarus;', 'x-scheme-handler/orca;'))
    // The package names the sum of each file, and a real one would name that of this file.
    const sums = path.join(root, 'DEBIAN/md5sums')
    if (!fs.existsSync(sums)) return
    const sum = createHash('md5').update(fs.readFileSync(file)).digest('hex')
    fs.writeFileSync(sums, fs.readFileSync(sums, 'utf8').replace(/^\S+(?=\s+usr\/share\/applications\/ikarus-desktop\.desktop$)/m, sum))
  }, ['orca:// belongs to Orca alone', 'ikarus:// belongs to Ikarus alone']],
  'a file stays behind': [add('DEBIAN/postinst', '\n: > /etc/ikarus-left\n'), ['Ikarus brought no file that its package does not name', 'Ikarus goes and all is as before', 'Ikarus goes first and Orca is as if alone', 'nothing of Ikarus is left in the system']],
  // An rpm gives its folders their rights itself with each update, a deb leaves them.
  'the helper of the window has no rights': [(root) => fs.writeFileSync(path.join(root, 'DEBIAN/postinst'), '#!/bin/bash\nchmod 755 /opt/Ikarus/chrome-sandbox\n'), ['each of the two runs', UPDATE, 'Orca changed nothing of Ikarus', ...(kind === 'deb' ? [CLOSED] : [])]]
}
const list = Object.entries({ 'no fault': [() => {}, []], ...faults })
const chosen = numbers.length ? numbers.map((n) => list[n]) : list
if (chosen.includes(undefined)) throw new Error(`numbers go from 0 to ${list.length - 1}`)
let bad = 0
for (const [name, [plant, wanted]] of chosen) {
  const root = path.join(base, 'root')
  const file = path.join(base, `ikarus.${kind}`)
  kinds.open(root)
  plant(root)
  kinds.close(root, file)
  const said = spawnSync(process.execPath, [path.join(import.meta.dirname, 'packages.mjs'), kind, file, orca], { encoding: 'utf8' })
  const red = said.stdout.split('\n').filter((line) => line.startsWith('RED')).map((line) => line.slice(`RED packages, ${kind}, `.length))
  const ok = red.length === wanted.length && wanted.every((check) => red.some((line) => line.startsWith(`${check}: `))) && / of \d+ ok/.test(said.stdout)
  if (!ok) bad++
  console.log(`${ok ? 'ok ' : 'BAD'} ${name}: ${red.length} red${ok ? '' : `\n  ${red.join('\n  ')}\n  ${said.stderr.slice(-400)}`}`)
  fs.rmSync(root, { recursive: true, force: true })
  for (const one of ['ikarus-desktop', 'orca-ide']) kinds.remove(one)
  for (const one of ['/etc/ikarus-left', '/usr/bin/orca-ide']) fs.rmSync(one, { force: true })
}
fs.rmSync(base, { recursive: true })
process.exit(bad ? 1 : 0)
