import { useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Check, ChevronRight, Eye, Merge, X } from 'lucide-react'
import { advised } from '@/lib/advice'
import { createVersion } from '@/lib/api/versions'
import type { Version } from '@/lib/api/types'
import { assembled, mergeRows, taken, type MergeRow, type Side } from '@/lib/merge'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { sectionLines } from '@/lib/sections'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogDescription,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from '@/components/ui/dialog'

/** One of the two versions a new one is put together from. */
export interface MergeSide {
  /** `v5`. */
  label: string
  /** What is said of it beside its name: its day, that it is the open one. */
  about: string
  body: string
}

interface Props {
  workId: string
  role: string
  /** The open version, and the parent of what is saved. */
  a: MergeSide & { id: string }
  b: MergeSide
  /** What the new one will be called: `v6`. */
  next: string
  /** Whether it becomes the current version, as any new draft does. */
  current: boolean
  /** The type the texts are set in. */
  face: string
  /** The comparison of the two (v1.38): what it is clear about is picked
   *  before the window opens, and the rest is the person's. */
  review?: string
  /** The open one is being typed and not on disk yet. */
  waits?: boolean
  onSaved: (version: Version) => void
}

type Differ = Extract<MergeRow, { kind: 'differ' }>
type One = 'a' | 'b'

/**
 * A version put together from two, a line at a time (v1.38): the button over
 * the comparison, and the window it opens.
 *
 * What the two share is taken by itself; where they part, a line is picked from
 * one side or the other, or both are kept, one after the other. It is saved as
 * the next version, so neither of the two is touched. What was picked is kept
 * while the two stay side by side: a look back at the text does not begin it
 * all again.
 */
export function MergeButton(props: Props) {
  const { t } = useTranslation()
  const [open, setOpen] = useState(false)
  // Picked for these two texts: another pair, or a line typed since, begins anew.
  const pair = `${props.a.body}\u0000${props.b.body}`
  const [picked, setPicked] = useState<{ pair: string; sides: ReadonlyMap<number, Side> }>({
    pair,
    sides: new Map(),
  })
  const { a, b, review, waits = false } = props
  const advice = useMemo(
    () =>
      review === undefined
        ? new Map<number, Side>()
        : advised(mergeRows(a.body, b.body), review, { a: a.label, b: b.label }),
    [a.body, a.label, b.body, b.label, review],
  )
  const sides = picked.pair === pair && picked.sides.size > 0 ? picked.sides : advice
  const byReview = advice.size > 0

  return (
    <>
      <Button
        variant={byReview ? 'primary' : 'ghost'}
        size={review === undefined ? 'xs' : 'sm'}
        title={t(byReview ? 'merge.byReviewHint' : 'merge.openHint')}
        disabled={waits || a.body === b.body}
        onClick={() => setOpen(true)}
      >
        <Merge aria-hidden />
        {/* Over a narrow column, the mark alone: the versions' numbers and
            the steps through the differences need the room more (v1.39). */}
        <span className={cn(review === undefined && '@max-3xl:sr-only')}>
          {t(byReview ? 'merge.byReview' : 'merge.open')}
        </span>
      </Button>
      {/* A press beside the window does not put it away: a dozen choices are
          behind it. */}
      <Dialog open={open} onOpenChange={setOpen} disablePointerDismissal>
        <DialogPopup size="full" className="max-w-6xl">
          {open && (
            <MergeWindow
              {...props}
              sides={sides}
              advised={byReview}
              onSides={(next) => setPicked({ pair, sides: next })}
              onClose={() => setOpen(false)}
            />
          )}
        </DialogPopup>
      </Dialog>
    </>
  )
}

