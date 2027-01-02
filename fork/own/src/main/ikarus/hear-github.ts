// The look at GitHub, once a minute, for the rules of the bots. The makers of Orca match these rules on their servers,
// Ikarus does it here. It writes down what it heard, and starts a bot only for the kinds that the owner switched on.
import { whyNotRead } from './ask-github'
import { HEARD_KINDS, LISTS, senderOf, type News, type NewsList, type Sender } from './github-news'
import { whyNotAlone } from './news-run'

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
  /** The last look that read a project, by automation, then by its number and the kind of news. It outlives a rule that
   *  names the project in another way or changes its kind while GitHub gives no answer. */
  read: Record<string, Record<string, number>>
  /** Since when the app no longer names an automation. For a week it is kept, in case the list was not whole. */
  away: Record<string, number>
  projects: Record<string, { id: string; name: string; at: number }>
  /** For each list what was decided, by automation and news. */
  heard: Record<string, Record<string, number>>
}
export const EMPTY_STATE: LookState = { rules: {}, places: {}, read: {}, away: {}, projects: {}, heard: {} }

export type HeardRow = {
  at: number
  /** A kind of news, or `look` for the look itself. */
  kind: string
  outcome: 'started' | 'not started' | 'would start' | 'would miss' | 'skipped' | 'not heard' | 'not read' | 'read again' | 'missed'
  reason?: string
  place?: string
  automationId?: string
  ruleId?: string
  key?: string
  subject?: string
  url?: string
  occurredAt?: number
  runId?: string
}
/** What a start hands over, in the form in which the app takes news from its makers. */
export type StartedBy = {
  triggerId: string
  kind: string
  key: string
  subject: string
  place: string
  occurredAt: number
  text: string
  url: string
  actor: string
  actorId: string
  fromOwner?: true
}
export type HearGitHubDeps = {
  automations: () => readonly Automation[]
  ask: (path: string) => Promise<unknown>
  readState: () => LookState
  writeState: (state: LookState) => void
  note: (row: HeardRow) => void
  /** The kinds of news that may start a bot. */
  switchedOn: () => ReadonlySet<string>
  start: (automationId: string, by: StartedBy) => Promise<Pick<HeardRow, 'outcome' | 'reason' | 'runId'>>
  now: () => number
}

const MINUTE = 60_000
/** Each look reads this much of the one before again, because GitHub may show a piece of news late. */
const OVERLAP = 60 * MINUTE
const NAME_HOLDS = 60 * MINUTE
const PAGE = 100
const MOST_PAGES = 10
const LONGEST_WAIT = 8
/** So long it is remembered what was decided, for a clock that is set back. */
const DAY = 24 * 60 * MINUTE
const WEEK = 7 * DAY
/** As the matcher of Orca, which reads no further for a word. */
const TEXT_READ = 4096
const STRANGERS = 'strangers can write in this project, or GitHub does not say who can'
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


type Item = Record<string, unknown>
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

/** Whether a new number stands for somebody else than the name that it replaces. At its start the app puts numbers in
 *  place of names, and a name may have gone to another project by then. So the number counts only when it is the one
 *  that we know for this name. `label` is the name that the app writes beside it. */
function isSwapped(place: string, label: string | undefined, before: Record<string, Known>, now: ReadonlySet<string>): boolean {
  const [, number] = /^repositories\/(\d+)$/.exec(place) ?? []
  if (!number || before[place]) {
    return false
  }
  const named = label && placeOf(label)?.question.toLowerCase()
  const gone = Object.keys(before).filter((one) => one.startsWith('repos/') && !now.has(one))
  const replaced = named ? [named].filter((one) => before[one]) : gone
  return replaced.length > 0 && !replaced.some((one) => before[one].number === number)
}

export class HearGitHub {
  private looking = false
  /** The last look while it could not be saved. */
  private unsaved: LookState | null = null
  /** The numbers of the projects that gave a list in this look. */
  private answered = new Set<string>()
  /** The lists that hold an entry which cannot be read. */
  private readonly odd = new Set<string>()
  private readonly trouble = new Map<string, { until: number; failures: number }>()

