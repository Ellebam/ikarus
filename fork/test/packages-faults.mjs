// Plants one fault at a time in the deb of Ikarus and runs the test of the packages on it: node fork/test/packages-faults.mjs <deb of Ikarus> <deb of Orca> [number ...]
// A fault counts only when exactly its own checks turn red. Runs as root in a throwaway container without a network.
// Without a number all run one after the other, 0 is the control. With numbers each can have a container of its own, all at the same time.
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const [ikarus, orca, ...numbers] = process.argv.slice(2)
const base = fs.mkdtempSync(path.join(os.tmpdir(), 'packages-'))
const add = (file, text) => (root) => fs.appendFileSync(path.join(root, file), text)
// The script that runs after the removal ends with "exit 0", so a fault stands before that.
const onRemoval = (line) => (root) => fs.writeFileSync(path.join(root, 'DEBIAN/postrm'), `#!/bin/bash\n${line}\nexit 0\n`)
const LINK = 'ln -sfn /opt/Ikarus/resources/bin/orca-ide /usr/bin/orca-ide'
const faults = {
  'the command of Orca leads to Ikarus': [add('DEBIAN/postinst', `\n${LINK}\n`), ['no file that was there changed', 'Ikarus goes and all is as before', 'Ikarus goes first and Orca is as if alone']],
  'the removal takes the command of Orca away': [onRemoval('rm -f /usr/bin/orca-ide'), ['Ikarus goes and all is as before', 'Ikarus goes first and Orca is as if alone']],
  'the packages share an icon': [(root) => {
    const folder = path.join(root, 'usr/share/icons/hicolor/64x64/apps')
    fs.mkdirSync(folder, { recursive: true })
    fs.writeFileSync(path.join(folder, 'orca-ide.png'), '')
    // dpkg itself refuses the second package then, so everything that needs both turns red.
  }, ['Ikarus comes in beside Orca', 'no file belongs to both', 'each of the two runs', 'ikarus:// belongs to Ikarus alone', 'Orca comes in beside Ikarus', 'Ikarus goes first and Orca is as if alone']],
  'Ikarus takes the links of Orca': [(root) => {
    const file = path.join(root, 'usr/share/applications/ikarus-desktop.desktop')
    fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace('x-scheme-handler/ikarus;', 'x-scheme-handler/orca;'))
    // The package names the sum of each file, and a real one would name that of this file.
    const sums = path.join(root, 'DEBIAN/md5sums')
    const sum = createHash('md5').update(fs.readFileSync(file)).digest('hex')
    fs.writeFileSync(sums, fs.readFileSync(sums, 'utf8').replace(/^\S+(?=\s+usr\/share\/applications\/ikarus-desktop\.desktop$)/m, sum))
  }, ['orca:// belongs to Orca alone', 'ikarus:// belongs to Ikarus alone']],
  'a file stays behind': [add('DEBIAN/postinst', '\n: > /etc/ikarus-left\n'), ['Ikarus brought no file that its package does not name', 'Ikarus goes and all is as before', 'Ikarus goes first and Orca is as if alone', 'nothing of Ikarus is left in the system']],
  'the helper of the window has no rights': [(root) => fs.writeFileSync(path.join(root, 'DEBIAN/postinst'), '#!/bin/bash\nchmod 755 /opt/Ikarus/chrome-sandbox\n'), ['each of the two runs', 'Orca changed nothing of Ikarus']]
}
const list = Object.entries({ 'no fault': [() => {}, []], ...faults })
const chosen = numbers.length ? numbers.map((n) => list[n]) : list
if (chosen.includes(undefined)) throw new Error(`numbers go from 0 to ${list.length - 1}`)
let bad = 0
for (const [name, [plant, wanted]] of chosen) {
  const root = path.join(base, 'root')
  const file = path.join(base, 'ikarus.deb')
  execFileSync('dpkg-deb', ['-R', ikarus, root])
  plant(root)
  execFileSync('dpkg-deb', ['-Znone', '-b', root, file], { stdio: 'ignore' })
  const said = spawnSync(process.execPath, [path.join(import.meta.dirname, 'packages.mjs'), 'deb', file, orca], { encoding: 'utf8' })
  const red = said.stdout.split('\n').filter((line) => line.startsWith('RED')).map((line) => line.slice('RED packages, deb, '.length))
  const ok = red.length === wanted.length && wanted.every((check) => red.some((line) => line.startsWith(`${check}: `))) && / of \d+ ok/.test(said.stdout)
  if (!ok) bad++
  console.log(`${ok ? 'ok ' : 'BAD'} ${name}: ${red.length} red${ok ? '' : `\n  ${red.join('\n  ')}\n  ${said.stderr.slice(-400)}`}`)
  fs.rmSync(root, { recursive: true })
  for (const one of ['ikarus-desktop', 'orca-ide']) spawnSync('dpkg', ['--force-all', '--purge', one])
  for (const one of ['/etc/ikarus-left', '/usr/bin/orca-ide']) fs.rmSync(one, { force: true })
}
fs.rmSync(base, { recursive: true })
process.exit(bad ? 1 : 0)
