import { useState, type ReactNode } from 'react'
import { Pressable, Text, View } from 'react-native'
import { useRouter } from 'expo-router'
import { ListRow } from '../src/components/list/ListGroup'
import { SettingsNote, SettingsScreen, SettingsSection } from '../src/settings/settings-screen-frame'
import { spacing, type } from '../src/theme/mobile-theme'
import { themedStyleSheet, useThemedStyles } from '../src/theme/themed-styles'

/** Stands in for the about page of Orca and takes what that one takes. */
export default function AboutScreen({
  onBack,
  openExternal,
  versionLabel,
  onVersionPress,
  children
}: {
  onBack: () => void
  openExternal: (url: string) => Promise<unknown>
  versionLabel: string
  onVersionPress?: () => void
  children?: ReactNode
}) {
  const router = useRouter()
  const styles = useThemedStyles(stylesSheet)
  const [failed, setFailed] = useState(false)
  const open = (url: string) => () => {
    setFailed(false)
    void openExternal(url).catch(() => setFailed(true))
  }
  return (
    <SettingsScreen title="About" onBack={onBack}>
      <View style={styles.head}>
        <Text style={styles.name}>Ikarus</Text>
        {/* Not a control to a screen reader: the taps only open the crash test. */}
        <Pressable accessible={false} onPress={onVersionPress}>
          <Text style={styles.version}>{versionLabel}</Text>
        </Pressable>
      </View>
      <SettingsSection first>
        <ListRow title="Source code" onPress={open('https://github.com/Ellebam/ikarus')} />
        <ListRow title="Privacy" navigates onPress={() => router.push('/ikarus/privacy')} />
        <ListRow title="Licences" navigates onPress={() => router.push('/ikarus/licences')} />
      </SettingsSection>
      {children}
      <SettingsSection
        title="Thanks"
        footer="Ikarus is built on Orca, which Lovecast Inc. gives to everybody under the MIT licence. Ikarus is not made or supported by them."
      >
        <ListRow title="Orca" onPress={open('https://github.com/stablyai/orca')} />
      </SettingsSection>
      {failed ? <SettingsNote error>Could not open the link. Try again.</SettingsNote> : null}
    </SettingsScreen>
  )
}

const stylesSheet = themedStyleSheet((colors) => ({
  head: { alignItems: 'center', paddingVertical: spacing.xl },
  name: { ...type.pageTitle, color: colors.textPrimary },
  version: { ...type.footnote, color: colors.textMuted, marginTop: spacing.xs }
}))
