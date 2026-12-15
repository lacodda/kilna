import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Ban, BookmarkPlus, Star } from 'lucide-react'
import { createStyleBrick, updateStyleBrick } from '@/lib/api/styles'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useStarredLayouts } from '@/lib/starredLayouts'
import { say as sayLabel, styleTypesOf, useProfile } from '@/lib/useProfile'
import { say as toast } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import type {
  CoverColumn,
  CoverCrop,
  CoverDepth,
  CoverLayoutOption,
  CoverPlace,
  CoverRow,
  CoverSize,
  CoverSubject,
  Framing,
} from '@/lib/api/types'
import { cn } from '@/lib/utils'
import { cropCaptionKey, cropKey, layoutKey, whereKey } from '@/lib/subjectWords'
import { TileButton } from '@/components/ui/tile-button'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { SchemeView } from '@/features/cover/SchemeView'
import { DiscreteScalePicker } from '@/components/DiscreteScalePicker'

const COLUMNS: readonly CoverColumn[] = ['left', 'centre', 'right']
const ROWS: readonly CoverRow[] = ['top', 'middle', 'bottom']
const SIZES: readonly CoverSize[] = ['small', 'emblem', 'large', 'full', 'over', 'macro']
const CROPS: readonly CoverCrop[] = ['full', 'waist', 'bust', 'head', 'detail']
/** The title's three by three grid, row by row (v0.173). */
const GRID: readonly CoverPlace[] = [
  'topLeft',
  'top',
  'topRight',
  'left',
  'centre',
  'right',
  'bottomLeft',
  'bottom',
  'bottomRight',
]
/** The places that take the frame as a whole. */
const WHOLE: readonly CoverPlace[] = ['vertical', 'diagonal', 'chaotic', 'poster']
const DEPTHS: readonly CoverDepth[] = ['front', 'middle', 'back']

interface Props {
  framing: Framing | null
  /** The eight layouts, each with its starting frame drawn small, and the
   *  frames the owner saved after them (v0.173). */
  layouts: CoverLayoutOption[]
  /** Whether the picture carries words, and so a place for its title. */
  lettering: boolean
  /** What the picture is of: with it, the shot scale starts at "no
   *  subject", which makes a picture of the scene alone (v0.135). */
  subject?: CoverSubject
  onSubject?: (subject: CoverSubject) => void
  disabled?: boolean
  onChange: (framing: Framing) => void
  /** "No frame" in one press: the picture is staged by its scene alone. */
  onClear?: () => void
}

/** Past this many layouts the list offers a search. */
const SEARCHED_FROM = 9

/**
 * Where the title goes in a built frame: for the constructor's lettering
 * section, which says everything about the words in one place (v0.135).
 *
 * A three by three grid of the frame - a corner holds a small label, an
 * edge a block, the middle a line across - and beside it the four ways a
 * title takes the frame as a whole (v0.173).
 */
export function TitlePlacePick({
  framing,
  disabled,
  onChange,
}: {
  framing: Framing
  disabled?: boolean
  onChange: (framing: Framing) => void
}) {
  const { t } = useTranslation()
  const set = (place: string) => onChange({ ...framing, place: place as CoverPlace })
  return (
    <div className="flex flex-wrap items-start gap-2">
      {/* `h-auto`: a segmented control stands on the control row's height,
          and a grid of segments ran over the row below. */}
      <SegmentedControl
        aria-label={t('cover.framing.placeGrid')}
        value={GRID.includes(framing.place) ? framing.place : ''}
        disabled={disabled}
        onValueChange={set}
        className="grid h-auto w-fit grid-cols-3 gap-0.5"
      >
        {GRID.map((place) => (
          <Segment
            key={place}
            value={place}
            aria-label={t(`cover.place.${place}`)}
            className="h-4.5 w-6.5 px-0"
          >
            <span
              aria-hidden
              className={
                place === 'centre' || place === 'top' || place === 'bottom'
                  ? 'h-1 w-3 rounded-full bg-current'
                  : place === 'left' || place === 'right'
                    ? 'h-3 w-1 rounded-full bg-current'
                    : 'size-1.5 rounded-full bg-current'
              }
            />
          </Segment>
        ))}
      </SegmentedControl>
      <SegmentedControl
        aria-label={t('cover.framing.placeWhole')}
        value={WHOLE.includes(framing.place) ? framing.place : ''}
        disabled={disabled}
        onValueChange={set}
        className="h-auto flex-wrap"
      >
        {WHOLE.map((place) => (
          <Segment key={place} value={place} className="px-2 py-0.5 text-xs">
            {t(`cover.place.${place}`)}
          </Segment>
        ))}
      </SegmentedControl>
    </div>
  )
}

/**
 * Where the title stands against the subject (v0.173): in front of it,
 * beside it, or behind it - behind only where there is a subject to stand
 * behind, so on a picture of nobody that stop is shut.
 */
