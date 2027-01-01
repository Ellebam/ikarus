// The look at GitHub, once a minute, for the rules of the bots. The makers of Orca match these rules on their servers,
// Ikarus does it here. This look is silent: it writes down what it would have started and has no way to start anything.
import { whyNotRead } from './ask-github'
import { HEARD_KINDS, LISTS, senderOf, type News, type NewsList, type Sender } from './github-news'

type Rule = {
  id: string
  source: string
  event: string
  in?: string[]
  subject?: string
  textContains?: string
  from?: string[]
  exceptFrom?: string[]
  fromOwner?: true
}
type Automation = {
  id: string
  enabled: boolean
  bot?: unknown
  on?: readonly { id: string; source: string; event: string }[]
  missedRunGraceMinutes: number
  updatedAt: number
}
/** Since when a rule listens. What came in the quiet time before is named on the list and starts nothing. */
type Listening = {
  of: string
  since: number
  /** How far each list was read for it. A rule whose project could not be named for a while reads on from there. */
  upTo: Record<string, number>
  paused?: true
  quiet?: { from: number; why: string }
  /** The last look that read everything for it. What came after that is still to be named. */
  reached?: number
  /** The number behind each place since it was first found. A name that leads to another number is no longer heard. */
  numbers?: Record<string, string>
  lost?: string[]
}
export type LookState = {
  looked?: number
  rules: Record<string, Listening>
  projects: Record<string, { id: string; name: string; at: number }>
  /** For each list what was decided, by automation and news. */
  heard: Record<string, Record<string, number>>
}
export const EMPTY_STATE: LookState = { rules: {}, projects: {}, heard: {} }

export type HeardRow = {
  at: number
  /** A kind of news, or `look` for the look itself. */
  kind: string
  outcome: 'would start' | 'would miss' | 'skipped' | 'not heard' | 'not read' | 'read again' | 'missed'
  reason?: string
  place?: string
  automationId?: string
  ruleId?: string
  key?: string
  subject?: string
  url?: string
  occurredAt?: number
}
export type HearGitHubDeps = {
  automations: () => readonly Automation[]
  ask: (path: string) => Promise<unknown>
  readState: () => LookState
  writeState: (state: LookState) => void
  note: (row: HeardRow) => void
  now: () => number
}

const MINUTE = 60_000
/** Each look reads this much of the one before again, because GitHub may show a piece of news late. */
const OVERLAP = 60 * MINUTE
const NAME_HOLDS = 60 * MINUTE
const PAGE = 100
const MOST_PAGES = 10
const LONGEST_WAIT = 8
/** As the matcher of Orca, which reads no further for a word. */
const TEXT_READ = 4096
/** As in Orca a late start has two looks of time on top. */
const LATE = 2 * MINUTE

/** What a rule may carry. One with more would be heard too often, so it is named and not heard. */
const KNOWN = new Set('id source event in subject textContains from exceptFrom fromOwner'.split(' '))

