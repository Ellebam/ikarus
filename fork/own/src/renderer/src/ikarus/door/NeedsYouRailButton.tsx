import { Inbox } from 'lucide-react'
import { APP_RAIL_ICON_SIZE, APP_RAIL_ICON_STROKE_WIDTH, AppRailButton, RailItem } from '@/components/app-rail/AppRailButton'
import { useAppStoreKey } from '@/store/use-app-store-keys'
import { ikarusIsHere, openIkarus } from './door'

/** The way in from the narrow bar at the edge. */
export function NeedsYouRailButton({ tabStop }: { tabStop: boolean }) {
  const active = useAppStoreKey('activeView', (view) => view === 'ikarus')
  if (!ikarusIsHere()) return null
  return (
    <RailItem tooltip="Needs you">
      <AppRailButton itemId="ikarus" icon={<Inbox size={APP_RAIL_ICON_SIZE} strokeWidth={APP_RAIL_ICON_STROKE_WIDTH} aria-hidden />} label="Needs you" active={active} tabStop={tabStop} onClick={() => openIkarus()} />
    </RailItem>
  )
}
