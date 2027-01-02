import { Inbox } from 'lucide-react'
import { cn } from '@/lib/class-names'
import { ikarusIsHere, openIkarus } from './door'

/** The way in from the side list. */
export function NeedsYouButton({ active }: { active: boolean }) {
  if (!ikarusIsHere()) return null
  return (
    <button
      type="button"
      data-workspace-board-dismiss=""
      aria-current={active ? 'page' : undefined}
      onClick={() => openIkarus()}
      className={cn(
        'flex min-h-8 w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-[13px] font-medium tracking-tight transition-colors',
        active ? 'bg-worktree-sidebar-accent text-worktree-sidebar-accent-foreground' : 'text-worktree-sidebar-foreground/60 hover:bg-worktree-sidebar-foreground/8'
      )}
    >
      <Inbox className={cn('size-4 shrink-0', !active && 'opacity-30 forced-colors:opacity-100')} strokeWidth={active ? 2.25 : 1.75} aria-hidden />
      <span className="flex-1">Needs you</span>
    </button>
  )
}
