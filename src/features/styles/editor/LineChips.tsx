import { useTranslation } from 'react-i18next'
import { ArrowLeft, ArrowRight, X } from 'lucide-react'
import type { LinePhrase, LinePick } from '@/lib/api/types'
import { phraseKey, says } from '@/lib/styleLine'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'

interface Props {
  line: readonly LinePick[]
  /** What the work's fields close the text with. */
  closing: readonly string[]
  /** The phrase picked out, by its key. */
  chosen: string | null
  /** The name of the block a phrase stands in; empty for one in none. */
  blockOf: (pick: LinePick) => string
  known: (pick: LinePick) => LinePhrase | undefined
  meaningOf: (brickId: string) => string
  /** The phrases the saved version lacks, while the two are compared. */
  added: readonly LinePick[]
  onChoose: (pick: LinePick | null) => void
  onMove: (pick: LinePick, by: number) => void
  onRemove: (pick: LinePick) => void
}

/** The line itself: a chip a phrase, the first the heaviest; the one picked
 *  out is moved, taken away and explained under it. */
export function LineChips({
  line,
  closing,
  chosen,
  blockOf,
  known,
  meaningOf,
  added,
  onChoose,
  onMove,
  onRemove,
}: Props) {
  const { t } = useTranslation()
  const at = line.findIndex((pick) => phraseKey(pick.text) === chosen)
  const pick = line[at]
  const brick = pick === undefined ? undefined : known(pick)?.brick_id
  const about =
    pick === undefined
      ? ''
      : [
          blockOf(pick) || t('styleEditor.noBlock'),
          brick === undefined ? t('styleEditor.ownPhrase') : meaningOf(brick),
        ]
          .filter((part) => part !== '')
          .join(' · ')

  return (
    <>
      {line.length === 0 ? (
        <p className="text-sm text-dim">{t('styleEditor.empty')}</p>
      ) : (
        <ol className="flex max-h-40 flex-wrap gap-1.5 overflow-y-auto">
          {line.map((one) => {
            const key = phraseKey(one.text)
            return (
              <li key={key} className="max-w-full">
                <Chip
                  pressed={key === chosen}
                  onPressedChange={(on) => onChoose(on ? one : null)}
                  className={cn(
                    'max-w-full font-mono',
                    known(one)?.artist?.sure === true && 'border-bad',
                    says(added, one.text) && 'border-good',
                  )}
                  title={blockOf(one) || t('styleEditor.noBlock')}
                >
                  <span className="truncate">{one.text}</span>
                </Chip>
              </li>
            )
          })}
          {closing.map((field) => (
            <li key={field}>
              <Chip variant="dashed" className="font-mono" title={t('styleEditor.fields')}>
                {field}
              </Chip>
            </li>
          ))}
        </ol>
      )}
      {pick !== undefined && (
        <div className="flex flex-wrap items-center gap-1 rounded-md bg-soft px-2.5 py-1.5">
          <b className="min-w-0 flex-1 truncate font-mono text-sm font-medium">{pick.text}</b>
          <Button
            variant="icon"
            size="icon-xs"
            aria-label={t('styleEditor.earlier')}
            title={t('styleEditor.earlier')}
            disabled={at === 0}
            onClick={() => onMove(pick, -1)}
          >
            <ArrowLeft aria-hidden />
          </Button>
          <Button
            variant="icon"
            size="icon-xs"
            aria-label={t('styleEditor.later')}
            title={t('styleEditor.later')}
            disabled={at === line.length - 1}
            onClick={() => onMove(pick, 1)}
          >
            <ArrowRight aria-hidden />
          </Button>
          <Button
            variant="icon"
            size="icon-xs"
            aria-label={t('styleEditor.remove')}
            title={t('styleEditor.remove')}
            onClick={() => onRemove(pick)}
          >
            <X aria-hidden />
          </Button>
          <span className="basis-full text-xs text-dim">{about}</span>
        </div>
      )}
    </>
  )
}
