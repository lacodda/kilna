import { useMemo, useRef, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { X } from 'lucide-react'
import type { LineMark } from '@/components/ui/marked-text'
import { MarkedText } from '@/components/ui/marked-text'
import { Button } from '@/components/ui/button'
import { withSections } from '@/features/work/tabs/versions/metrics'
import { useDrawnText } from '@/lib/drawnText'
import { cn } from '@/lib/utils'

interface Props {
  /** Which version this is. */
  label: string
  body: string
  /** Its lines the text beside it no longer has. */
  removed: readonly LineMark[]
  counts: { added: number; removed: number } | null
  /** The type the text beside it is set in, so the two lines up. */
  metrics: string
  /** Put it away. Absent where it is not the reader's to put away - the
   *  source a new version is being written from. */
  onClose?: () => void
  /** What can be done with the two of them, over this one. */
  tools?: ReactNode
  /** What the column adds to its own classes: held out of a selection
   *  begun in the text beside it. */
  className?: string
}

/**
 * What stands over one of two texts side by side: which version it is, and
 * how many of its lines the other does not have.
 *
 * Over both, not over the older one alone: a head on one side pushed its text
 * down by its own height, and no line stood level with the one it replaced.
 * The height is set rather than left to what is in it, for the same reason.
 */
export function ColumnHead({
  label,
  count,
  children,
}: {
  label: string
  count: string | null
  children?: ReactNode
}) {
  return (
    <div className="sticky top-0 z-10 flex h-9 shrink-0 items-center gap-2 border-b border-line bg-raise px-3 text-xs text-dim">
      <span className="min-w-0 truncate font-medium">{label}</span>
      <span className="ml-auto flex shrink-0 items-center gap-2">
        {/* The first to go where the column has no room: the lines are tinted. */}
        {count !== null && (
          <span
            className={cn('whitespace-nowrap text-faint', children != null && '@max-3xl:hidden')}
          >
            {count}
          </span>
        )}
        {children}
      </span>
    </div>
  )
}

/**
 * The older side of a comparison: another version, standing to the right of
 * the one being read or written, with its lines that are gone marked.
 *
 * It scrolls with the text beside it rather than on its own - the two share
 * one scroller - so a line and the line it replaced stay level. Its head
 * sticks to the top of that scroller, so which version this is and how far
 * the two have moved apart stay in view down a long text.
 */
export function CompareColumn({
  label,
  body,
  removed,
  counts,
  metrics,
  onClose,
  tools,
  className,
}: Props) {
  const { t } = useTranslation()
  const lineMarks = useMemo(() => withSections(body, removed), [body, removed])
  // A copy out of this column is this version's own characters, wherever
  // the drag that selected them ended.
  const text = useRef<HTMLDivElement>(null)
  useDrawnText(text, body)

  return (
    <aside className={cn('flex min-w-0 flex-1 flex-col border-l border-line', className)}>
      <ColumnHead
        label={label}
        count={
          counts === null
            ? null
            : counts.removed > 0
              ? t('versions.diffRemoved', { count: counts.removed })
              : counts.added === 0
                ? t('versions.diffSame')
                : null
        }
      >
        {tools}
        {onClose !== undefined && (
          <Button
            variant="icon"
            size="icon-sm"
            title={t('versions.stopComparing')}
            aria-label={t('versions.stopComparing')}
            onClick={onClose}
          >
            <X aria-hidden />
          </Button>
        )}
      </ColumnHead>
      <div ref={text}>
        <MarkedText text={body} lineMarks={lineMarks} className={cn(metrics, 'text-dim')} />
      </div>
    </aside>
  )
}
