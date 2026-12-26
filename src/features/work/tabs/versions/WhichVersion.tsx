import { cn } from '@/lib/utils'

interface Props {
  role: string
  revision: number
  /** What else is said of it: its name, its day. The empty ones are left out. */
  about?: readonly (string | null)[]
  /** Whether the role is said beside the pane already, so that it goes first
   *  where there is no room: in its own lane, and not in a pane beside it. */
  inLane?: boolean
}

/**
 * Which version a pane holds, at the head of its bar: `Lyrics · v5 · 25 Dec`.
 *
 * The number is what two versions side by side are told apart by, so it is said
 * at any width (v1.39). In a pane with no room the rest is cut from its end,
 * with the whole of it in the tip.
 */
export function WhichVersion({ role, revision, about = [], inLane = false }: Props) {
  const number = `v${String(revision)}`
  const rest = about.filter((one) => one !== null && one !== '')
  return (
    <span
      className="flex min-w-0 font-mono text-xs whitespace-pre text-faint"
      title={[role, number, ...rest].join(' · ')}
    >
      <span className={cn('min-w-0 truncate', inLane && '@max-3xl:hidden')}>{role}</span>
      <span className={cn(inLane && '@max-3xl:hidden')}> · </span>
      <span className="shrink-0">{number}</span>
      {rest.length > 0 && <span className="min-w-0 truncate"> · {rest.join(' · ')}</span>}
    </span>
  )
}