type Place = { question: string; number?: number }
/** `github:<installation>:<project>[:<number>]`, or `owner/name[#number]` from older rules. */
function placeOf(text: string): Place | null {
  const [, id, thread] = /^github:\d+:(\d+)(?::(\d+))?$/.exec(text) ?? []
  const [, name, number] = /^([\w-]+\/(?!\.\.?(?:#|$))[\w.-]+)(?:#(\d+))?$/.exec(text) ?? []
  const found = thread ?? number
  return id || name
    ? { question: id ? `repositories/${id}` : `repos/${name}`, ...(found ? { number: Number(found) } : {}) }
    : null
}


type Ear = { automation: Automation; rule: Rule; listening: Listening }
type Project = { id: string; name: string; place: string; ears: Ear[] }

/** Why the person who did it starts nothing. The bot works as its owner at GitHub, so news of the owner would start it on
 *  its own work. A merge counts whoever made it. */
function refusedSender(rule: Rule, kind: string, sender: Sender, owner: string): string | undefined {
  const isOwner = sender.id === owner
  if (rule.exceptFrom?.includes(sender.id)) {
    return 'sender is left out by the rule'
  }
  if (kind !== 'pr_merged') {
    if (sender.isProgram) {
      return 'sender is a program'
    }
    if (isOwner && !(kind === 'pr_opened' && rule.fromOwner)) {
      return 'sender is the owner'
    }
  }
  const named = rule.from?.includes(sender.id) || (rule.fromOwner && isOwner)
  return (rule.from?.length || rule.fromOwner) && !named ? 'sender is not in the list' : undefined
}

/** Why a rule can never be heard here. */
function whyUnheard(rule: Rule): string | undefined {
  const more = Object.keys(rule).filter((name) => !KNOWN.has(name))
  const unknown = [
    ...(rule.in ?? []).filter((place) => placeOf(place)?.number !== undefined || !placeOf(place)),
    ...(rule.subject && !placeOf(rule.subject)?.number ? [rule.subject] : [])
  ]
  if (!HEARD_KINDS.has(rule.event)) {
    return 'Ikarus does not hear this kind yet'
  }
  if (more.length > 0) {
    return `Ikarus does not know this filter: ${more.join(', ')}`
  }
  if (unknown.length > 0) {
    return `Ikarus does not know this place: ${unknown.join(', ')}`
  }
  return rule.in?.length || rule.subject ? undefined : 'the rule names no project'
}

/** From where on news for a rule may not have been read yet. */
const reachedBy = ({ reached, quiet, since }: Listening): number => reached ?? quiet?.from ?? since

export class HearGitHub {
  private looking = false
  private readonly trouble = new Map<string, { until: number; failures: number }>()

  constructor(private readonly deps: HearGitHubDeps) {}

  /** One look, unless the last one still runs. */
  async look(): Promise<void> {
    if (this.looking) {
      return
    }
    this.looking = true
    try {
      const state = this.deps.readState()
      const ears = this.ears(state)
      if (ears.length > 0) {
        await this.hear(state, ears)
      }
      this.deps.writeState(state)
    } finally {
      this.looking = false
    }
  }

  private note(row: Omit<HeardRow, 'at'>): void {
    this.deps.note({ at: this.deps.now(), ...row })
  }

  /** The rules that listen, each with the moment from which on its news count. */
  private ears(state: LookState): Ear[] {
    const now = this.deps.now()
    const { looked } = state
    const ears: Ear[] = []
    const kept: LookState['rules'] = {}
    for (const automation of this.deps.automations()) {
      for (const one of automation.bot ? (automation.on ?? []) : []) {
        if (one.source !== 'github') {
          continue
        }
        const rule: Rule & { names?: unknown } = { ...one }
        delete rule.names
        const id = `${automation.id} ${rule.id}`
        const of = JSON.stringify(rule)
        const last = state.rules[id]
        const same = last?.of === of
        // Between two looks only the rule itself knows when it was changed.
        const changed = Math.min(Math.max(automation.updatedAt, looked ?? now), now)
        let listening: Listening
        if (!last || !same) {
          listening = {
            of,
            since: changed,
            upTo: {},
            ...(looked === undefined
              ? {}
              : { quiet: { from: last ? reachedBy(last) : looked, why: 'older than the rule' } })
          }
          // Changed before it was told that a name changed hands, it still means the same project.
          const numbers = Object.entries(last?.numbers ?? {}).filter(([place]) => !last?.lost?.includes(place))
          if (numbers.length > 0) {
            listening.numbers = Object.fromEntries(numbers)
          }
          const reason = whyUnheard(rule)
          if (reason) {
            // A rule that stays silent for good says so once.
            this.note({ kind: rule.event, outcome: 'not heard', reason, automationId: automation.id, ruleId: rule.id })
          }
        } else if (last.paused && automation.enabled) {
          const { paused: _, ...rest } = last
          listening = { ...rest, since: changed }
        } else {
          listening = last
        }
        if (!automation.enabled && !listening.paused) {
          const from = reachedBy(listening)
          listening = { ...listening, paused: true, quiet: { from, why: 'the rule was paused' } }
        }
        kept[id] = listening
        ears.push({ automation, rule, listening })
      }
    }
    state.rules = kept
    state.looked = now
    return ears.filter(({ rule }) => whyUnheard(rule) === undefined)
  }

  private async hear(state: LookState, ears: readonly Ear[]): Promise<void> {
    const owner = await this.tried('GitHub', async () => senderOf(await this.deps.ask('user')).id)
    if (!owner) {
      return
    }
    // A project may stand in several rules, by number and by name.
    const projects = new Map<string, Project>()
    const behind = new Set<Ear>()
    for (const ear of ears) {
      const { automation, rule, listening } = ear
      const { in: inside = [], subject } = ear.rule
      const named = new Map<string, Omit<Project, 'ears'>>()
      for (const place of subject ? [subject, ...inside] : inside) {
        if (listening.lost?.includes(place)) {
          continue
        }
        const numbers = (listening.numbers ??= {})
        // A new rule means the project of today, not the one that an older rule found under this name.
        const project = await this.project(state, place, numbers[place] ? 0 : listening.since)
        if (!project) {
          behind.add(ear)
        } else if ((numbers[place] ??= project.id) === project.id) {
          named.set(place, { id: project.id, name: project.name, place })
        } else {
          listening.lost = [...(listening.lost ?? []), place]
          const reason = 'this name belongs to another project now, so the rule waits until a person changes it'
          this.note({ kind: 'look', outcome: 'not heard', reason, place, automationId: automation.id, ruleId: rule.id })
        }
      }
      const thread = subject ? named.get(subject)?.id : undefined
      const inIds = new Set(inside.map((place) => named.get(place)?.id))
      for (const project of new Map([...named.values()].map((one) => [one.id, one])).values()) {
        if (!subject || (project.id === thread && (inside.length === 0 || inIds.has(thread)))) {
          const known = projects.get(project.id) ?? { ...project, ears: [] }
          known.ears.push(ear)
          projects.set(project.id, known)
        }
      }
    }
    for (const project of projects.values()) {
      for (const list of LISTS) {
        const ears = project.ears.filter(({ rule }) => list.kinds.includes(rule.event))
        if (ears.length > 0) {
          const read = await this.tried(`${project.place} ${list.path.split('?')[0]}`, async () => {
            await this.read(state, { ...project, ears }, list, owner)
            return true
          })
          if (!read) {
            ears.forEach((ear) => behind.add(ear))
          }
        }
      }
    }
    for (const ear of ears) {
      if (!behind.has(ear)) {
        ear.listening.reached = state.looked
      }
    }
  }

  /** The number and today's name of a project, found out after `since`. Its number stays when it is renamed. */
  private async project(
    state: LookState,
    text: string,
    since: number
  ): Promise<{ id: string; name: string } | undefined> {
    const place = placeOf(text)
    if (!place) {
      return undefined
    }
    const saved: { id: string; name: string; at: number } | undefined = state.projects[text]
    const known = saved && saved.at >= since ? saved : undefined
    if (known && this.deps.now() - known.at < NAME_HOLDS) {
      return known
    }
    const fresh = await this.tried(text, async () => {
      const answer = await this.deps.ask(place.question)
      const { id, full_name: name }: Record<string, unknown> = { ...(answer ?? {}) }
      if (typeof id !== 'number' || typeof name !== 'string') {
        throw new Error('GitHub named no project')
      }
      return (state.projects[text] = { id: String(id), name, at: this.deps.now() })
    })
    return fresh ?? known
  }

  private async read(state: LookState, project: Project, list: NewsList, owner: string): Promise<void> {
    const key = `${project.id} ${list.path.split('?')[0]}`
    const startOf = ({ listening }: Ear): number =>
      Math.max(listening.upTo[key] ?? 0, listening.quiet?.from ?? listening.since)
    const from = Math.min(...project.ears.map(startOf))
    const again = from - OVERLAP
    const items: Record<string, unknown>[] = []
    let oldest = Number.POSITIVE_INFINITY
    for (let page = 1; page <= MOST_PAGES && oldest >= again; page += 1) {
      const answer = await this.deps.ask(
        `repositories/${project.id}/${list.path}&per_page=${PAGE}${page > 1 ? `&page=${page}` : ''}`
      )
      if (!Array.isArray(answer)) {
        throw new Error('GitHub gave no list')
      }
      items.push(...answer)
      oldest = answer.length < PAGE ? Number.NEGATIVE_INFINITY : list.movedAt(answer.at(-1))
    }
    // Written at once, so a question that fails further down does not bring the earlier ones twice.
    const heard = (state.heard[key] ??= {})
    // Oldest first, as they happened.
    for (const item of items.reverse()) {
      const news = list.read(item, project.id)
      if (news && news.occurredAt >= again) {
        const ears = project.ears.filter((ear) => news.occurredAt >= startOf(ear) - OVERLAP)
        await this.match(news, project.name, ears, owner, heard)
      }
    }
    if (oldest > from) {
      this.note({
        kind: 'look',
        outcome: 'missed',
        reason: `more than ${PAGE * MOST_PAGES} news since the last look`,
        place: project.place
      })
    }
    // Never beyond now, so a wrong time in one entry hides no later news.
    const upTo = Math.min(Math.max(from, ...items.map(list.movedAt)), this.deps.now()) || from
    for (const { listening } of project.ears) {
      listening.upTo[key] = Math.max(listening.upTo[key] ?? 0, upTo)
    }
    for (const [what, at] of Object.entries(heard)) {
      if (at < upTo - OVERLAP) {
        delete heard[what]
      }
    }
  }

  /** One piece of news against all rules. Each automation takes it once, whichever of its rules fits. */
  private async match(
    news: News,
    project: string,
    ears: readonly Ear[],
    owner: string,
    heard: Record<string, number>
  ): Promise<void> {
    const text = news.text.slice(0, TEXT_READ).toLowerCase()
    const fitting = ears.filter(({ automation, rule, listening }) => {
      const thread = rule.subject && placeOf(rule.subject)?.number
      return (
        rule.event === news.kind &&
        news.occurredAt >= (listening.quiet?.from ?? listening.since) &&
        (!thread || thread === news.number) &&
        (!rule.textContains || text.includes(rule.textContains.toLowerCase())) &&
        heard[`${automation.id} ${news.key}`] === undefined
      )
    })
    if (fitting.length === 0) {
      return
    }
    let { sender } = news
    if (!sender) {
      const answer: Record<string, unknown> = { ...((await this.deps.ask(news.askSender ?? '')) ?? {}) }
      sender = senderOf(answer.merged_by)
    }
    const decided = new Map<string, Omit<HeardRow, 'at'>>()
    for (const { automation, rule, listening } of fitting) {
      const why =
        news.occurredAt < listening.since || listening.paused
          ? (listening.quiet?.why ?? 'older than the rule')
          : refusedSender(rule, news.kind, sender, owner)
      const late = this.deps.now() - news.occurredAt > automation.missedRunGraceMinutes * MINUTE + LATE
      const before = decided.get(automation.id)
      if (before && (before.outcome !== 'skipped' || why)) {
        continue
      }
      decided.set(automation.id, {
        kind: news.kind,
        ...(why
          ? { outcome: 'skipped', reason: why }
          : late
            ? { outcome: 'would miss', reason: 'older than the rule allows' }
            : { outcome: 'would start' }),
        automationId: automation.id,
        ruleId: rule.id,
        key: news.key,
        subject: `${project}#${news.number}`,
        url: news.url,
        occurredAt: news.occurredAt
      })
    }
    for (const [automationId, row] of decided) {
      this.note(row)
      heard[`${automationId} ${news.key}`] = news.occurredAt
    }
  }

  /** A place that cannot be read is named once and asked again later, so the others go on. Nothing is lost by it,
   *  because the next look goes on where the last good one ended. */
  private async tried<T>(place: string, work: () => Promise<T>): Promise<T | undefined> {
    const before = this.trouble.get(place)
    if (before && this.deps.now() < before.until) {
      return undefined
    }
    try {
      const result = await work()
      if (before) {
        this.trouble.delete(place)
        this.note({ kind: 'look', outcome: 'read again', place })
      }
      return result
    } catch (error) {
      const failures = (before?.failures ?? 0) + 1
      this.trouble.set(place, {
        failures,
        until: this.deps.now() + Math.min(2 ** (failures - 1), LONGEST_WAIT) * MINUTE
      })
      if (!before) {
        this.note({ kind: 'look', outcome: 'not read', reason: whyNotRead(error), place })
      }
      return undefined
    }
  }
}
