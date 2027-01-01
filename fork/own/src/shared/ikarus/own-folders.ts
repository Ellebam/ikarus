import type * as Fs from 'node:fs'
import type * as Path from 'node:path'

type OwnFoldersBrand = {
  readonly name: string
  readonly id: string
  readonly innerName: string
  readonly folders: { readonly user: string; readonly workspaces: string; readonly projects: string }
}

type OwnFoldersHost = {
  fs: Pick<typeof Fs, 'realpathSync' | 'readlinkSync' | 'readdirSync'>
  path: Pick<typeof Path, 'join' | 'resolve' | 'dirname' | 'basename' | 'sep'>
  homedir: () => string
  proc: {
    env: NodeJS.ProcessEnv
    argv: readonly string[]
    platform: NodeJS.Platform
    getuid?: () => number
  }
  say: (text: string) => void
  /** Looks at our places and the entries directly in them, no deeper. */
  quick?: boolean
}

/** The calls of the command that write below our folders by themselves. All others only ask the app or the server. */
const WRITING_CALLS = ['serve', 'hooks', 'profile']

export const looksQuickly = (words: readonly string[]): boolean =>
  !words.some((word) => WRITING_CALLS.includes(word))

/**
 * Says true when a folder of ours leads into a folder of Orca, before anything is written.
 * Uses nothing from outside its own body, because the build also puts its text in front of programs.
 */
