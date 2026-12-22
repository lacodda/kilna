import { useTranslation } from 'react-i18next'
import type { ProposalPart } from '@/lib/api/types'
import { cn } from '@/lib/utils'
import { Checkbox } from '@/components/ui/checkbox'
import { Radio, RadioGroup } from '@/components/ui/radio-group'
import { LineDiff } from '@/components/LineDiff'

/** A text longer than a line is compared line by line. */
const isText = (text: string) => text.includes('\n') || text.length > 100

interface Props {
  parts: readonly ProposalPart[]
  /** The keys of the parts to keep. */
  chosen: readonly string[]
  onChoose: (keys: string[]) => void
  /** The parts are ways to say one thing: one is taken. */
  oneOf: boolean
}

/**
 * What a proposal changes, a row each: as it is, as it becomes, and a tick to
 * leave it out. A part without a key goes with the whole.
 */
export function ReviewParts({ parts, chosen, onChoose, oneOf }: Props) {
  const { t } = useTranslation()
  const rows = (
    <ul aria-label={t('proposals.changes')} className="flex flex-col">
      {parts.map((part, index) => {
        const key = part.key
        return (
          <li
            // The parts stand in the proposal's order and are never moved.
            key={index}
            className="flex items-start gap-2.5 border-b border-line py-3 first:pt-0 last:border-b-0"
          >
            {key !== undefined &&
              (oneOf ? (
                <Radio value={key} aria-label={part.label} />
              ) : (
                <Checkbox
                  checked={chosen.includes(key)}
                  onCheckedChange={(on) =>
                    onChoose(on ? [...chosen, key] : chosen.filter((one) => one !== key))
                  }
                  aria-label={part.label}
                />
              ))}
            <PartBody
              part={part}
              className={cn('flex-1', key !== undefined && !chosen.includes(key) && 'text-dim')}
            />
          </li>
        )
      })}
    </ul>
  )
  if (!oneOf) return rows
  return (
    <RadioGroup
      aria-label={t('proposals.oneOf')}
      value={chosen[0] ?? ''}
      onValueChange={(key) => onChoose([key])}
    >
      {rows}
    </RadioGroup>
  )
}

function PartBody({ part, className }: { part: ProposalPart; className?: string }) {
  return (
    <div className={cn('flex min-w-0 flex-col gap-1.5', className)}>
      <h4 className="text-sm font-semibold wrap-anywhere">{part.label}</h4>
      <Change was={part.was} now={part.now} />
      {part.note !== undefined && (
        <p className="text-xs whitespace-pre-line text-dim">{part.note}</p>
      )}
      {part.parts.length > 0 && (
        <ul className="flex flex-col gap-2.5 border-l border-line pl-3">
          {part.parts.map((inner, index) => (
            <li key={index}>
              <PartBody part={inner} />
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}

function Change({ was, now }: { was?: string; now?: string }) {
  const { t } = useTranslation()
  if (was === undefined && now === undefined) return null
  if (was !== undefined && now !== undefined && (isText(was) || isText(now))) {
    return <LineDiff was={was} becomes={now} className="max-h-96 text-xs" />
  }
  return (
    <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-0.5 text-sm">
      {was !== undefined && (
        <>
          <dt className="text-xs leading-5 text-faint">
            {t(now === undefined ? 'proposals.goes' : 'proposals.was')}
          </dt>
          <dd className="selectable whitespace-pre-line text-dim wrap-anywhere">{was}</dd>
        </>
      )}
      {now !== undefined && (
        <>
          <dt className="text-xs leading-5 text-faint">
            {t(was === undefined ? 'proposals.appears' : 'proposals.becomes')}
          </dt>
          <dd className="selectable whitespace-pre-line wrap-anywhere">{now}</dd>
        </>
      )}
    </dl>
  )
}
