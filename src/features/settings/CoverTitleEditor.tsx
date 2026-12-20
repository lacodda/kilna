import { Fragment } from 'react'
import { useTranslation } from 'react-i18next'
import type {
  CoverCut,
  CoverTitleAlign,
  CoverTitleBand,
  CoverTitleRules,
  ReleaseKind,
} from '@/lib/api/types'
import { say as sayLabel } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { NumberField } from '@/components/ui/number-field'

/** The bounds the profile checks: `profile::config::release`. */
const MOST_CUT_SIDE = 40
const MOST_TITLE_LINES = 6
const MOST_SMALLEST = 20

const BANDS: CoverTitleBand[] = ['frame', 'top', 'middle', 'bottom']
const ALIGNS: CoverTitleAlign[] = ['left', 'centre', 'right']
const SIDES: (keyof CoverCut)[] = ['top', 'bottom', 'left', 'right']
/** One width for the lines and the smallest letters, wide enough for "not said". */
const FIELD = 'w-44'

/**
 * How each door's cover sets its title (v0.255, ADR 0150): the band it
 * stands in, what the place cuts off, how many lines a long one takes, its
 * smallest letters, how its lines run. Said once here, said in every cover
 * prompt of that shape and drawn on its scheme. Offered for the doors that
 * have a cover shape - the rules are the picture's.
 */
export function CoverTitleEditor({
  doors,
  onDoor,
}: {
  doors: ReleaseKind[]
  onDoor: (key: string, changes: Partial<ReleaseKind>) => void
}) {
  const { t } = useTranslation()
  const shaped = doors.filter((door) => (door.cover_format ?? null) !== null)
  if (shaped.length === 0) return null

  return (
    <FieldGroup label={t('editor.coverTitle')} help={t('editor.coverTitleHint')}>
      <ul className="flex flex-col gap-2">
        {shaped.map((door) => (
          <DoorRules
            key={door.key}
            door={door}
            onChange={(rules) => onDoor(door.key, { cover_title: rules })}
          />
        ))}
      </ul>
    </FieldGroup>
  )
}

function DoorRules({
  door,
  onChange,
}: {
  door: ReleaseKind
  onChange: (rules: CoverTitleRules) => void
}) {
  const { t } = useTranslation()
  const rules: CoverTitleRules = door.cover_title ?? {}
  const name = sayLabel(door.label)
  const format = door.cover_format ?? ''
  const [width, height] = format.split(':').map(Number)
  const tall = width !== undefined && height !== undefined && height > width
  // A part emptied is a part not said; the set stays, even emptied, so a
  // shipped rule the owner took off does not come back with an update.
  const put = (changes: Partial<CoverTitleRules>) => {
    const next: CoverTitleRules = { ...rules, ...changes }
    for (const key of Object.keys(next) as (keyof CoverTitleRules)[]) {
      if (next[key] === undefined) delete next[key]
    }
    onChange(next)
  }
  const cut: CoverCut = rules.cut ?? { top: 0, bottom: 0, left: 0, right: 0 }
  const putCut = (side: keyof CoverCut, value: number | null) => {
    const next = { ...cut, [side]: value ?? 0 }
    put({ cut: SIDES.every((one) => next[one] === 0) ? undefined : next })
  }
  const said =
    rules.band !== undefined ||
    rules.cut !== undefined ||
    rules.lines !== undefined ||
    rules.smallest !== undefined ||
    rules.align !== undefined

  return (
    <li
      role="group"
      aria-label={t('editor.coverTitleOf', { door: name })}
      className="flex flex-col gap-2 rounded-md border border-line p-2.5 text-xs"
    >
      <div className="flex items-center gap-2 text-dim">
        <code aria-hidden className="font-mono">
          {door.key}
        </code>
        <span className="min-w-0 flex-1 truncate">{`${name} · ${format}`}</span>
        {said && (
          <Button size="xs" variant="ghost" onClick={() => onChange({})}>
            {t('editor.coverTitleClear')}
          </Button>
        )}
      </div>
      <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-1.5">
        <span className="text-faint">{t('editor.coverTitleBand')}</span>
        <Select
          className="w-64"
          aria-label={t('editor.coverTitleBandOf', { door: name })}
          placeholder={tall ? t('editor.coverTitleBandTall') : t('editor.coverTitleBandUnsaid')}
          value={rules.band ?? ''}
          onChange={(band) => put({ band: band === '' ? undefined : (band as CoverTitleBand) })}
          options={BANDS.map((band) => ({
            value: band,
            label: t(`editor.coverTitleBands.${band}`),
          }))}
        />
        <span className="text-faint">{t('editor.coverTitleLines')}</span>
        {/* The unit stands beside the field rather than in it, so every
            field of the set is one width whatever its unit says. */}
        <span className="flex items-center gap-2">
          <NumberField
            className={FIELD}
            min={1}
            max={MOST_TITLE_LINES}
            step={1}
            value={rules.lines ?? null}
            placeholder={t('editor.coverTitleUnsaid')}
            aria-label={t('editor.coverTitleLinesOf', { door: name })}
            onValueChange={(lines) => put({ lines: lines ?? undefined })}
          />
          <span className="text-dim">{t('editor.coverTitleLinesUnit')}</span>
        </span>
        <span className="text-faint">{t('editor.coverTitleAlign')}</span>
        <Select
          className="w-64"
          aria-label={t('editor.coverTitleAlignOf', { door: name })}
          placeholder={t('editor.coverTitleAlignUnsaid')}
          value={rules.align ?? ''}
          onChange={(align) =>
            put({ align: align === '' ? undefined : (align as CoverTitleAlign) })
          }
          options={ALIGNS.map((align) => ({
            value: align,
            label: t(`editor.coverTitleAligns.${align}`),
          }))}
        />
        <span className="text-faint">{t('editor.coverTitleSmallest')}</span>
        <span className="flex items-center gap-2">
          <NumberField
            className={FIELD}
            min={1}
            max={MOST_SMALLEST}
            step={1}
            value={rules.smallest ?? null}
            placeholder={t('editor.coverTitleUnsaid')}
            aria-label={t('editor.coverTitleSmallestOf', { door: name })}
            onValueChange={(smallest) => put({ smallest: smallest ?? undefined })}
          />
          <span className="text-dim">{t('editor.coverTitleSmallestUnit')}</span>
        </span>
        <span className="text-faint">{t('editor.coverTitleCut')}</span>
        {/* Two sides a row - the top and the bottom, then the left and the
            right - so the four never break a row in the middle of a pair. */}
        <div className="grid w-fit grid-cols-[auto_auto_auto_auto] items-center gap-x-2 gap-y-1.5">
          {SIDES.map((side) => (
            <Fragment key={side}>
              <span aria-hidden className="text-right text-faint">
                {t(`editor.coverTitleSides.${side}`)}
              </span>
              <NumberField
                className="w-36"
                min={0}
                max={MOST_CUT_SIDE}
                step={1}
                value={cut[side] === 0 ? null : cut[side]}
                placeholder="0"
                unit="%"
                aria-label={t('editor.coverTitleCutOf', {
                  door: name,
                  side: t(`editor.coverTitleSides.${side}`),
                })}
                onValueChange={(value) => putCut(side, value)}
              />
            </Fragment>
          ))}
        </div>
      </div>
    </li>
  )
}
