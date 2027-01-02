// Lets a test run the code of a release as the app would, as one of the three builds.
import { readFileSync } from 'node:fs'
import { registerHooks, stripTypeScriptTypes } from 'node:module'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

export const { builds } = JSON.parse(readFileSync(new URL('../../own/mobile/ikarus/builds.json', import.meta.url), 'utf8'))
export const tree = process.env.IKARUS_TREE && path.resolve(process.env.IKARUS_TREE)

/** Gives a function that loads a file below `mobile/`. A package or file in `stubs` is replaced by the code given for it. */
export function release(kind, stubs = {}) {
  const constants = `data:text/javascript,${encodeURIComponent(`export default { expoConfig: { ios: { bundleIdentifier: '${builds[kind].id}' } } }`)}`
  const file = (name) => (/\.(ts|json)$/.test(name) ? name : `${name}.ts`)
  registerHooks({
    resolve: (name, context, next) => {
      if (Object.hasOwn(stubs, name)) return { url: `data:text/javascript,${encodeURIComponent(stubs[name])}`, shortCircuit: true }
      // Expo puts a fetch of its own in place when it loads.
      if (name === 'expo') return { url: 'data:text/javascript,globalThis.fetch = globalThis.fetchOfExpo', shortCircuit: true }
      if (name === 'expo-constants') return { url: constants, shortCircuit: true }
      if (name.startsWith('#shared/')) return { url: pathToFileURL(path.join(tree, 'src/shared', file(name.slice(8)))).href, shortCircuit: true }
      if (name.startsWith('.') && context.parentURL?.endsWith('.ts')) return { url: new URL(file(name), context.parentURL).href, shortCircuit: true }
      // The packages of the app lie in its own folder, and the shared files of the release use them too.
      if (/^[a-z@]/.test(name) && !/^(node|file|data):/.test(name)) return next(name, { ...context, parentURL: pathToFileURL(path.join(tree, 'mobile/package.json')).href })
      return next(name, context)
    },
    load: (url, context, next) => {
      if (url.endsWith('.json')) return { format: 'module', shortCircuit: true, source: `export const builds = ${JSON.stringify(builds)}` }
      if (!url.endsWith('.ts')) return next(url, context)
      return { format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), { mode: 'transform' }) }
    }
  })
  return (name) => import(pathToFileURL(path.join(tree, 'mobile', name)).href)
}