  constructor(private readonly deps: HearGitHubDeps) {}

  /** One look, unless the last one still runs. */
  async look(): Promise<void> {
    if (this.looking) {
      return
    }
    this.looking = true
    this.answered = new Set()
    try {
      const state = this.unsaved ?? this.deps.readState()
      const ears = this.ears(state)
      if (ears.length > 0) {
        await this.hear(state, ears)
      }
      this.forget(state)
      this.unsaved = state
      this.deps.writeState(state)
      this.unsaved = null
    } finally {
      this.looking = false
    }
  }

  /** Drops how far a project was read when nobody wants that kind any more. While GitHub gives no answer it stays. */
  private forget(state: LookState): void {
    for (const [automation, read] of Object.entries(state.read)) {
      const places = Object.values(state.places[automation] ?? {})
      const unnamed = places.some((one) => !one.number)
      for (const [what, at] of Object.entries(read)) {
        const [number, kind] = what.split(' ')
        const named = places.filter((one) => one.number === number && !one.lost)
        const wanted = named.some((one) => one.read[kind] !== undefined)
        const waits = named.length > 0 ? !this.answered.has(number) : unnamed
        if (!wanted && (!waits || at < this.deps.now() - WEEK)) {
          delete read[what]
        }
      }
    }
  }

  /** The pages of a list, as far as `enough` wants them. */
  private async pages(path: string, enough: (page: Item[]) => boolean): Promise<{ items: Item[]; cut: boolean }> {
    const items: Item[] = []
    for (let page = 1; page <= MOST_PAGES; page += 1) {
      const answer = await this.deps.ask(`${path}&per_page=${PAGE}${page > 1 ? `&page=${page}` : ''}`)
      if (!Array.isArray(answer)) {
        throw new Error('GitHub gave no list')
      }
      const entries = answer.map((one): Item => ({ ...one }))
      items.push(...entries)
      if (entries.length < PAGE || enough(entries)) {
        return { items, cut: false }
      }
    }
    return { items, cut: true }
  }

  private note(row: Omit<HeardRow, 'at'>): void {
    this.deps.note({ at: this.deps.now(), ...row })
  }

