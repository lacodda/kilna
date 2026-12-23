import { useTranslation } from 'react-i18next'
import type { Composition, CompositionPart, LinePick, StyleType } from '@/lib/api/types'
import { StyleIcon } from '@/lib/styleIcon'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { TileButton } from '@/components/ui/tile-button'

interface Props {
  composition: Composition
  types: readonly StyleType[]
  line: readonly LinePick[]
  blockOf: (pick: LinePick) => string | undefined
  open: string
  onOpen: (typeKey: string) => void
}

/** How many a block takes, as its tile says it: `1`, `1-3`, `1+`. */
const rangeOf = ({ min, max }: CompositionPart): string =>
  max == null ? `${min}+` : max === min ? `${min}` : `${min}-${max}`

/** The blocks of the composition, all at once: what each holds of the line,
 *  and by the colour of its glyph whether that is enough. */
export function BlockGrid({ composition, types, line, blockOf, open, onOpen }: Props) {
  const { t } = useTranslation()
  return (
    <section aria-label={t('styleEditor.blocks')}>
      <ul className="grid grid-cols-2 gap-1.5 @sm:grid-cols-3 @6xl:grid-cols-4">
        {composition.parts.map((part) => {
          const type = types.find((one) => one.key === part.type)
          const held = line.filter((pick) => blockOf(pick) === part.type)
          const right = held.length >= part.min && (part.max == null || held.length <= part.max)
          return (
            <li key={part.type} className="flex min-w-0 flex-col">
              <TileButton
                aria-pressed={open === part.type}
                selected={open === part.type}
                onClick={() => onOpen(part.type)}
                className={cn(
                  'gap-0.5 px-2.5 py-1.5',
                  !right && open !== part.type && 'border-warn/50',
                )}
              >
                <span className="flex items-center gap-1.5">
                  <StyleIcon
                    of={type}
                    aria-hidden
                    className={cn(
                      'size-3.5 shrink-0',
                      !right ? 'text-warn' : held.length > 0 ? 'text-good' : 'text-faint',
                    )}
                  />
                  <span className="min-w-0 truncate text-sm font-medium">
                    {type === undefined ? part.type : sayLabel(type.label)}
                  </span>
                </span>
                <span className="flex items-baseline gap-1.5 text-xs">
                  <span className="min-w-0 flex-1 truncate text-dim">
                    {held.length > 0
                      ? held.map((pick) => pick.text).join(', ')
                      : t(part.min > 0 ? 'styleEditor.needsPick' : 'styleEditor.notSet')}
                  </span>
                  <span className={cn('tabular-nums', right ? 'text-dim' : 'text-warn')}>
                    {held.length}/{rangeOf(part)}
                  </span>
                </span>
              </TileButton>
            </li>
          )
        })}
      </ul>
    </section>
  )
}
