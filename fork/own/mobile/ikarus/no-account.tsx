import { Redirect } from 'expo-router'

/** Stands in for the account page. Ikarus has no accounts yet, so a link to it leads home. */
export function NoAccount() {
  return <Redirect href="/" />
}