export function TitleDepthPick({
  framing,
  subject,
  disabled,
  onChange,
}: {
  framing: Framing
  subject: CoverSubject
  disabled?: boolean
  onChange: (framing: Framing) => void
}) {
  const { t } = useTranslation()
  const nobody = subject === 'none'
  return (
    <div className="flex flex-col gap-1">
      <SegmentedControl
        aria-label={t('cover.depth.title')}
        value={framing.depth}
        disabled={disabled}
        onValueChange={(depth) => onChange({ ...framing, depth: depth as CoverDepth })}
        className="w-fit"
      >
        {DEPTHS.map((depth) => (
          <Segment
            key={depth}
            value={depth}
            disabled={depth === 'back' && nobody}
            className="px-2 text-xs"
          >
            {t(`cover.depth.${depth}`)}
          </Segment>
        ))}
      </SegmentedControl>
      {/* What the chosen stop does - or why the last one is shut. */}
      <span className="text-xs text-faint">
        {nobody && framing.depth !== 'front'
          ? t('cover.depth.backNeedsSubject')
          : t(`cover.depth.${framing.depth}Hint`)}
      </span>
    </div>
  )
}

/** The shot scale's stops: no subject at all, then how much of it shows. */
type Shot = 'none' | CoverCrop

/**
 * The built frame (v0.88): eight layouts drawn small, then where the subject
 * stands on a three by three grid, how big, how much of it shows and - on a
 * picture with words - where the title goes. Its words follow the subject:
 * "the hero" only of a person (v0.174).
 *
 * Picking a layout sets the other five to its own; each can then be moved
 * on its own, and the layout still says how the objects are composed. The
 * thumbnails are the layouts' starting frames as the backend draws them, so
 * a layout looks here the way it will look on the stage beside the prompt.
 */
export function FramingPicker({
  framing,
  layouts,
  lettering,
  subject,
  onSubject,
  disabled,
  onChange,
  onClear,
}: Props) {
  const { t } = useTranslation()
  const [starred, setStarred] = useStarredLayouts()
  const [text, setText] = useState('')
  const needle = text.trim().toLowerCase()
  // The words follow what the picture is of (v0.174): a thing has no head
  // to put the title behind. A frame a pack shipped is named in the
  // window's language (v0.214).
  const nameOf = (option: CoverLayoutOption) =>
    option.preset === null
      ? t(layoutKey(option.framing.layout, subject))
      : option.preset.label !== null
        ? sayLabel(option.preset.label)
        : option.preset.name
  const where = t(whereKey(subject))
  const cropCaption = t(cropCaptionKey(subject))
  const isStarred = (option: CoverLayoutOption) =>
    option.preset !== null ? option.preset.favorite : starred.includes(option.framing.layout)
  // The saved frame the picture is, if it is one: then that tile is the
  // pressed one, not its layout's.
  const saved = layouts.find(
    (option) => option.preset !== null && framing !== null && same(option.framing, framing),
  )
  const isOn = (option: CoverLayoutOption) =>
    option.preset !== null
      ? option === saved
      : saved === undefined && framing?.layout === option.framing.layout
  // The starred first, then the rest in their order; a search narrows both.
  const listed = layouts
    .filter((option) => needle === '' || nameOf(option).toLowerCase().includes(needle))
    .sort((a, b) => Number(isStarred(b)) - Number(isStarred(a)))
  const set = (patch: Partial<Framing>) => {
    if (framing !== null) onChange({ ...framing, ...patch })
  }
  const star = useAppMutation({
    mutationFn: ({ id, favorite }: { id: string; favorite: boolean }) =>
      updateStyleBrick(id, { favorite }),
    refresh: refresh.style,
  })

  return (
    <div className="flex flex-col gap-2.5">
      {layouts.length + 1 >= SEARCHED_FROM && (
        <Input
          type="search"
          value={text}
          placeholder={t('cover.framing.search')}
          aria-label={t('cover.framing.search')}
          onChange={(event) => setText(event.target.value)}
        />
      )}
      <ul aria-label={t('cover.framing.layouts')} className="grid grid-cols-4 gap-1.5">
        {onClear !== undefined && needle === '' && (
          <li className="flex">
            <TileButton
              selected={framing === null}
              aria-pressed={framing === null}
              disabled={disabled}
              onClick={onClear}
              className="w-full items-center justify-center gap-1 p-1 text-2xs"
            >
              <Ban aria-hidden className="size-5 text-faint" />
              <span className="truncate">{t('cover.framing.none')}</span>
            </TileButton>
          </li>
        )}
        {listed.map((option) => {
          const on = isOn(option)
          const name = nameOf(option)
          const starredNow = isStarred(option)
          const preset = option.preset
          return (
            <li key={preset?.id ?? option.framing.layout} className="relative flex">
              <TileButton
                selected={on}
                aria-pressed={on}
                disabled={disabled}
                title={name}
                onClick={() => onChange(option.framing)}
                className={cn('w-full gap-1 p-1 text-2xs', on && 'text-accent')}
              >
                <SchemeView scheme={option.scheme} label={name} decorative />
                <span className="truncate">{name}</span>
              </TileButton>
              {/* Beside the tile rather than in it: a button cannot hold one. */}
              <Button
                variant="icon"
                size="icon-xs"
                aria-pressed={starredNow}
                aria-label={t('cover.framing.star', { name })}
                title={t('cover.framing.star', { name })}
                onClick={() =>
                  preset === null
                    ? setStarred(option.framing.layout, !starredNow)
                    : star.mutate({ id: preset.id, favorite: !starredNow })
                }
                className="absolute top-0.5 right-0.5"
              >
                <Star aria-hidden className={starredNow ? 'fill-current text-warn' : undefined} />
              </Button>
            </li>
          )
        })}
      </ul>

      {framing !== null && (
        <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-3 gap-y-2">
          <span className="caption">{where}</span>
          {/* `h-auto`: a segmented control stands on the control row's
              height, and a grid or a wrapped row of segments ran over the
              row below. */}
          <SegmentedControl
            aria-label={where}
            value={`${framing.column}:${framing.row}`}
            disabled={disabled}
            onValueChange={(next) => {
              const [column, row] = next.split(':') as [CoverColumn, CoverRow]
              set({ column, row })
            }}
            className="grid h-auto w-fit grid-cols-3 gap-0.5"
          >
            {ROWS.flatMap((row) =>
              COLUMNS.map((column) => (
                <Segment
                  key={`${column}:${row}`}
                  value={`${column}:${row}`}
                  aria-label={t('cover.framing.at', {
                    column: t(`cover.column.${column}`),
                    row: t(`cover.row.${row}`),
                  })}
                  className="h-4.5 w-6.5 px-0"
                >
                  <span aria-hidden className="size-1.5 rounded-full bg-current" />
                </Segment>
              )),
            )}
          </SegmentedControl>

          {/* Two scales of stops rather than rows of words (v0.135): how
              big the subject is, and how much of it shows - the second
              starting at no subject at all. */}
          <span className="caption">{t('cover.framing.size')}</span>
          <DiscreteScalePicker<CoverSize>
            label={t('cover.framing.size')}
            value={framing.size}
            disabled={disabled}
            onChange={(size) => set({ size })}
            steps={SIZES.map((size) => ({ value: size, label: t(`cover.size.${size}`) }))}
          />

          <span className="caption">{cropCaption}</span>
          <DiscreteScalePicker<Shot>
            label={cropCaption}
            value={subject === 'none' && onSubject !== undefined ? 'none' : framing.crop}
            disabled={disabled}
            onChange={(shot) => {
              if (shot === 'none') {
                onSubject?.('none')
                return
              }
              if (subject === 'none') onSubject?.('object')
              set({ crop: shot })
            }}
            steps={[
              ...(onSubject === undefined
                ? []
                : [{ value: 'none' as const, label: t('cover.framing.noSubject') }]),
              ...CROPS.map((crop) => ({ value: crop, label: t(cropKey(crop, subject)) })),
            ]}
          />

          {lettering && (
            <>
              <span className="caption">{t('cover.framing.place')}</span>
              <TitlePlacePick framing={framing} disabled={disabled} onChange={onChange} />
            </>
          )}
        </div>
      )}
      {framing !== null && saved === undefined && <SavePreset framing={framing} />}
    </div>
  )
}