function MergeWindow({
  workId,
  role,
  a,
  b,
  next,
  current,
  face,
  onSaved,
  sides,
  advised: byReview,
  onSides,
  onClose,
}: Props & {
  advised: boolean
  sides: ReadonlyMap<number, Side>
  onSides: (sides: ReadonlyMap<number, Side>) => void
  onClose: () => void
}) {
  const { t } = useTranslation()
  const [result, setResult] = useState(false)
  const rows = useMemo(() => mergeRows(a.body, b.body), [a.body, b.body])
  const differing = useMemo(
    () => rows.flatMap((row, index) => (row.kind === 'differ' ? [index] : [])),
    [rows],
  )
  const left = differing.filter((index) => !sides.has(index))
  const body = useRef<HTMLDivElement>(null)
  const made = useMemo(() => assembled(rows, sides), [rows, sides])
  // Taken whole from one of the two, it is that one over again.
  const same = left.length > 0 ? undefined : [a, b].find((side) => side.body === made)

  const save = useAppMutation({
    mutationFn: () =>
      createVersion(workId, {
        role,
        body: made,
        make_current: current,
        parent_version_id: a.id,
      }),
    failure: 'toast.versionSaveFailed',
    refresh: refresh.version(workId),
    onSuccess: (version) => {
      onClose()
      onSaved(version)
    },
  })

  const pick = (indexes: readonly number[], side: Side) => {
    onSides(new Map([...sides, ...indexes.map((index) => [index, side] as const)]))
  }
  // The line last picked or gone to: where the next one is counted from.
  const here = useRef(-1)
  // The line pressed, or with Shift all of its run: a verse rewritten whole is
  // taken whole.
  const pickAt = (index: number, side: Side, whole: boolean) => {
    here.current = index
    const run = (rows[index] as Differ).run
    pick(whole ? differing.filter((one) => (rows[one] as Differ).run === run) : [index], side)
  }

  const choice = (index: number, side: One) =>
    body.current?.querySelector<HTMLElement>(`[data-choice="${String(index)}-${side}"]`)
  const goTo = (index: number | undefined, side: One) => {
    if (index === undefined) return
    here.current = index
    const at = choice(index, side)
    at?.scrollIntoView({ block: 'center' })
    at?.focus()
  }
  // The next line nobody chose for, and round to the first.
  const goOn = () => goTo(left.find((index) => index > here.current) ?? left[0], 'a')

  const onKeyDown = (event: KeyboardEvent, index: number, side: One) => {
    const at = differing.indexOf(index)
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      event.preventDefault()
      const to = event.key === 'ArrowLeft' ? 'a' : 'b'
      pick([index], to)
      goTo(index, to)
    }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      goTo(differing[at + (event.key === 'ArrowDown' ? 1 : -1)], side)
    }
  }

  const head = (side: One, version: MergeSide) => (
    <div
      className={cn('flex min-w-0 items-center gap-2 px-3', side === 'b' && 'border-l border-line')}
    >
      <span className="shrink-0 font-semibold">{version.label}</span>
      <span className="truncate text-dim">{version.about}</span>
      <Button
        variant="ghost"
        size="xs"
        className="ml-auto shrink-0"
        title={t('merge.takeAllHint', { name: version.label })}
        onClick={() => pick(differing, side)}
      >
        {t('merge.takeAll')}
      </Button>
    </div>
  )

  return (
    <>
      <DialogHeader
        className="border-b border-line pt-4 pb-3"
        action={
          <>
            <Button
              variant={result ? 'soft' : 'ghost'}
              size="sm"
              aria-pressed={result}
              title={t('merge.resultHint')}
              onClick={() => setResult(!result)}
            >
              <Eye aria-hidden />
              {t('merge.result')}
            </Button>
            <Button
              variant="icon"
              size="icon-sm"
              title={t('dialog.cancel')}
              aria-label={t('dialog.cancel')}
              onClick={onClose}
            >
              <X aria-hidden />
            </Button>
          </>
        }
      >
        <DialogTitle>{t('merge.title')}</DialogTitle>
        <DialogDescription>{t(byReview ? 'merge.aboutReview' : 'merge.about')}</DialogDescription>
      </DialogHeader>
      {!result && (
        <div className="grid h-9 shrink-0 grid-cols-2 border-b border-line text-xs">
          {head('a', a)}
          {head('b', b)}
        </div>
      )}
      <DialogBody ref={body} className={cn('selectable', face, 'px-0 py-3')}>
        {result
          ? rows.map((row, index) => <ResultRow key={index} row={row} side={sides.get(index)} />)
          : rows.map((row, index) =>
              row.kind === 'same' ? (
                <div key={index} className="grid grid-cols-2 text-dim">
                  <Lines lines={row.lines} />
                  <Lines lines={row.lines} second />
                </div>
              ) : (
                <div
                  key={index}
                  role="radiogroup"
                  aria-label={t('merge.line', { line: said(row.a) || said(row.b) })}
                  className="group grid grid-cols-2"
                >
                  {(['a', 'b'] as const).map((side) => (
                    <Choice
                      key={side}
                      index={index}
                      side={side}
                      lines={row[side]}
                      alone={row.a.length === 0 || row.b.length === 0}
                      picked={sides.get(index)}
                      onPick={(picked, whole) => pickAt(index, picked, whole)}
                      onKeyDown={(event) => onKeyDown(event, index, side)}
                    />
                  ))}
                </div>
              ),
            )}
      </DialogBody>
      <DialogActions
        className="border-t border-line pt-3 pb-3"
        start={
          left.length === 0 ? (
            <span className={cn('text-xs', same === undefined ? 'text-good' : 'text-dim')}>
              {same === undefined ? t('merge.allPicked') : t('merge.same', { name: same.label })}
            </span>
          ) : (
            <>
              <span className="text-xs text-warn">
                {t('merge.left', { count: left.length, total: differing.length })}
              </span>
              {!result && (
                <Button variant="icon" size="sm" onClick={goOn}>
                  <ChevronRight aria-hidden />
                  {t('merge.next')}
                </Button>
              )}
            </>
          )
        }
      >
        <Button variant="icon" onClick={onClose}>
          {t('dialog.cancel')}
        </Button>
        <Button
          variant="primary"
          disabled={left.length > 0 || same !== undefined || save.isPending}
          title={left.length > 0 ? t('merge.saveWaits') : undefined}
          onClick={() => save.mutate()}
        >
          {t('merge.save', { name: next })}
        </Button>
      </DialogActions>
    </>
  )
}

