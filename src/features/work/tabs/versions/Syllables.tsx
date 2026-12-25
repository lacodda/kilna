import { useTranslation } from 'react-i18next'
import type { LineSyllables } from '@/lib/api/types'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import type { LineBox } from '@/features/work/tabs/versions/lineBoxes'

/** The lines that do not fit the tune the lines around them are sung to. */
export function linesOff(
  lines: readonly LineSyllables[],
): { line: number; count: number; expected: number }[] {
  return lines.flatMap(({ count, expected }, line) =>
    count !== null && expected !== null ? [{ line, count, expected }] : [],
  )
}

/**
 * How many syllables each line is sung in, in the gutter of the text (v1.38):
 * level with its line, and a line two or more away from what the tune asks for
 * in the colour of a warning.
 */
export function SyllableGutter({
  lines,
  boxes,
}: {
  lines: readonly LineSyllables[]
  boxes: readonly LineBox[]
}) {
  return (
    <div aria-hidden className="unselectable pointer-events-none absolute inset-y-0 left-0 w-9">
      {lines.map(({ count, expected }, line) => {
        const box = boxes[line]
        if (count === null || box === undefined) return null
        return (
          <span
            key={line}
            style={{ top: box.top }}
            className={cn(
              'absolute right-0 font-mono text-xs leading-[calc(1.75*var(--editor-size))] tabular-nums',
              expected === null ? 'text-faint' : 'font-semibold text-warn',
            )}
          >
            {count}
          </span>
        )
      })}
    </div>
  )
}

/** The lines that are off, each with how far, and the way to it. */
export function SyllableStrip({
  text,
  lines,
  onFind,
}: {
  text: string
  lines: readonly LineSyllables[]
  onFind: (line: number) => void
}) {
  const { t } = useTranslation()
  const off = linesOff(lines)
  const said = text.split('\n')
  return (
    <div className="flex max-h-28 flex-col gap-1 overflow-y-auto border-b border-line px-3 py-1.5 text-xs text-dim">
      {off.length === 0 && <span>{t('versions.syllables.even')}</span>}
      {off.map(({ line, count, expected }) => (
        <div key={line} className="flex items-center gap-2">
          <span className="min-w-0 truncate font-mono font-semibold text-warn">
            {(said[line] ?? '').trim()}
          </span>
          <span className="shrink-0">{t('versions.syllables.off', { count, expected })}</span>
          <Button variant="link" className="shrink-0 text-xs" onClick={() => onFind(line)}>
            {t('versions.showInText')}
          </Button>
        </div>
      ))}
    </div>
  )
}
