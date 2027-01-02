// What a computer says about its programs. A computer that sends nothing is an older one or one of Orca, so its state is not known.

/** no-answer: the program is there and did not say it, for example without a network. It never means expired. */
export type ProgramState = 'missing' | 'signed-out' | 'expired' | 'ready' | 'no-answer'

export type ReadyProgram = {
  id: string
  name: string
  state: ProgramState
  /** Only with ready. false: a sign-in is saved, and the program cannot say whether the service still takes it. */
  checked?: boolean
}
