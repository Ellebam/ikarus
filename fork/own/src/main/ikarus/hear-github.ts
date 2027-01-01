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
/** Since when a rule listens. What came between `from` and then is named on the list and starts nothing. */
type Listening = {
  of: string
  since: number
  /** For each of its places. */
  from: Record<string, number>
  quiet: string
  paused?: true
}
/** What a bot automation knows about a place, however its rules are changed. It goes when no rule names the place. */
type Known = {
  since: number
  /** The number of the project since it was first found. */
  number?: string
  /** The name leads to another project now. */
  lost?: true
  /** The last look that read it, for each kind of news. */
  read: Record<string, number>
}
export type LookState = {
  looked?: number
  rules: Record<string, Listening>
  /** By automation and place. */
  places: Record<string, Record<string, Known>>
  projects: Record<string, { id: string; name: string; at: number }>
  /** For each list what was decided, by automation and news. */
  heard: Record<string, Record<string, number>>
}
export const EMPTY_STATE: LookState = { rules: {}, places: {}, projects: {}, heard: {} }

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


type Ear = { automation: Automation; rule: Rule; listening: Listening; places: Record<string, Known> }
/** A rule at one of its places. */
type EarAt = Ear & { place: string }
type Project = { id: string; name: string; place: string; ears: EarAt[] }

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

/** The places of a rule as GitHub is asked for them, each with how the rule writes it. */
const placesOf = ({ subject, in: inside = [] }: Rule): Map<string, string> =>
  new Map([...inside, ...(subject ? [subject] : [])].flatMap((text) => {
    const place = placeOf(text)
    return place ? [[place.question.toLowerCase(), text] as const] : []
  }))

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
    const rules: LookState['rules'] = {}
    const places: LookState['places'] = {}
    for (const automation of this.deps.automations()) {
      // Between two looks only the automation itself knows when it was changed.
      const changed = Math.min(Math.max(automation.updatedAt, looked ?? now), now)
      const before = state.places?.[automation.id] ?? {}
      const known: Record<string, Known> = (places[automation.id] = {})
      for (const one of automation.bot ? (automation.on ?? []) : []) {
        if (one.source !== 'github') {
          continue
        }
        const rule: Rule & { names?: unknown } = { ...one }
        delete rule.names
        const reason = whyUnheard(rule)
        const from: Listening['from'] = {}
        for (const place of placesOf(rule).keys()) {
          known[place] ??= { ...(before[place] ?? { since: now }), read: {} }
          if (!reason) {
            // Never beyond now, so a clock that was ahead hides nothing.
            from[place] = known[place].read[rule.event] ??= Math.min(before[place]?.read[rule.event] ?? looked ?? now, now)
          }
        }
        const id = `${automation.id} ${rule.id}`
        const of = JSON.stringify(rule)
        const last = state.rules[id]
        let listening: Listening
        if (last?.of !== of) {
          listening = { of, since: changed, from, quiet: 'older than the rule' }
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
          listening = { ...listening, paused: true, quiet: 'the rule was paused' }
        }
        rules[id] = listening
        ears.push({ automation, rule, listening, places: known })
      }
    }
    state.rules = rules
    state.places = places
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
    for (const ear of ears) {
      const { in: inside = [], subject } = ear.rule
      const named = new Map<string, Omit<Project, 'ears'>>()
      for (const [place, text] of placesOf(ear.rule)) {
        const known = ear.places[place]
        if (known.lost) {
          continue
        }
        // A new place means the project of today, not the one that an older rule found under this name.
        const project = await this.project(state, text, known.number ? 0 : known.since)
        if (!project) {
          continue
        }
        if ((known.number ??= project.id) === project.id) {
          named.set(place, { id: project.id, name: project.name, place: text })
          continue
        }
        known.lost = true
        const reason =
          'this name belongs to another project now, so nothing of it is heard. To hear the new one, take the place out of all rules of this automation, save, wait two minutes and put it in again'
        this.note({ kind: 'look', outcome: 'not heard', reason, place: text, automationId: ear.automation.id })
      }
      const idOf = (text: string): string | undefined => named.get(placeOf(text)?.question.toLowerCase() ?? '')?.id
      const thread = subject ? idOf(subject) : undefined
      const inIds = new Set(inside.map(idOf))
      for (const [place, project] of named) {
        if (!subject || (project.id === thread && (inside.length === 0 || inIds.has(thread)))) {
          const all = projects.get(project.id) ?? { ...project, ears: [] }
          all.ears.push({ ...ear, place })
          projects.set(project.id, all)
        }
      }
    }
    for (const project of projects.values()) {
      for (const list of LISTS) {
        const ears = project.ears.filter(({ rule }) => list.kinds.includes(rule.event))
        if (ears.length > 0) {
          await this.tried(`${project.place} ${list.path.split('?')[0]}`, () =>
            this.read(state, { ...project, ears }, list, owner)
          )
        }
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
    const key = place.question.toLowerCase()
    const saved: { id: string; name: string; at: number } | undefined = state.projects[key]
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
      return (state.projects[key] = { id: String(id), name, at: this.deps.now() })
    })
    return fresh ?? known
  }

  private async read(state: LookState, project: Project, list: NewsList, owner: string): Promise<void> {
    const key = `${project.id} ${list.path.split('?')[0]}`
    const now = this.deps.now()
    const startOf = ({ rule, places, place }: EarAt): number => places[place].read[rule.event]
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
    // GitHub gives its times in whole seconds.
    const looked = Math.floor((state.looked ?? now) / 1000) * 1000
    for (const { rule, places, place } of project.ears) {
      places[place].read[rule.event] = looked
    }
    const newest = Math.max(...items.map(list.movedAt).filter((at) => at <= now))
    for (const [what, at] of Object.entries(heard)) {
      if (at < Math.min(looked, newest) - OVERLAP) {
        delete heard[what]
      }
    }
  }

  /** One piece of news against all rules. Each automation takes it once, whichever of its rules fits. */
  private async match(
    news: News,
    project: string,
    ears: readonly EarAt[],
    owner: string,
    heard: Record<string, number>
  ): Promise<void> {
    const text = news.text.slice(0, TEXT_READ).toLowerCase()
    const fitting = ears.filter(({ automation, rule, listening, place }) => {
      const thread = rule.subject && placeOf(rule.subject)?.number
      return (
        rule.event === news.kind &&
        news.occurredAt >= listening.from[place] &&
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
          ? listening.quiet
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
