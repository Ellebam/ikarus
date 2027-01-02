import { isWebClientLocation } from '@/app-shell/platform/web-client-location'
import { chatsGetSecrets } from '#shared/ikarus/chat-secrets'
import { SettingsSwitchRow } from '@/components/settings/form-controls/SettingsFormControls'
import { useAppStore } from '@/store'

/** Stands below the secrets of a project and counts for the chats of all projects on this computer. A browser saves its
 * settings for itself and not for the computer where the chats run, so there is no switch. */
export function ChatSecretsSwitch(): React.JSX.Element | null {
  const settings = useAppStore((state) => state.settings)
  const updateSettings = useAppStore((state) => state.updateSettings)
  const on = chatsGetSecrets(settings)
  if (isWebClientLocation()) return null
  return (
    <SettingsSwitchRow
      label="Give project secrets to chats"
      description="An agent in a chat can then read the secrets of its project. This counts for all projects on this computer. Terminals of a project, and agents started in them, get its secrets either way. A chat that is running keeps what it has until its agent starts again."
      checked={on}
      onChange={() => void updateSettings({ chatProjectSecrets: !on })}
    />
  )
}
