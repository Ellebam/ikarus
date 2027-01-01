import type * as Fs from 'node:fs'
import type * as Path from 'node:path'

type SharedFilesBrand = {
  readonly name: string
  readonly id: string
  readonly innerName: string
  readonly folders: { readonly user: string }
}

type SharedFilesHost = {
  /** The file functions of this program. Electron has a second set of them. */
  sets: (typeof Fs)[]
  path: Pick<typeof Path, 'join' | 'resolve' | 'dirname' | 'basename' | 'relative' | 'isAbsolute' | 'sep'>
  /** The home of this moment and the one of the account. HOME may name another one. */
  home: string
  account: string
  temp: string
  /** Hidden folders of the home and variables for folders, as the release of Orca names them. */
  names: { readonly folders: readonly string[]; readonly variables: readonly string[] }
  proc: { env: NodeJS.ProcessEnv; platform: NodeJS.Platform }
  url: (place: URL) => string
  say: (text: string) => void
}

/**
 * Keeps the hands of this program off every file that Orca or an agent of the user also uses.
 * It stands below all writers, in front of each program, so a writer that nobody knows yet is held too.
 * Uses nothing from outside its own body, because the build puts its text in front of programs.
 */
export function keepSharedFiles(brand: SharedFilesBrand, host: SharedFilesHost): void {
  const { path, proc, home, names } = host
  const mac = proc.platform === 'darwin'
  type Any = (...words: unknown[]) => unknown
  const first = host.sets[0]
  const { readlinkSync, lstatSync, statSync, fstatSync, existsSync, readdirSync, constants } = first
  const told = new Set<string>()
  /** Shared files that were opened to read. Rights and times can be changed through such a file. */
  const openToRead = new Set<string>()
  /** Settings of agents that the user keeps elsewhere by a link, by their real place. True for a folder. */
  const keptElsewhere = new Map<string, boolean>()

  const linkAt = (place: string): string | undefined => {
    try {
      return lstatSync(place, { throwIfNoEntry: false })?.isSymbolicLink() ? readlinkSync(place) : undefined
    } catch {
      return undefined
    }
  }
  /**
   * Every name that a path has on its way through links, the real end last. The end need not be there yet.
   * Goes step by step like the system, so a step up after a link leaves the folder behind the link.
   */
  const way = (place: string, followLast = true): string[] => {
    const whole = path.isAbsolute(place) ? place : path.join(path.resolve('.'), path.sep) + place
    const found = [path.resolve(whole)]
    let real = path.resolve(whole, path.sep)
    let rest = whole.slice(real.length).split(path.sep)
    for (let links = 0; rest.length > 0; ) {
      const step = rest.shift()
      if (!step || step === '.') {
        continue
      }
      if (step === '..') {
        real = path.dirname(real)
        continue
      }
      const here = path.join(real, step)
      const target = followLast || rest.some(Boolean) ? linkAt(here) : undefined
      if (target === undefined || (links += 1) > 40) {
        real = here
        continue
      }
      rest = [...target.split(path.sep), ...rest]
      if (path.isAbsolute(target)) {
        real = path.resolve(target, path.sep)
      }
      found.push(path.join(real, ...rest))
    }
    if (found.at(-1) !== real) {
      found.push(real)
    }
    return found
  }
  const end = (place: string): string => way(place).at(-1) ?? place
  const fold = (place: string): string => (mac ? place.toLowerCase() : place) + path.sep
  const inside = (place: string, folder: string): boolean => fold(place).startsWith(fold(folder))
  const insideEnd = (place: string, folder: string): boolean => inside(place, folder) || inside(place, end(folder))
  // The home of this moment comes first. It decides alone when it lies in the one of the account.
  const homes = [...new Set([home, host.account].flatMap((one) => [path.resolve(one), end(path.resolve(one))]))]
  const named = new RegExp(brand.name, 'i')
  const oursFolder = path.join(home, brand.folders.user.replace('~/', ''))
  // Read at each call, because the first code of the program sets it. A name of ours is needed, so it opens no folder of others.
  const chosen = (): string | undefined => {
    const folder = proc.env.IKARUS_USER_DATA_PATH
    return folder ? path.resolve(folder) : undefined
  }
  const isOurs = (place: string): boolean => {
    const folder = chosen()
    return inside(place, oursFolder) || (folder !== undefined && named.test(path.basename(folder)) && inside(place, folder))
  }

  // Folders of the system in which each program has a name of its own.
  const system = '(systemd/user/|autostart/|applications/)?'
  const ownInHome = new RegExp(`^(\\.config/|\\.cache/|\\.local/[^/]+/|Library/[^/]+/)${system}[^/]*${brand.name}[^/]*(/|$)`, 'i')
  const ownInMoved = new RegExp(`^${system}[^/]*${brand.name}[^/]*(/|$)`, 'i')
  // A new account may lack the folders above our names. Making an empty one changes no file of others.
  const above = /^(\.config|\.cache|\.local(\/[^/]+)?|Library(\/[^/]+)?)(\/systemd(\/user)?|\/autostart|\/applications)?$/i
  const steps = (place: string, folder: string): string[] => path.relative(folder, place).split(path.sep)

  /** A hidden folder that no agent has, with something in it that is of the user: a project, short-lived files, or our own folder behind a link. */
  const ofUser = (place: string, folder: string): boolean => {
    if ([host.temp, chosen(), oursFolder].some((one) => one && inside(end(one), folder) && insideEnd(place, one))) {
      return true
    }
    for (let one = place; inside(one, folder); one = path.dirname(one)) {
      if (existsSync(path.join(one, '.git'))) {
        return true
      }
    }
    return false
  }
  // An agent whose folder the user has moved is found by the name that says where.
  const moved = (place: string): string | undefined => {
    for (const name of names.variables) {
      const value = proc.env[name]
      if (!value || !path.isAbsolute(value)) {
        continue
      }
      const folder = path.resolve(value)
      if (homes.some((one) => inside(one, folder)) || isOurs(folder) || !insideEnd(place, folder)) {
        continue
      }
      const below = steps(place, inside(place, folder) ? folder : end(folder))
      if (!name.startsWith('XDG_') || !ownInMoved.test(below.join('/'))) {
        return folder
      }
    }
    return undefined
  }

  /** A kept file goes with its short-lived neighbours, such as settings.json.bak. */
  const kept = (place: string): string | undefined => {
    for (const [one, isFolder] of keptElsewhere) {
      const name = path.basename(place)
      const near = [`${path.basename(one)}.`, `.${path.basename(one)}.`].some((start) => name.startsWith(start))
      if (inside(place, one) || (!isFolder && near && path.dirname(place) === path.dirname(one))) {
        return one
      }
    }
    return undefined
  }

  /** The folder that makes a place one of others, or nothing when this program may write there. */
  const shared = (place: string): string | undefined => {
    if (isOurs(place)) {
      return undefined
    }
    const one = homes.find((folder) => inside(place, folder))
    if (one !== undefined) {
      const below = steps(place, one)
      const top = mac ? below[0].toLowerCase() : below[0]
      if (ownInHome.test(below.join('/'))) {
        return undefined
      }
      const folder = path.join(one, below[0])
      if (top.startsWith('.') && (names.folders.includes(top) || !ofUser(place, folder))) {
        return folder
      }
      // The folders of the cloud hold documents of the user.
      if (mac && top === 'library' && !/^(mobile documents|cloudstorage)$/i.test(below[1] ?? '')) {
        return folder
      }
    }
    return kept(place) ?? moved(place)
  }
  /**
   * A writer that looks up where a linked setting really lies writes to that place and not through the link.
   * So the place is kept from then on. Skills and texts that are linked from a project of the user stay his.
   */
  const learn = (given: unknown): void => {
    const word = asText(given)
    const passed = word === undefined ? [] : way(word)
    if (passed.length < 2 || /[\\/]skills([\\/]|$)|\.md$/i.test(passed[0]) || !passed.some(shared)) {
      return
    }
    // The folder of an agent itself, such as .codex or .config/opencode, and no folder further below.
    const isAgent = passed.some((one) => {
      const top = homes.find((folder) => inside(one, folder))
      const name = top === undefined ? '' : path.relative(top, one)
      return name.startsWith('.') && !above.test(name) && above.test(path.dirname(name) === '.' ? '.config' : path.dirname(name))
    })
    for (const one of passed.filter((place) => !shared(place))) {
      const isFolder = thing(one)?.isDirectory() ?? false
      if (!isFolder || isAgent) {
        keptElsewhere.set(one, isFolder)
      }
    }
  }
  /** A folder of others that lies below this place and would go with it. */
  const below = (place: string): string | undefined =>
    [...homes, ...names.variables.map((name) => proc.env[name] ?? '')].find(
      (one) => path.isAbsolute(one) && !isOurs(one) && inside(one, place) && (homes.includes(one) || moved(one))
    )

  const asText = (place: unknown): string | undefined =>
    typeof place === 'string'
      ? place
      : place instanceof Uint8Array
        ? Buffer.from(place).toString()
        : place instanceof URL
          ? host.url(place)
          : undefined
  const thing = (place: string): Fs.Stats | undefined => {
    try {
      return lstatSync(place)
    } catch {
      return undefined
    }
  }
  /** An error when the call would change a place of others. A call that changes nothing goes through. */
  const refusal = (call: string, given: unknown, follow: boolean, makes: boolean): Error | undefined => {
    const word = asText(given)
    if (word === undefined) {
      return undefined
    }
    const passed = way(word, follow)
    const place = passed.at(-1) ?? word
    let folder: string | undefined
    for (const one of passed) {
      folder ??= shared(one)
    }
    if (/^(rm|rmdir|rename)(Sync)?$/.test(call)) {
      folder ??= below(place)
    }
    if (folder === undefined) {
      return undefined
    }
    const there = thing(place)
    const folderOnly = /^mkdir(Sync)?$/.test(call)
    if (makes ? folderOnly && (there ? there.isDirectory() : homes.some((one) => above.test(path.relative(one, place)))) : !there) {
      return undefined
    }
    // A file directly in the home may have a new name each time, such as .claude.json.<number>.tmp.
    const known = path.basename(folder).split('.', 3).join('.')
    if (!told.has(known)) {
      told.add(known)
      host.say(`${brand.name} leaves ${folder} as it is, because Orca and your agents use it too.`)
    }
    return no(call, word)
  }
  const no = (call: string, word: string): Error => {
    const text = `EROFS: ${brand.name} does not change files that Orca uses too, ${call} '${word}'`
    return Object.assign(new Error(text), { code: 'EROFS', errno: -30, syscall: call, path: word })
  }

  const writes = (flags: unknown): boolean =>
    typeof flags === 'number'
      ? (flags & (constants.O_WRONLY | constants.O_RDWR | constants.O_CREAT | constants.O_TRUNC)) !== 0
      : typeof flags === 'string' && !/^(r|rs|sr)$/.test(flags)

  type Look = (call: string, words: unknown[]) => Error | undefined
  const at = (which: number, follow: boolean, makes: boolean): Look => (call, words) => refusal(call, words[which], follow, makes)
  const both = (one: Look, two: Look): Look => (call, words) => one(call, words) ?? two(call, words)
  /**
   * Node copies a whole folder inside itself and may not come back to the functions held here.
   * So every place that the copy would write is judged before it starts. Names that a filter would leave out count too.
   */
  const copies: Look = (call, words) => {
    const [from, to] = [asText(words[0]), asText(words[1])]
    const options = (typeof words[2] === 'object' ? words[2] : undefined) as Fs.CopySyncOptions | undefined
    const isFolder = (place: string): boolean => {
      try {
        return (options?.dereference ? statSync : lstatSync)(place).isDirectory()
      } catch {
        return false
      }
    }
    const inFolder = (source: string, target: string): Error | undefined => {
      const passed = way(target)
      const end = passed.at(-1) ?? target
      // In a new folder of the user there is no link and no file of others.
      if (!thing(end) && !passed.some(shared) && !below(end)) {
        return undefined
      }
      let found: string[] = []
      try {
        found = readdirSync(source)
      } catch {}
      for (const name of found) {
        const [one, place] = [path.join(source, name), path.join(target, name)]
        const error = isFolder(one)
          ? (refusal('mkdir', place, true, true) ?? inFolder(one, place))
          : refusal(call, place, true, true)
        if (error) {
          return error
        }
      }
      return undefined
    }
    return options?.recursive && from !== undefined && to !== undefined && isFolder(from) ? inFolder(from, to) : undefined
  }
  // The number of a removed file goes to a new one, so the time of its birth belongs to it.
  const identity = (one: Fs.Stats): string => `${one.dev}:${one.ino}:${one.birthtimeMs}`
  const onOpenFile: Look = (call, words) => {
    if (openToRead.size === 0 || typeof words[0] !== 'number') {
      return undefined
    }
    try {
      return openToRead.has(identity(fstatSync(words[0]))) ? no(call, 'an open file') : undefined
    } catch {
      return undefined
    }
  }
  const looks: Record<string, Look> = {
    open: (call, words) => {
      if (writes(typeof words[1] === 'function' ? 'r' : (words[1] ?? 'r'))) {
        return refusal(call, words[0], true, true)
      }
      const word = asText(words[0])
      if (word !== undefined && way(word).some(shared)) {
        try {
          openToRead.add(identity(statSync(word)))
        } catch {}
        // An app that runs for weeks reads many files of agents. The oldest are closed long ago.
        if (openToRead.size > 20_000) {
          openToRead.delete(openToRead.values().next().value ?? '')
        }
      }
      return undefined
    },
    fchmod: onOpenFile,
    fchown: onOpenFile,
    futimes: onOpenFile,
    writeFile: at(0, true, true),
    appendFile: at(0, true, true),
    truncate: at(0, true, false),
    chmod: at(0, true, false),
    chown: at(0, true, false),
    utimes: at(0, true, false),
    lchmod: at(0, false, false),
    lchown: at(0, false, false),
    lutimes: at(0, false, false),
    mkdir: at(0, true, true),
    mkdtemp: at(0, false, true),
    mkdtempDisposable: at(0, false, true),
    unlink: at(0, false, false),
    rmdir: at(0, false, false),
    rm: at(0, false, false),
    symlink: at(1, false, true),
    // A second name of the same file would let a later write reach it.
    link: both(at(0, true, false), at(1, false, true)),
    rename: both(at(0, false, false), at(1, false, true)),
    copyFile: at(1, true, true),
    cp: both(at(1, true, true), copies)
  }

  // The methods of an open file are found at the first one that is opened to read.
  const holdHandle = (handle: unknown): unknown => {
    const methods: unknown = Object.getPrototypeOf(handle)
    if (typeof methods === 'object' && methods !== null && !Reflect.get(methods, mark)) {
      Reflect.set(methods, mark, true)
      for (const call of ['chmod', 'chown', 'utimes']) {
        const real = Reflect.get(methods, call) as Any
        Reflect.set(methods, call, function (this: { fd: number }, ...words: unknown[]): unknown {
          const error = onOpenFile(call, [this.fd])
          return error ? Promise.reject(error) : Reflect.apply(real, this, words)
        })
      }
    }
    return handle
  }

  // Other code of ours asks here whether a place is shared, such as the one that reads databases of agents.
  const mark = Symbol.for('ikarus.keepSharedFiles')
  for (const fs of host.sets) {
    if (Reflect.get(fs, mark)) {
      continue
    }
    Reflect.set(fs, mark, (place: string) => way(place).some(shared))
    for (const name of ['realpath', 'readlink']) {
      for (const [holder, call] of [[fs, `${name}Sync`], [fs, name], [fs.promises, name]] as const) {
        const real: unknown = Reflect.get(holder, call)
        if (typeof real !== 'function') {
          continue
        }
        const learning = (read: unknown) => (...words: unknown[]): unknown => {
          learn(words[0])
          return Reflect.apply(read as Any, holder, words)
        }
        const held = Object.defineProperty(learning(real), 'name', { value: call })
        const native: unknown = Reflect.get(real, 'native')
        if (typeof native === 'function') {
          Reflect.set(held, 'native', learning(native))
        }
        Reflect.set(holder, call, held)
      }
    }
    for (const [name, look] of Object.entries(looks)) {
      for (const [holder, call, way] of [
        [fs, `${name}Sync`, 'sync'],
        [fs, name, 'callback'],
        [fs.promises, name, 'promise']
      ] as const) {
        const real: unknown = Reflect.get(holder, call)
        if (typeof real !== 'function') {
          continue
        }
        const held = (...words: unknown[]): unknown => {
          const error = look(call, words)
          if (!error) {
            const result: unknown = Reflect.apply(real, holder, words)
            return way === 'promise' && name === 'open' ? (result as Promise<unknown>).then(holdHandle) : result
          }
          if (way === 'promise') {
            return Promise.reject(error)
          }
          const done = words.at(-1)
          if (way === 'callback' && typeof done === 'function') {
            process.nextTick(done as Any, error)
            return undefined
          }
          throw error
        }
        Object.defineProperty(held, 'name', { value: call })
        if (!Reflect.set(holder, call, held) || Reflect.get(holder, call) !== held) {
          throw new Error(`${brand.name} cannot hold ${call}, so it does not start.`)
        }
      }
    }
  }
}
