import { NeedsYouPage } from '../questions/NeedsYouPage'
import { SilentComputers, WaitingRows } from '../waiting/WaitingRows'
import { closeIkarus, followLinks, ikarus, showQuestion, useShownQuestion } from './door'

followLinks()

/** The one place in the app where our pages stand. */
export function OurPage() {
  const shown = useShownQuestion()
  return <NeedsYouPage board={ikarus()?.board} boardPage={ikarus()?.links.boardPage} shown={shown} show={showQuestion} onClose={closeIkarus} waiting={<><SilentComputers /><WaitingRows /></>} />
}
