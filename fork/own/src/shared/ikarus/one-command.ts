// The commands of the app behind `ikarus`.
import { WORDS } from './words'

const shared = new Map(Object.entries(WORDS.shared))
const short = new Map(
  Object.entries(WORDS.short).flatMap(([group, [long, ends]]) =>
    (ends as string[]).map((end) => [`${group} ${end}`, `${long as string}${end}`] as const)
  )
)

/** The short names of a command of the app, and its other names as they are. */
export function withShortNames<Spec extends { path: string[]; aliases?: string[][] }>(spec: Spec): Spec {
  const names = [...short].filter(([, long]) => long === spec.path.join(' ')).map(([name]) => name.split(' '))
  return names.length > 0 ? { ...spec, aliases: [...(spec.aliases ?? []), ...names] } : spec
}

/** The group whose help shows the commands behind a short word. */
export function groupOfShortNames(words: readonly string[]): string[] | undefined {
  return words.length === 1 && Object.hasOwn(WORDS.short, words[0]!) ? ['orchestration'] : undefined
}

/** A command of the app behind `ikarus` as the command of Orca that it is. One of ours stays as it is, so nobody takes
 *  it for a command of the app, and so does one with an option before its word. */
export function asOrca(words: readonly string[]): string[] {
  const named = words[1] === 'app'
  const [first = '', second = '', ...rest] = words.slice(named ? 2 : 1)
  if (words[0] !== 'ikarus' || !/^[a-z]/.test(first)) {
    return [...words]
  }
  const long = short.get(`${first} ${second}`)
  if (long) {
    return ['orca', ...long.split(' '), ...rest]
  }
  const ours = shared.get(first)?.includes(second) ?? WORDS.ours.includes(first)
  return ours && !named ? [...words] : ['orca', ...words.slice(named ? 2 : 1)]
}
