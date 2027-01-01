import { defineFixture } from '@/component-fixtures/component-fixture'
import { useAppStoreKey } from '@/store/use-app-store-keys'
import { NeedsYouButton } from './NeedsYouButton'
import { OurPage } from './OurPage'

function App() {
  const view = useAppStoreKey('activeView')
  return (
    <div className="flex h-[calc(100dvh-2rem)] w-[calc(100vw-2rem)] flex-col">
      <div className="w-60 shrink-0"><NeedsYouButton active={view === 'ikarus'} /></div>
      <div className="min-h-0 flex-1">{view === 'ikarus' ? <OurPage /> : <p>The page before</p>}</div>
    </div>
  )
}
/** The button and the page behind it, with the board and the links that a test hands in as window.ikarus. */
export const app = defineFixture({ store: { persistedUIReady: true }, render: () => <App /> })
