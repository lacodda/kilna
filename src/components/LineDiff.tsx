import { useMemo } from 'react'
import { diffLines } from '@/lib/diff'
import { cn } from '@/lib/utils'

/**
 * What a text was against what it becomes, line by line: the lines that go
 * on the bad ground with a minus, the lines that come on the good with a
 * plus, the rest as they stand. For text revised by the line - a skill's
 * method, a list written out - where a word-by-word reading is confetti.
 * Shared by what kilna ships beside the profile (ADR 0087) and what an agent
 * proposes for it (v0.187).
 */
export function LineDiff({
  was,
  becomes,
  className,
}: {
  was: string
  becomes: string
  className?: string
}) {
  const lines = useMemo(() => diffLines(was, becomes), [was, becomes])
  return (
    <ol
      className={cn(
        'selectable max-h-60 overflow-y-auto rounded-md border border-line bg-bg py-1 font-mono leading-relaxed',
        className,
      )}
    >
      {lines.map((line, index) => (
        // Lines repeat - a blank one, a closing bracket - so the place is
        // the identity.
        <li
          key={index}
          data-change={line.kind}
          className={cn(
            'px-2 whitespace-pre-wrap',
            line.kind === 'added' && 'bg-good-soft',
            line.kind === 'removed' && 'bg-bad-soft text-dim',
          )}
        >
          <span aria-hidden className="mr-2 inline-block w-2 text-dim select-none">
            {line.kind === 'added' ? '+' : line.kind === 'removed' ? '−' : ' '}
          </span>
          {line.text === '' ? ' ' : line.text}
        </li>
      ))}
    </ol>
  )
}
