import { countTerminalsOfOrca } from '#shared/ikarus/count-terminals-of-orca'

type Options = Parameters<typeof countTerminalsOfOrca>[1]

/** Both apps share the limit of the computer, so the terminals of Orca count for ours. */
export function addTerminalsOfOrca<T extends { terminals: number }>(ours: T, options: Options): T {
  const uid = process.getuid?.()
  return uid === undefined
    ? ours
    : {
        ...ours,
        terminals:
          ours.terminals + countTerminalsOfOrca(`/tmp/.orca-daemon-${uid}/terminals`, options)
      }
}
