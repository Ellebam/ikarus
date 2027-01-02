import { NeedsYouPage } from '../questions/NeedsYouPage'
import { SilentComputers, WaitingRows } from '../waiting/WaitingRows'
import { closeIkarus, ikarus, showQuestion, useShownQuestion } from './door'

/** What stands on our page. */
export default function PageContent() {
  const shown = useShownQuestion()
  return <NeedsYouPage board={ikarus()?.board} links={ikarus()?.links} shown={shown} show={showQuestion} onClose={closeIkarus} waiting={<><SilentComputers /><WaitingRows /></>} />
}
