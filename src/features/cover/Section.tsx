import { createContext, useContext, useEffect, useRef, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronDown, ChevronRight } from 'lucide-react'
import { useFolded, useOneOpen } from '@/lib/folded'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import { Input } from '@/components/ui/input'
import { useFieldDraft } from '@/components/ui/field-draft'

/** The one section open in the column around, and the switch. */
const OneOpen = createContext<[string | null, (id: string | null) => void] | null>(null)

/**
 * A column whose sections open one at a time (v0.234): a closed one is a line
 * that says what is chosen in it, so the whole column reads without a scroll.
 */
export function OneOpenSection({
  group,
  first,
  children,
}: {
  /** What the open section is remembered under. */
  group: string
  /** The section open until another is. */
  first: string
  children: ReactNode
}) {
  return <OneOpen value={useOneOpen(group, first)}>{children}</OneOpen>
}

/**
 * A block of a constructor's column, the mockup's `csec`: a title, a hint
 * and the block's own buttons across the top, a line under it.
 *
 * With an `id` it folds (v0.135, FR-07 7.3): the title is a switch, and a
 * folded section shows only its `summary` - what is chosen in it, in one
 * line - so a long column reads at a glance. Which sections are folded is
 * remembered for the whole application (`useFolded`), and in a column that
 * opens one at a time (`OneOpenSection`) which one is open.
 */
export function Section({
  id,
  title,
  hint,
  summary,
  actions,
  children,
}: {
  id?: string
  title: string
  hint?: string
  /** What is chosen, in one line: shown while the section is folded. */
  summary?: string
  actions?: ReactNode
  children: ReactNode
}) {
  const { t } = useTranslation()
  const [folded, setFolded] = useFolded(id ?? '')
  const oneOpen = useContext(OneOpen)
  const foldable = id !== undefined
  const shut = foldable && (oneOpen === null ? folded : oneOpen[0] !== id)
  const toggle = () => {
    if (oneOpen === null) setFolded(!shut)
    else oneOpen[1](shut ? (id ?? null) : null)
  }

  // Opening one closes the one above it, and the column moves up under the
  // pointer: the section just opened is brought into view, its head first.
  const box = useRef<HTMLElement>(null)
  const was = useRef(shut)
  useEffect(() => {
    if (was.current && !shut && oneOpen !== null) {
      box.current?.scrollIntoView({ block: 'nearest' })
      box.current?.querySelector('header')?.scrollIntoView({ block: 'nearest' })
    }
    was.current = shut
  }, [shut, oneOpen])

  if (shut && oneOpen !== null) {
    return (
      <section aria-label={title} className="border-b border-line last:border-b-0">
        <Button
          variant="icon"
          size="sm"
          aria-expanded={false}
          title={t('cover.unfold')}
          onClick={toggle}
          className="-mx-1 w-[calc(100%+0.5rem)] justify-start gap-1 px-1 text-sm"
        >
          <ChevronRight aria-hidden />
          <span className="shrink-0 font-semibold text-text">{title}</span>
          <span
            className={cn(
              'min-w-0 flex-1 truncate text-right text-xs font-normal',
              summary === undefined || summary === '' ? 'text-faint' : 'text-dim',
            )}
          >
            {summary === undefined || summary === '' ? '—' : summary}
          </span>
        </Button>
      </section>
    )
  }
  return (
    <section
      ref={box}
      aria-label={title}
      className="flex flex-col gap-2.5 border-b border-line py-3 last:border-b-0"
    >
      <header className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
        {foldable ? (
          <Button
            variant="icon"
            size="xs"
            aria-expanded={!shut}
            title={shut ? t('cover.unfold') : t('cover.fold')}
            onClick={toggle}
            className="-ml-1 gap-1 px-1 text-sm font-semibold text-text"
          >
            {shut ? <ChevronRight aria-hidden /> : <ChevronDown aria-hidden />}
            {title}
          </Button>
        ) : (
          <b className="text-sm font-semibold">{title}</b>
        )}
        {shut ? (
          summary !== undefined &&
          summary !== '' && (
            <span className="min-w-0 flex-1 truncate text-right text-xs text-dim">{summary}</span>
          )
        ) : (
          <>
            {hint !== undefined && <span className="text-2xs text-faint">{hint}</span>}
            {actions !== undefined && (
              <span className="ml-auto flex items-center gap-1.5">{actions}</span>
            )}
          </>
        )}
      </header>
      {!shut && children}
    </section>
  )
}

/**
 * Text of a picture's concept, held while it is typed and saved when the
 * field is left - and only when it changed, so tabbing through writes
 * nothing. A save per keystroke would write half-words and redraw the box
 * under the cursor. The box is as tall as its text: the column scrolls, and
 * a box that scrolls inside it takes the wheel away from it (v0.234).
 */
export function DraftText({
  label,
  value,
  rows,
  placeholder,
  mono,
  single,
  disabled,
  onCommit,
}: {
  label: string
  value: string
  rows?: number
  placeholder?: string
  /** The generator's words, set in the monospace a prompt is read in. */
  mono?: boolean
  /** One line: an Input rather than a box. */
  single?: boolean
  disabled?: boolean
  onCommit: (text: string) => void
}) {
  const draft = useFieldDraft(value, (text) => onCommit(text), { multiline: !single })
  if (single) {
    return <Input aria-label={label} placeholder={placeholder} disabled={disabled} {...draft} />
  }
  return (
    <Textarea
      aria-label={label}
      placeholder={placeholder}
      rows={rows ?? 2}
      autoResize
      disabled={disabled}
      className={mono === true ? 'font-mono text-xs leading-relaxed' : undefined}
      {...draft}
    />
  )
}
