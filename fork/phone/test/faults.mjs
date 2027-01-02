// Plants one fault after the other into a changed release and wants the named test to see it: node fork/phone/test/faults.mjs <changed release>
// A fault that no test sees ends with exit code 1. The files are put back after each one.
import { spawn } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const tree = path.resolve(process.argv[2])
const SETTINGS = 'mobile/ikarus/three-builds.cjs'
const BUILDS = 'mobile/ikarus/builds.json'
const SERVERS = 'mobile/ikarus/own-servers.ts'
const FAULTS = [
  ['staging with the id of prod', BUILDS, '"ae.ikarus.mobile.staging"', '"ae.ikarus.mobile"', 'builds', 'staging has its own'],
  ['dev with the notices of finished apps', BUILDS, '"development"', '"production"', 'builds', 'dev has its own'],
  ['two builds with one link word', BUILDS, '"ikarus-dev"', '"ikarus"', 'builds', 'the three stand beside each other'],
  ['questions with the name of the makers', SETTINGS, "replace(/\\bOrca\\b/g, 'Ikarus')", "replace(/\\bOrca\\b/g, 'Orca')", 'builds', 'every question for a right'],
  ['a build without a name', SETTINGS, "Object.hasOwn(builds, kind ?? '')", 'true', 'builds', 'a build says which one it is'],
  ['the answer of the makers about encryption', SETTINGS, '{ ITSAppUsesNonExemptEncryption: ___, ...infoPlist }', 'infoPlist', 'builds', 'a build says which one it is'],
  ['the cache of the makers', SETTINGS, 'buildCacheProvider: ____, ', '', 'builds', 'no build reads or fills the cache'],
  ['a picture changed in one icon only', 'mobile/ikarus/icons/dev.icon/Assets/logo.svg', 'id="left-wings" fill="#ffcf46"', 'id="left-wings" fill="#000000"', 'builds', 'all three icons show'],
  ['a word for links that all builds share', SETTINGS, 'addGeneratedScheme: false', 'addGeneratedScheme: true', 'builds', 'no build shares a word for links'],
  ['an app that does not say what it was made of', SETTINGS, 'IkarusSource: {', 'Source: {', 'builds', 'each build names the release'],
  ['a build for Android', SETTINGS, "platforms: ['ios']", "platforms: ['ios', 'android']", 'builds', 'only the iPhone is built'],
  ['every build reaches test servers', SERVERS, '=== builds.dev.id', "!== 'x'", 'servers', 'the prod build'],
  ['no build reaches test servers', SERVERS, '=== builds.dev.id', "=== 'x'", 'servers', 'the dev build'],
  ['names for tests are not known', SERVERS, ' || TEST_NAME.test(hostname)', '', 'servers', 'the staging build'],
  ['any address is not known', SERVERS, 'UNSET.test(plain) || ', '', 'servers', 'the prod build'],
  ['an address that nobody can read passes', SERVERS, 'return true', 'return false', 'servers', 'the staging build'],
  ['an address without a name passes', SERVERS, "hostname === '' || ", '', 'servers', 'the staging build'],
  ['a mapped address is not known', SERVERS, "hostname.replace(/^::ffff:/i, '')", 'hostname', 'servers', 'the staging build'],
  ['the relay is not looked at', SERVERS, '[offer.relay.directorUrl, offer.relay.cellUrl]', '[]', 'servers', 'the prod build'],
  ['a computer behind a relay cannot pair', SERVERS, '!offer.relay || !isLoopbackEndpoint(offer.endpoint)', 'true', 'servers', 'the prod build'],
  ['the last try of the release comes back', 'mobile/src/pairing/pairing-direct-candidate.ts', 'mayReachTestServers && ', '', 'servers', 'the staging build'],
  ['our own link word is not read', 'mobile/src/pairing/pairing.ts', "if (/^(?:orca|ikarus(?:-staging|-dev)?):", 'if (/^(?:orca):', 'servers', 'the prod build']
]
const run = (test) =>
  new Promise((resolve) => {
    let output = ''
    const program = spawn(process.execPath, ['--test', '--test-reporter=tap', new URL(`${test}.test.mjs`, import.meta.url).pathname], {
      env: { ...process.env, IKARUS_TREE: tree }
    })
    program.stdout.on('data', (part) => (output += part))
    program.on('close', () => resolve(output))
  })
let missed = 0
async function plant([name, file, from, to, test, wanted]) {
  const place = path.join(tree, file)
  const good = readFileSync(place, 'utf8')
  if (good.split(from).length !== 2) throw new Error(`${name}: the place for the fault is not there once`)
  try {
    writeFileSync(place, good.replace(from, () => to))
    const red = (await run(test)).split('\n').some((line) => /^not ok/.test(line) && line.includes(wanted))
    if (!red) missed += 1
    console.log(`${red ? 'seen  ' : 'MISSED'} ${name}`)
  } finally {
    writeFileSync(place, good)
  }
}
// The two tests read different files, so their faults do not meet.
await Promise.all(
  ['builds', 'servers'].map(async (test) => {
    for (const fault of FAULTS.filter((entry) => entry[4] === test)) await plant(fault)
  })
)
console.log(`${FAULTS.length - missed} of ${FAULTS.length} faults seen`)
process.exit(missed === 0 ? 0 : 1)