  /** The rules that listen, each with the moment from which on its news count. */
  private ears(state: LookState): Ear[] {
    const now = this.deps.now()
    const { looked } = state
    // When no rule listened at the last look, nothing was missed since then.
    const listened = Object.keys(state.rules).some((id) => !state.away?.[id.split(' ')[0]])
    const ears: Ear[] = []
    const rules: LookState['rules'] = {}
    const places: LookState['places'] = {}
    const read: LookState['read'] = {}
    for (const automation of this.deps.automations()) {
      // Between two looks only the automation itself knows when it was changed. At the very first look only a fresh change
      // counts, because each run moves this time too.
      const first = now - automation.updatedAt <= LATE ? automation.updatedAt : now
      const changed = Math.min(looked === undefined ? first : Math.max(automation.updatedAt, looked), now)
      const before = state.places?.[automation.id] ?? {}
      const started = listened || Object.keys(before).length > 0 ? (looked ?? now) : changed
      const known: Record<string, Known> = (places[automation.id] = {})
      read[automation.id] = state.read?.[automation.id] ?? {}
      const current = new Set((automation.on ?? []).filter((one) => one.source === 'github').flatMap((one) => [...placesOf(one).keys()]))
      for (const one of automation.bot ? (automation.on ?? []) : []) {
        if (one.source !== 'github') {
          continue
        }
        const rule: Rule & { names?: Record<string, string> } = { ...one }
        const { names = {} } = rule
        delete rule.names
        const reason = whyUnheard(rule)
        const from: Listening['from'] = {}
        for (const [place, text] of placesOf(rule)) {
          if (!known[place] && isSwapped(place, names[text], before, current)) {
            known[place] = { since: now, number: place.split('/')[1], lost: true, read: {} }
            const reason =
              'a number of another project came in place of a name of this automation, so nothing of it is heard. If that project is right, take the place out of all rules of this automation, save, wait two minutes and put it in again'
            this.note({ kind: 'look', outcome: 'not heard', reason, place: text, automationId: automation.id })
          }
          known[place] ??= { ...(before[place] ?? { since: now }), read: {} }
          if (!reason) {
            // Never beyond now, so a clock that was ahead hides nothing.
            from[place] = known[place].read[rule.event] ??= Math.min(before[place]?.read[rule.event] ?? started, now)
          }
        }
        const id = `${automation.id} ${rule.id}`
        const of = JSON.stringify(rule)
        const last = state.rules[id]
        let listening: Listening
        // An entry of an older form has no `from` and counts as a new rule.
        if (last?.of !== of || !last.from) {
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
    const away: LookState['away'] = {}
    for (const id of Object.keys(state.places ?? {}).filter((id) => !places[id])) {
      const since = Math.min(state.away?.[id] ?? now, now)
      if (now - since < WEEK) {
        away[id] = since
        places[id] = state.places[id]
        read[id] = state.read?.[id] ?? {}
        Object.assign(rules, Object.fromEntries(Object.entries(state.rules).filter(([rule]) => rule.startsWith(`${id} `))))
      }
    }
    state.away = away
    state.rules = rules
    state.places = places
    state.read = read
    state.looked = now
    return ears.filter(({ rule }) => whyUnheard(rule) === undefined)
  }

  private async hear(state: LookState, ears: readonly Ear[]): Promise<void> {
    const owner = await this.tried('GitHub', async () => {
      const { id } = senderOf(await this.deps.ask('user'))
      if (!id) {
        throw new Error('GitHub named no number of the own account')
      }
      return id
    })
    if (!owner) {
      return
    }
    // A project may stand in several rules, by number and by name.
    const projects = new Map<string, Project>()
    const useless: EarAt[] = []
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
          // The same project may have been read under another name, or for this kind before.
          const read = state.read[ear.automation.id][`${project.id} ${ear.rule.event}`]
          if (read !== undefined && read < known.read[ear.rule.event]) {
            known.read[ear.rule.event] = read
            ear.listening.from[place] = Math.min(ear.listening.from[place], read)
          }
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
        } else {
          useless.push({ ...ear, place })
        }
      }
    }
    // Where thread and places of a rule disagree nobody listens, so nothing waits there for a better rule.
    const all = [...projects.values()].flatMap((project) => project.ears)
    for (const { automation, rule, places, place } of useless) {
      const heard = all.some((ear) => ear.automation === automation && ear.place === place && ear.rule.event === rule.event)
      if (!heard) {
        places[place].read[rule.event] = state.looked ?? this.deps.now()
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
    if (known && Math.abs(this.deps.now() - known.at) < NAME_HOLDS) {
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
    /** The time of the last entry that has one. */
    const end = (some: Item[]): number => some.map(list.movedAt).findLast((at) => !Number.isNaN(at)) ?? Number.NaN
    const { items, cut } = await this.pages(`repositories/${project.id}/${list.path}`, (page) => end(page) < again)
    const good = items.filter((item) => typeof item.id === 'number' && !Number.isNaN(list.movedAt(item)))
    if (good.length === items.length) {
      this.odd.delete(key)
    } else if (!this.odd.has(key)) {
      this.odd.add(key)
      const reason = 'an entry of GitHub has no valid time or number'
      this.note({ kind: 'look', outcome: 'not read', reason, place: project.place })
    }
    // Written at once, so a question that fails further down does not bring the earlier ones twice.
    const heard = (state.heard[key] ??= {})
    // Oldest first, as they happened.
    for (const item of good.toReversed()) {
      const news = list.read(item, project.id)
      if (news && news.occurredAt >= again) {
        const ears = project.ears.filter((ear) => news.occurredAt >= startOf(ear) - OVERLAP)
        await this.match(news, project, ears, owner, heard)
      }
    }
    if (cut && !(end(items) <= from)) {
      this.note({
        kind: 'look',
        outcome: 'missed',
        reason: `more than ${PAGE * MOST_PAGES} news since the last look`,
        place: project.place
      })
    }
    // GitHub gives its times in whole seconds.
    const looked = Math.floor((state.looked ?? now) / 1000) * 1000
    for (const { automation, rule, places, place } of project.ears) {
      places[place].read[rule.event] = looked
      state.read[automation.id][`${project.id} ${rule.event}`] = looked
    }
    this.answered.add(project.id)
    // A rule that has not found its project yet may ask for the same news later.
    const waiters = Object.values(state.places)
      .flatMap((one) => Object.values(one))
      .filter((one) => !one.number)
      .flatMap((one) => Object.values(one.read))
      .map((at) => Math.max(at, now - WEEK))
    const newest = Math.max(...good.map(list.movedAt).filter((at) => at <= now))
    const keep = Math.min(looked - DAY, newest - OVERLAP, ...waiters.map((at) => at - OVERLAP))
    for (const [what, at] of Object.entries(heard)) {
      if (at < keep) {
        delete heard[what]
      }
    }
  }

  /** One piece of news against all rules. Each automation takes it once, whichever of its rules fits. */
  private async match(
    news: News,
    project: Pick<Project, 'id' | 'name'>,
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
        subject: `${project.name}#${news.number}`,
        url: news.url,
        occurredAt: news.occurredAt
      })
    }
    const live = [...decided.values()].some((row) => row.outcome === 'would start') && this.deps.switchedOn().has(news.kind)
    // Asked again for each piece of news, because a project can become public at any time.
    const open = live && (await this.strangersMayWrite(project.id))
    for (const [automationId, row] of decided) {
      if (live && row.outcome === 'would start') {
        const { bot } = fitting.find(({ automation }) => automation.id === automationId)?.automation ?? {}
        const reason = open ? STRANGERS : whyNotAlone(bot)
        Object.assign(row, reason ? { outcome: 'not started', reason } : await this.start(news, project.name, row, sender, owner))
      }
      this.note(row)
      heard[`${automationId} ${news.key}`] = news.occurredAt
    }
  }

