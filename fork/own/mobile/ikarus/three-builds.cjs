// The settings of our phone app: takes those of Orca and gives back the ones of the build that IKARUS_PHONE_BUILD names.
// Orca's app.json stays as it is, so a new release cannot bring a name of the makers back unseen.
const { readFileSync } = require('node:fs')
const path = require('node:path')
const { version, expo, builds } = require('./builds.json')

const mobile = path.dirname(__dirname)
const { open, ...source } = require('../../src/shared/ikarus/source.json')
const picture = './ikarus/icons/splash.png'
// The ending of a name follows its last vowel in Turkish, so ours needs another one.
const ours = (value) => JSON.parse(JSON.stringify(value).replace(/\bOrca(['’])nın\b/g, 'Ikarus$1un').replace(/\bOrca\b/g, 'Ikarus'))

function locales(theirs) {
  return Object.fromEntries(
    Object.entries(theirs).map(([language, file]) => [
      language,
      ours(JSON.parse(readFileSync(path.join(mobile, file), 'utf8')))
    ])
  )
}

function plugins(theirs, build) {
  return theirs
    .filter((entry) => !String(Array.isArray(entry) ? entry[0] : entry).startsWith('./plugins/android-'))
    .map((entry) => {
      if (!Array.isArray(entry)) {
        return entry
      }
      const [name, options] = entry
      if (name === 'expo-notifications') {
        return [name, { enableBackgroundRemoteNotifications: true, mode: build.notices }]
      }
      if (name === 'expo-splash-screen') {
        return [name, { ...options, image: picture }]
      }
      if (name === 'expo-build-properties') {
        return [name, { ios: options.ios }]
      }
      return [name, ours(options)]
    })
}

module.exports = (theirSettings) => (context) => {
  const kind = process.env.IKARUS_PHONE_BUILD
  if (!Object.hasOwn(builds, kind ?? '')) {
    throw new Error('IKARUS_PHONE_BUILD is dev, staging or prod')
  }
  const build = builds[kind]
  // Their cache for builds lies in a folder of Orca on the computer, which is none of our business.
  const { android: _, web: __, buildCacheProvider: ____, ...theirs } = theirSettings(context)
  // Nobody has answered Apple's question about encryption for this app yet, so the answer of the makers stays out.
  const { ITSAppUsesNonExemptEncryption: ___, ...infoPlist } = ours(theirs.ios.infoPlist)
  return {
    ...theirs,
    name: build.name,
    slug: 'ikarus',
    owner: expo.owner,
    extra: { eas: { projectId: expo.project } },
    version,
    platforms: ['ios'],
    icon: picture,
    scheme: build.link,
    locales: locales(theirs.locales),
    splash: { ...theirs.splash, image: picture },
    ios: {
      ...theirs.ios,
      icon: `./ikarus/icons/${kind}.icon`,
      bundleIdentifier: build.id,
      // What this build was made of, to be read in the finished app.
      infoPlist: { ...infoPlist, IkarusSource: { ...source, openFiles: open.length } },
      entitlements: { 'aps-environment': build.notices }
    },
    // The plugin that stands first has the last word on the list of facts.
    // Without the option at the end Expo gives all three builds one more word for links, the same one.
    plugins: ['./ikarus/no-developer.cjs', ...plugins(theirs.plugins, build), ['expo-dev-client', { addGeneratedScheme: false }]]
  }
}
