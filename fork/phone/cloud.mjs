// Gets a release with our changes ready for the build in the cloud: node fork/phone/cloud.mjs <release>
// It writes only into that folder and starts nothing. The job phone-upload does the rest.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const tree = path.resolve(process.argv[2] ?? '')
const mobile = path.join(tree, 'mobile')
copyFileSync(path.join(mobile, 'ikarus/eas.json'), path.join(mobile, 'eas.json'))

// The list of the licences needs the libraries, and those are there only after the cloud has fetched them.
mkdirSync(path.join(mobile, 'ikarus/cloud'), { recursive: true })
for (const file of ['licences.mjs', 'plist.mjs']) copyFileSync(new URL(file, import.meta.url), path.join(mobile, 'ikarus/cloud', file))
const facts = JSON.parse(readFileSync(path.join(mobile, 'package.json'), 'utf8'))
facts.scripts['eas-build-post-install'] = 'node ikarus/cloud/licences.mjs ..'
writeFileSync(path.join(mobile, 'package.json'), `${JSON.stringify(facts, null, 2)}\n`)

// Only what the phone app is built from leaves the computer.
writeFileSync(path.join(tree, '.easignore'), ['/*/', '!/config/', '!/mobile/', '!/resources/', '!/src/', '/src/*/', '!/src/packages/', '!/src/shared/', 'node_modules/', '/mobile/ios/', '/mobile/build/', '.env*', ''].join('\n'))
console.log('ready for the cloud')
