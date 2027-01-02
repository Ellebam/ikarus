import { ListChecks } from 'lucide-react-native'
import type { MobileSettingsMenuItem } from '../src/settings/mobile-settings-menu'

/** The way to the board in the settings. */
export function boardRow(push: (route: string) => void): MobileSettingsMenuItem {
  return { id: 'board', label: 'Board', icon: ListChecks, onPress: () => push('/ikarus/board') }
}
