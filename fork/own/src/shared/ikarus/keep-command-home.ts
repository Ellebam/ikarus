// For the command, which Orca builds without a text in front. Each of its other files comes later.
import { OFF, OURS } from './calls'
import { keepCallsHome } from './keep-calls-home'

keepCallsHome(OFF, { require, scope: globalThis, ours: OURS })