/** Whether two frames are the same frame, setting for setting. */
function same(a: Framing, b: Framing): boolean {
  return (
    a.layout === b.layout &&
    a.column === b.column &&
    a.row === b.row &&
    a.size === b.size &&
    a.crop === b.crop &&
    a.place === b.place &&
    a.depth === b.depth
  )
}

/**
 * "Save this frame as a preset" (v0.173): the frame as it stands, kept as a
 * brick of the type the profile keeps frames in, under a name - offered
 * after the eight layouts from then on, in every constructor. A craft with
 * no such type offers nothing to save into.
 */
function SavePreset({ framing }: { framing: Framing }) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const [name, setName] = useState<string | null>(null)
  const type = styleTypesOf(config).find(
    (one) => one.form === 'framing' && (one.retired === undefined || one.retired === null),
  )
  const save = useAppMutation({
    mutationFn: (title: string) =>
      createStyleBrick({ type_key: type?.key ?? '', name: title, framing }),
    refresh: refresh.style,
    onSuccess: () => {
      setName(null)
      toast.ok(t('cover.framing.presetSaved'))
    },
  })
  if (type === undefined) return null
  if (name === null)
    return (
      <Button variant="link" className="w-fit text-xs" onClick={() => setName('')}>
        <BookmarkPlus aria-hidden />
        {t('cover.framing.savePreset')}
      </Button>
    )
  return (
    <form
      className="flex items-center gap-1.5"
      onSubmit={(event) => {
        event.preventDefault()
        if (name.trim() !== '') save.mutate(name.trim())
      }}
    >
      <Input
        autoFocus
        value={name}
        placeholder={t('cover.framing.presetName')}
        aria-label={t('cover.framing.presetName')}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Escape') setName(null)
        }}
      />
      <Button
        type="submit"
        size="sm"
        variant="primary"
        disabled={name.trim() === '' || save.isPending}
      >
        {t('cover.framing.presetSave')}
      </Button>
      <Button type="button" size="sm" variant="ghost" onClick={() => setName(null)}>
        {t('dialog.cancel')}
      </Button>
    </form>
  )
}
