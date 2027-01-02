import { lazyWithRetry } from '@/app-shell/startup/lazy-with-retry'
import { followLinks } from './door'

// Links are followed from the start of the app. The page itself loads when somebody opens it.
followLinks()

/** The one place in the app where our pages stand. */
export const OurPage = lazyWithRetry(() => import('./PageContent'))
