import { useState } from 'react'
import { FlatList, Pressable, Text, View } from 'react-native'
import { Stack, useRouter } from 'expo-router'
import { useSafeAreaInsets } from 'react-native-safe-area-context'
import { SettingsNavBar, settingsScreenStylesSheet } from '../../src/settings/settings-screen-frame'
import { spacing, type } from '../../src/theme/mobile-theme'
import { themedStyleSheet, useThemedStyles } from '../../src/theme/themed-styles'
// The build writes this file from the packages that it uses: fork/phone/licences.mjs
import { licences } from '../../ikarus/licences.json'

export default function LicencesPage() {
  const router = useRouter()
  const insets = useSafeAreaInsets()
  const frame = useThemedStyles(settingsScreenStylesSheet)
  const styles = useThemedStyles(stylesSheet)
  const [open, setOpen] = useState<number | null>(0)
  return (
    <View style={[frame.container, { paddingTop: insets.top }]}>
      <Stack.Screen options={{ headerShown: false }} />
      <SettingsNavBar title="Licences" onBack={() => router.back()} />
      <FlatList
        data={licences}
        keyExtractor={(_, index) => String(index)}
        contentContainerStyle={{ paddingBottom: insets.bottom + spacing.xl }}
        renderItem={({ item, index }) => (
          <Pressable
            accessibilityRole="button"
            accessibilityState={{ expanded: open === index }}
            style={styles.entry}
            onPress={() => setOpen(open === index ? null : index)}
          >
            <Text style={styles.names} numberOfLines={open === index ? undefined : 2}>
              {item.names.join(', ')}
            </Text>
            {open === index ? <Text style={styles.text}>{item.text}</Text> : null}
          </Pressable>
        )}
      />
    </View>
  )
}

const stylesSheet = themedStyleSheet((colors) => ({
  entry: { paddingHorizontal: spacing.lg, paddingVertical: spacing.md },
  names: { ...type.body, color: colors.textPrimary },
  text: { ...type.footnote, color: colors.textSecondary, marginTop: spacing.sm }
}))
