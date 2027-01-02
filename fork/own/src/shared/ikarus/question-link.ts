// ikarus://question/<number> opens the answer screen. It carries a number and nothing else, so no link can answer.
import { BRAND } from '#shared/ikarus/brand'

const FORM = new RegExp(`^${BRAND.linkWord}://question/([1-9][0-9]{0,8})$`)

export const questionOf = (link: unknown): number | null => {
  const number = typeof link === 'string' ? FORM.exec(link)?.[1] : undefined
  return number ? Number(number) : null
}

/** What our window gets beside the board: the number of a link, once, a sign that one has come, the page of the board of today and a screenshot of a question. */
export type QuestionLinks = {
  take: () => Promise<number | null>
  onArrive: (ring: () => void) => void
  boardPage: () => Promise<string | null>
  picture: (number: number, position: number) => Promise<string | null>
}
