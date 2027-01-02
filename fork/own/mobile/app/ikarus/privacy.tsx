import { Stack, useRouter } from 'expo-router'
import { SettingsNote, SettingsScreen, SettingsSection } from '../../src/settings/settings-screen-frame'
import { ListRow } from '../../src/components/list/ListGroup'
import { privacy } from '../../ikarus/privacy'

export default function PrivacyPage() {
  const router = useRouter()
  return (
    <SettingsScreen title="Privacy" onBack={() => router.back()}>
      <Stack.Screen options={{ headerShown: false }} />
      <SettingsNote>What this app does with your data, in plain words.</SettingsNote>
      {privacy.map(({ title, text }) => (
        <SettingsSection key={title}>
          <ListRow title={title} subtitle={text} subtitleLines={20} />
        </SettingsSection>
      ))}
    </SettingsScreen>
  )
}
