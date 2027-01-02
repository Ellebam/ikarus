// The kinds of news at GitHub that Ikarus hears by itself, and where each one is read.
// kind            read from                         counts from    sender          questions
// issue_opened    the issues of a project           created_at     who wrote it    one for both, each look
// pr_opened       the same list                     created_at     who wrote it    see above
// comment         comments on issues and requests   created_at     who wrote it    one, each look
// review_comment  comments on code                  created_at     who wrote it    one, each look
// pr_merged       the pull requests, last changed   merged_at      who merged it   one, each look, and one for each merge
// A question whose answer did not change is free, so the price depends on the news and not on the number of bots.

export type Sender = { id: string; login: string; isProgram: boolean }
export type News = {
  kind: string
  key: string
  /** The issue or pull request. */
  number: number
  occurredAt: number
  url: string
  text: string
  /** Missing where the list does not say it. Then `askSender` is the question that does. */
  sender?: Sender
  askSender?: string
}
type Item = Record<string, unknown>
export type NewsList = {
  path: string
  kinds: readonly string[]
  /** The time by which the list is sorted. */
  movedAt: (item: Item) => number
  read: (item: Item, projectId: string) => News | null
}

const word = (value: unknown): string => (typeof value === 'string' ? value : '')
const time = (value: unknown): number => Date.parse(word(value))

/** An account that is gone has no entry. */
export function senderOf(user: unknown): Sender {
  const { id, login, type }: Item = typeof user === 'object' && user !== null ? { ...user } : {}
  return { id: String(id ?? ''), login: word(login) || 'ghost', isProgram: type === 'Bot' }
}

const titleAndBody = (item: Item): string =>
  [word(item.title), word(item.body)].filter(Boolean).join('\n\n')
const numberIn = (address: unknown): number => Number(/\/(\d+)$/.exec(word(address))?.[1])

const comment = (kind: string, name: string, place: string) => (item: Item): News => ({
  kind,
  key: `${name}:${String(item.id)}`,
  number: numberIn(item[place]),
  occurredAt: time(item.created_at),
  url: word(item.html_url),
  text: word(item.body),
  sender: senderOf(item.user)
})

export const LISTS: readonly NewsList[] = [
  {
    path: 'issues?state=all&sort=created&direction=desc',
    kinds: ['issue_opened', 'pr_opened'],
    movedAt: (item) => time(item.created_at),
    read: (item) => ({
      kind: item.pull_request ? 'pr_opened' : 'issue_opened',
      key: `${item.pull_request ? 'pr' : 'issue'}:${String(item.id)}:opened`,
      number: Number(item.number),
      occurredAt: time(item.created_at),
      url: word(item.html_url),
      text: titleAndBody(item),
      sender: senderOf(item.user)
    })
  },
  {
    path: 'issues/comments?sort=created&direction=desc',
    kinds: ['comment'],
    movedAt: (item) => time(item.created_at),
    read: comment('comment', 'comment', 'issue_url')
  },
  {
    path: 'pulls/comments?sort=created&direction=desc',
    kinds: ['review_comment'],
    movedAt: (item) => time(item.created_at),
    read: comment('review_comment', 'review_comment', 'pull_request_url')
  },
  {
    path: 'pulls?state=all&sort=updated&direction=desc',
    kinds: ['pr_merged'],
    movedAt: (item) => time(item.updated_at),
    read: (item, projectId) =>
      item.merged_at
        ? {
            kind: 'pr_merged',
            // The key that Orca gives to the same merge.
            key: `pr:${String(item.id)}:merged`,
            number: Number(item.number),
            occurredAt: time(item.merged_at),
            url: word(item.html_url),
            text: titleAndBody(item),
            askSender: `repositories/${projectId}/pulls/${Number(item.number)}`
          }
        : null
  }
]

export const HEARD_KINDS: ReadonlySet<string> = new Set(LISTS.flatMap((list) => list.kinds))
