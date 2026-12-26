import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Plus, Undo2, X } from 'lucide-react'
import { moveTo } from '@/lib/collections'
import { asBase, goneFrom, standingOf, wasInBase, withBack, type Was } from '@/lib/profileBase'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { ReorderGrip, ReorderIndicator, useReorder } from '@/components/ui/reorderable-list'
import { useBaseList, useFooting } from '@/features/settings/standing'

interface Keyed {
  key: string
}

/** A key as the profile takes one: lower case, a letter first, then letters,
 *  digits, dashes and underscores. */
const KEY_SHAPE = /^[a-z][a-z0-9_-]*$/

interface KeyedListProps<T extends Keyed> {
  label: string
  /** The way to the list in the profile - `work_kinds/song/axes` - for its
   *  rows to say where each stands against the base (v1.40). Absent for a
   *  list inside a row: the row says it for the whole of itself. */
  at?: string
  /** What the list is for, under it. */
  help?: ReactNode
  entries: T[]
  onChange: (entries: T[]) => void
  /** What a row holds beside its key: the word, and whatever else the entry
   *  says. `set` merges changes into the entry. */
  children: (entry: T, set: (changes: Partial<T>) => void, index: number) => ReactNode
  /** What is drawn under a row, across its width: the answers of a choice,
   *  the marks of a rubric. */
  below?: (entry: T, set: (changes: Partial<T>) => void, index: number) => ReactNode
  /** A new entry under a key. Absent, the list is not added to. */
  make?: (key: string) => T
  /** What the button that adds says. */
  addLabel?: string
  /** Whether rows can be taken out. */
  removable?: boolean
  /** Whether rows can be moved. Not where the order is not the profile's to
   *  say - the stops of the dial stand by their place on it - and a grip
   *  there moved a row that the next reading put back (v0.166). */
  movable?: boolean
  /** What the cross of a row says, by the row's key. */
  removeLabel?: (key: string) => string
  /** Keys taken elsewhere, which a new entry may not repeat. */
  taken?: readonly string[]
  /** What is wrong with a row, by its key, said under it. */
  problems?: (key: string) => readonly string[]
  /** Rows as cards with a border, for entries with several lines of fields. */
  boxed?: boolean
}

/**
 * A list of the profile's entries that name themselves - kinds, axes, tiers,
 * statuses, roles, fields - edited whole (v0.112): each row dragged to its
 * place or moved with Alt and an arrow, taken out, and a new one added under
 * a key.
 *
 * The key is typed once and then stands: scores, versions, releases and works
 * are stored under these keys, and a key renamed here would orphan what was
 * written under it. What a row means beyond its key is the caller's to draw.
 */