const said = (lines: readonly string[]) => lines.find((line) => line.trim() !== '')?.trim() ?? ''

/** Lines the two versions share, or one side of what they do not. */
function Lines({ lines, second = false }: { lines: readonly string[]; second?: boolean }) {
  return (
    <div className={cn('min-w-0 pr-3 pl-12', second && 'border-l border-line')}>
      {lines.map((line, index) => (
        <LineText key={index} line={line} />
      ))}
    </div>
  )
}

function LineText({ line }: { line: string }) {
  return (
    <div
      className={cn(
        'min-h-[1lh] whitespace-pre-wrap [overflow-wrap:anywhere]',
        sectionLines(line).length > 0 && 'text-accent-2',
      )}
    >
      {line}
    </div>
  )
}

/** One side of a line the versions say differently. */
function Choice({
  index,
  side,
  lines,
  alone,
  picked,
  onPick,
  onKeyDown,
}: {
  index: number
  side: One
  lines: readonly string[]
  /** Whether only one of the two has a line here. */
  alone: boolean
  picked: Side | undefined
  onPick: (side: Side, whole: boolean) => void
  onKeyDown: (event: KeyboardEvent) => void
}) {
  const { t } = useTranslation()
  const on = picked === side || picked === 'both'
  const empty = lines.length === 0
  // Beside a line already picked, the way to keep both.
  const other = picked !== undefined && picked !== 'both' && !on && !alone
  return (
    <div
      className={cn(
        'relative min-w-0 cursor-pointer pr-3 pl-12',
        side === 'b' && 'border-l border-line',
        picked === undefined ? 'bg-warn-soft' : on ? 'bg-accent-soft' : 'text-dim',
      )}
      onClick={(event) => {
        // The end of a drag that selected some of the line is not a pick.
        if (document.getSelection()?.isCollapsed === false && !event.shiftKey) return
        onPick(side, event.shiftKey)
      }}
    >
      <Button
        variant="icon"
        size="icon-xs"
        role="radio"
        aria-checked={on}
        aria-label={empty ? t('merge.nothing') : said(lines)}
        title={t('merge.pickHint')}
        data-choice={`${String(index)}-${side}`}
        className={cn(
          'absolute top-0.5 left-3 rounded-full border',
          on ? 'border-accent bg-accent text-on-accent' : 'border-line-2',
        )}
        onClick={(event) => {
          event.stopPropagation()
          onPick(side, event.shiftKey)
        }}
        onKeyDown={onKeyDown}
      >
        {on && <Check aria-hidden />}
      </Button>
      {empty ? (
        <div className="text-faint">{t('merge.nothing')}</div>
      ) : (
        lines.map((line, at) => <LineText key={at} line={line} />)
      )}
      {other && (
        <Button
          variant="ghost"
          size="xs"
          className="absolute top-0.5 right-2 bg-raise opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 focus-visible:opacity-100"
          title={t('merge.bothHint')}
          onClick={(event) => {
            event.stopPropagation()
            onPick('both', event.shiftKey)
          }}
        >
          {t('merge.both')}
        </Button>
      )}
    </div>
  )
}

/** A line of what the choices make. One nobody chose for reads as the first
 *  version, and says so. */
function ResultRow({ row, side }: { row: MergeRow; side: Side | undefined }) {
  return (
    <div
      className={cn(
        'px-12',
        row.kind === 'differ' && (side === undefined ? 'bg-warn-soft' : 'bg-accent-soft'),
      )}
    >
      {taken(row, side).map((line, at) => (
        <LineText key={at} line={line} />
      ))}
    </div>
  )
}