export function refuseForeignFolders(brand: OwnFoldersBrand, host: OwnFoldersHost): boolean {
  const { fs, path, proc } = host
  const home = host.homedir()
  const mac = proc.platform === 'darwin'
  const env = proc.env
  const uid = proc.getuid ? proc.getuid() : 0
  const fromHome = (folder: string): string => path.join(home, folder.replace('~/', ''))

  // Where a path really ends, also when its last steps are not there yet.
  const end = (place: string, steps = 0): string => {
    try {
      return fs.realpathSync(place)
    } catch {
      if (steps > 40 || path.dirname(place) === place) {
        return place
      }
      const parent = end(path.dirname(place), steps + 1)
      const here = path.join(parent, path.basename(place))
      try {
        return end(path.resolve(parent, fs.readlinkSync(here)), steps + 1)
      } catch {
        return here
      }
    }
  }
  const fold = (place: string): string => (mac ? place.toLowerCase() : place) + path.sep
  const inside = (place: string, folders: readonly string[]): boolean =>
    folders.some((folder) => fold(path.resolve(place)).startsWith(fold(folder)))
  const handedNames = ['ORCA_USER_DATA_PATH', 'ORCA_USER_DATA', 'ORCA_DEV_USER_DATA_PATH']

  // A terminal with an account for its agents hands down XDG folders that lie in the data of its app. They say
  // nothing about our places, so they go before those are worked out. Else we check one folder and use another.
  const appData = [
    ...['.config/orca', '.config/Orca', '.config/orca-dev', '.local/share/orca', '.local/share/Orca'],
    ...['.orca', 'Library/Application Support/orca', 'Library/Application Support/Orca']
  ]
    .map((folder) => path.join(home, folder))
    .concat(handedNames.flatMap((name) => (env[name] ? [path.resolve(env[name])] : [])))
  for (const [name, value] of Object.entries(env)) {
    if (value && /^XDG_\w+_HOME$/.test(name) && (inside(value, appData) || inside(end(value), appData.map((one) => end(one))))) {
      delete env[name]
    }
  }
  const config = mac
    ? path.join(home, 'Library', 'Application Support')
    : env.XDG_CONFIG_HOME || path.join(home, '.config')

  const state = [
    path.join(config, 'orca'),
    path.join(config, 'Orca'),
    path.join(config, 'orca-dev'),
    path.join(home, '.orca'),
    path.join(home, '.orca-remote'),
    path.join(env.XDG_DATA_HOME || path.join(home, '.local', 'share'), 'Orca'),
    path.join(env.XDG_DATA_HOME || path.join(home, '.local', 'share'), 'orca'),
    path.join(home, 'Library', 'Caches', 'com.stablyai.orca'),
    path.join(home, 'Library', 'Logs', 'Orca'),
    `/tmp/.orca-daemon-${uid}`
  ]
  const foreign = (place: string, folders: readonly string[]): string | undefined => {
    const target = fold(place)
    return folders.find((folder) =>
      [folder, end(folder)].some((one) => target.startsWith(fold(one)) || fold(one).startsWith(target))
    )
  }

  const named = proc.argv.flatMap((word, at) =>
    word.startsWith('--user-data-dir=')
      ? [word.slice('--user-data-dir='.length)]
      : word === '--user-data-dir' && proc.argv[at + 1]
        ? [proc.argv[at + 1]]
        : []
  )
  const ours = [
    path.join(config, brand.innerName),
    path.join(env.XDG_DATA_HOME || path.join(home, '.local', 'share'), brand.innerName),
    fromHome(brand.folders.user)
  ]
  // A terminal of Orca hands the folder of Orca down, wherever its user has put it. So only our own folders
  // count, and one that the user chose for us by the name below or at the start of the app.
  const chosen = named[0] ?? env.IKARUS_USER_DATA_PATH
  const mine = chosen ? [...ours, path.resolve(chosen)] : ours
  const handed = [...state]
  for (const name of handedNames) {
    const value = env[name]
    if (value && !inside(value, mine)) {
      handed.push(path.resolve(value))
      delete env[name]
    }
  }
  // The same terminal hands down the folders that Orca keeps for its agents, such as CODEX_HOME.
  for (const [name, value] of Object.entries(env)) {
    if (value && /_(HOME|DIR)$/.test(name) && inside(value, handed) && !inside(value, mine)) {
      delete env[name]
    }
  }
  if (chosen) {
    env.IKARUS_USER_DATA_PATH = path.resolve(chosen)
    env.ORCA_USER_DATA_PATH = env.IKARUS_USER_DATA_PATH
  }

  const roots = [
    ...ours,
    path.join(home, 'Library', 'Caches', brand.id),
    path.join(home, 'Library', 'Logs', brand.name),
    `/tmp/.ikarus-daemon-${uid}`,
    ...[env.ORCA_USER_DATA_PATH, env.ORCA_USER_DATA, ...named].flatMap((place) =>
      place ? [path.resolve(place)] : []
    )
  ]
  const refuse = (place: string, target: string): true => {
    host.say(
      `${brand.name} did not start, because ${place} leads into ${target}, a folder of Orca. Remove that link and start ${brand.name} again.`
    )
    return true
  }

  // The folders with the projects may hold any link of the user, so only their own place counts.
  for (const place of [brand.folders.workspaces, brand.folders.projects].map(fromHome)) {
    const found = foreign(end(place), [...state, path.join(home, 'orca')])
    if (found) {
      return refuse(place, found)
    }
  }
  const open = [...new Set(roots)]
  for (const root of open) {
    const found = foreign(end(root), state)
    if (found) {
      return refuse(root, found)
    }
  }
  // Links of the app lead to entries of the user's agents, and such an entry may be a link into Orca. What agents
  // only read may end there. For all else the link behind ours is named, because the app makes ours again.
  const readWord =
    /^(skills|plugins?|rules|agents?|commands?|prompts|extensions|themes|(agents|claude|gemini)\.md)$/i
  const below = (place: string, folders: readonly string[]): string[] | undefined => {
    const folder = folders.find((one) => fold(place).startsWith(fold(one)))
    return folder === undefined ? undefined : place.slice(folder.length).split(path.sep).filter(Boolean)
  }
  // The name of a settings folder does not count, only what lies in it. Pi, OMP and Prime call theirs "agent".
  // Elsewhere nobody knows where the settings folder begins, so our own link must say the same as the one behind it.
  const onlyRead = (place: string, next: string): boolean => {
    const steps = below(next, [home, end(home)]) ?? next.split(path.sep)
    if (steps[0] === '.config') {
      return steps.slice(2).some((step) => readWord.test(step))
    }
    if (steps[0]?.startsWith('.')) {
      return steps.slice(1).some((step) => step !== 'agent' && readWord.test(step))
    }
    const own = below(place, roots) ?? []
    return [steps, own].every((some) => some.some((step) => readWord.test(step)))
  }
  const behind = (place: string): string => {
    try {
      return path.resolve(end(path.dirname(place)), fs.readlinkSync(place))
    } catch {
      return place
    }
  }
  while (open.length > 0) {
    const folder = open.pop() ?? ''
    let entries: Fs.Dirent[]
    try {
      entries = fs.readdirSync(folder, { withFileTypes: true })
    } catch {
      continue
    }
    for (const entry of entries) {
      const place = path.join(folder, entry.name)
      if (entry.isDirectory()) {
        if (!host.quick) {
          open.push(place)
        }
      } else if (entry.isSymbolicLink()) {
        const found = foreign(end(place), state)
        if (!found) {
          continue
        }
        const next = behind(place)
        if (foreign(next, state)) {
          return refuse(place, found)
        }
        if (!onlyRead(place, next)) {
          return refuse(next, found)
        }
      }
    }
  }
  return false
}
