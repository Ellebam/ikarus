// What our own `ikarus` says about the call that it hands over. It is read once at the start and taken away, so nothing
// that the command starts has it, such as a server and its terminals.
const typed = process.env.IKARUS_TYPED
delete process.env.IKARUS_TYPED
delete process.env.IKARUS_APP_HOP

export const typedAsIkarus = typed === '1'
/** For another program of the app that goes on with the same call. */
export const typedMark = typedAsIkarus ? { IKARUS_TYPED: '1' } : {}