  /** Anybody can write in a public project. What is neither public nor private counts as public. */
  private async strangersMayWrite(projectId: string): Promise<boolean> {
    const answer: Record<string, unknown> = { ...((await this.deps.ask(`repositories/${projectId}`)) ?? {}) }
    return answer.private !== true || answer.visibility !== 'private'
  }

  private async start(
    { kind, key, occurredAt, text, url }: News,
    place: string,
    { automationId = '', ruleId = '', subject = '' }: Omit<HeardRow, 'at'>,
    sender: Sender,
    owner: string
  ): Promise<Pick<HeardRow, 'outcome' | 'reason' | 'runId'>> {
    try {
      return await this.deps.start(automationId, {
        ...{ triggerId: ruleId, kind, key, occurredAt, url, place, subject, text: text.slice(0, TEXT_READ) },
        ...{ actor: sender.login, actorId: sender.id },
        ...(sender.id === owner ? { fromOwner: true } : {})
      })
    } catch (error) {
      return { outcome: 'not started', reason: whyNotRead(error) }
    }
  }

  /** A place that cannot be read is named once and asked again later, so the others go on. Nothing is lost by it,
   *  because the next look goes on where the last good one ended. */
  private async tried<T>(place: string, work: () => Promise<T>): Promise<T | undefined> {
    const before = this.trouble.get(place)
    const wait = before ? before.until - this.deps.now() : 0
    // A longer wait comes from a clock that was ahead.
    if (wait > 0 && wait <= LONGEST_WAIT * MINUTE) {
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
