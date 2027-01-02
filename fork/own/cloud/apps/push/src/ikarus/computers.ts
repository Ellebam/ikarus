import { PushHostFingerprintSchema } from '@orca-cloud/push-contract/wire-scalars'

/** The computers that may use this server, by the first 16 signs of their fingerprint. */
export type Computers = { has(fingerprint: string): boolean }

/** An empty list admits nobody. */
export function readComputers(text = ''): Computers {
  const names = text.split(/[\s,]+/).filter(Boolean)
  for (const [at, name] of names.entries()) {
    if (!PushHostFingerprintSchema.safeParse(name).success) {
      throw new Error(`IKARUS_PUSH_COMPUTERS: entry ${at + 1} is not a fingerprint of 16 signs`)
    }
  }
  return new Set(names)
}