export function KeyedList<T extends Keyed>({
  label,
  at,
  help,
  entries,
  onChange,
  children,
  below,
  make,
  addLabel,
  removable = true,
  movable: canMove = true,
  removeLabel,
  taken = [],
  problems,
  boxed = false,
}: KeyedListProps<T>) {
  const { t } = useTranslation()
  const [newKey, setNewKey] = useState('')

  const { onlyOwn } = useFooting()
  const base = useBaseList<T>(at)
  const narrowed = onlyOwn && base !== null
  const inBase = (key: string) => base?.find((entry) => entry.key === key)
  const standing = (entry: T) =>
    base === null || at === undefined ? null : standingOf(at, entry, inBase(entry.key))
  const gone = base === null || !removable ? [] : goneFrom(base, entries)
  // A place among rows that are not shown is no place to drop one at.
  const movable = canMove && !narrowed

  const order = entries.map((entry) => entry.key)
  const reorder = useReorder<string>({
    order,
    onMove: (key, to) => {
      const next = moveTo(order, key, to)
      onChange(next.flatMap((moved) => entries.filter((entry) => entry.key === moved)))
    },
  })

  const set = (index: number) => (changes: Partial<T>) => {
    onChange(entries.map((entry, i) => (i === index ? { ...entry, ...changes } : entry)))
  }

  const key = newKey.trim().toLowerCase()
  const keyTaken = order.includes(key) || taken.includes(key)
  const keyValid = KEY_SHAPE.test(key) && !keyTaken

  const add = () => {
    if (make === undefined || !keyValid) return
    onChange([...entries, make(key)])
    setNewKey('')
  }

  if (narrowed && gone.length === 0 && entries.every((entry) => standing(entry) === 'base')) {
    return null
  }

  return (
    <FieldGroup label={label} help={narrowed ? undefined : help}>
      <ul
        {...reorder.listProps}
        className={cn('relative flex flex-col', boxed ? 'gap-3' : 'gap-1.5')}
      >
        {entries.map((entry, index) => {
          const wrong = problems?.(entry.key) ?? []
          const stands = standing(entry)
          const was = stands === 'own' ? inBase(entry.key) : undefined
          if (narrowed && stands === 'base') return null
          return (
            <li
              key={entry.key}
              {...(movable ? reorder.rowProps(entry.key) : {})}
              title={movable ? t('editor.moveHint') : undefined}
              className={cn(
                'flex flex-col gap-1.5',
                boxed && 'rounded-xl border border-line p-3',
                reorder.dragging === entry.key && 'opacity-50',
              )}
            >
              <div className="flex items-center gap-2">
                {movable && (
                  <ReorderGrip
                    {...reorder.gripProps(entry.key)}
                    title={t('editor.move', { key: entry.key })}
                  />
                )}
                <span className="flex w-28 shrink-0 flex-col">
                  <code className="truncate font-mono text-xs text-dim" title={entry.key}>
                    {entry.key}
                  </code>
                  {stands !== null && (
                    <span
                      className={cn(
                        'truncate text-xs',
                        stands === 'base' ? 'text-faint' : 'font-medium text-accent',
                      )}
                    >
                      {t(`editor.base.${stands}`)}
                    </span>
                  )}
                </span>
                {children(entry, set(index), index)}
                {removable && (
                  <Button
                    variant="danger"
                    size="icon-sm"
                    title={removeLabel?.(entry.key) ?? t('editor.remove', { key: entry.key })}
                    aria-label={removeLabel?.(entry.key) ?? t('editor.remove', { key: entry.key })}
                    onClick={() => onChange(entries.filter((_, i) => i !== index))}
                  >
                    <X aria-hidden className="size-3.5" />
                  </Button>
                )}
              </div>
              {at !== undefined && was !== undefined && (
                <p className="flex items-center gap-2 pl-6 text-xs text-dim">
                  <SaidInBase was={wasInBase(at, entry, was)} />
                  <Button
                    size="sm"
                    variant="ghost"
                    aria-label={t('editor.base.backOf', { key: entry.key })}
                    onClick={() =>
                      onChange(entries.map((one, i) => (i === index ? asBase(at, one, was) : one)))
                    }
                  >
                    <Undo2 aria-hidden />
                    {t('editor.base.back')}
                  </Button>
                </p>
              )}
              {below?.(entry, set(index), index)}
              {wrong.map((problem) => (
                <p key={problem} role="alert" className="text-xs text-bad">
                  {problem}
                </p>
              ))}
            </li>
          )
        })}
        <ReorderIndicator offset={reorder.slotOffset} />
      </ul>
      {base !== null && gone.length > 0 && (
        <ul
          className="flex flex-col gap-1.5"
          aria-label={t('editor.base.goneFrom', { list: label })}
        >
          {gone.map((entry) => (
            <li key={entry.key} className="flex items-center gap-2 text-xs text-dim">
              {movable && <span aria-hidden className="w-4 shrink-0" />}
              <span className="flex w-28 shrink-0 flex-col">
                <code className="truncate font-mono line-through">{entry.key}</code>
                <span className="truncate font-medium text-accent">{t('editor.base.gone')}</span>
              </span>
              <span className="min-w-0 flex-1 truncate">{nameOf(entry)}</span>
              <Button
                size="sm"
                variant="ghost"
                aria-label={t('editor.base.returnOf', { key: entry.key })}
                onClick={() => onChange(withBack(entries, base, entry.key))}
              >
                <Undo2 aria-hidden />
                {t('editor.base.return')}
              </Button>
            </li>
          ))}
        </ul>
      )}
      {make !== undefined && !narrowed && (
        <form
          className="flex items-center gap-2"
          onSubmit={(event) => {
            event.preventDefault()
            // A list inside a form of its own: the key box must not submit
            // a dialog the editor may one day stand in.
            event.stopPropagation()
            add()
          }}
        >
          <Input
            className="w-48 font-mono text-xs"
            value={newKey}
            placeholder={t('editor.keyPlaceholder')}
            aria-label={t('editor.keyOf', { list: label })}
            onChange={(event) => setNewKey(event.target.value)}
          />
          <Button size="sm" type="submit" disabled={!keyValid}>
            <Plus aria-hidden />
            {addLabel ?? t('editor.add')}
          </Button>
          {key !== '' && !keyValid && (
            <span className="text-xs text-bad">
              {t(keyTaken ? 'editor.keyTaken' : 'editor.keyShape')}
            </span>
          )}
        </form>
      )}
    </FieldGroup>
  )
}

/** The word of an entry, for a list of any kind of them. */
function nameOf(entry: Keyed): string {
  const { label } = entry as { label?: Parameters<typeof sayLabel>[0] }
  return label === undefined ? '' : sayLabel(label)
}

/** What the base says where the row differs: its word, its number, and how
 *  much else there is. */
function SaidInBase({ was }: { was: Was }) {
  const { t } = useTranslation()
  const said = [
    was.label === undefined ? null : sayLabel(was.label),
    was.weight === undefined ? null : t('editor.base.weight', { weight: was.weight }),
    was.min === undefined ? null : t('editor.base.min', { min: was.min }),
  ].filter((one) => one !== null)
  const others = was.others === 0 ? null : t('editor.base.others', { count: was.others })
  if (said.length === 0) return <span>{others}</span>
  return (
    <span className="min-w-0 truncate">
      {t('editor.base.was', { what: said.join(' · ') })}
      {others !== null && ` · ${others}`}
    </span>
  )
}
