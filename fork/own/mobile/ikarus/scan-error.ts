import type { Translate } from '../src/i18n/mobile-i18n'
import { expiredCodeMessage } from '../src/pairing/expired-code-message'
import { isExpiredPairingCode } from '../src/pairing/pairing'

/** What the camera says about a code that does not pair. */
export function getPairingScanErrorMessage(data: string, t: Translate): string {
  return isExpiredPairingCode(data) ? expiredCodeMessage(t) : 'Not a valid Ikarus QR code'
}
