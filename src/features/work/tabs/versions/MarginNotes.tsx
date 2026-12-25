import { useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Check, PenLine, Sparkles, Trash2 } from 'lucide-react'
import { createChat, startRun } from '@/lib/api/assistant'
import { createMarginNote, deleteMarginNote, updateMarginNote } from '@/lib/api/margin'
import type { LineRun, PlacedNote } from '@/lib/api/types'
import { formatDay } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useAssistant } from '@/lib/useAssistant'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import type { LineBox } from '@/features/work/tabs/versions/lineBoxes'

const GAP = 8

/** The version whose margin it is. */
export interface MarginOf {
  workId: string
  versionId: string
  revision: number
  /** What the version is called: its role and its revision. */
  name: string
}

/** The line marks of the notes: a bar at the edge of the text, clear of the one
 *  that marks a changed line. */
export const NOTED_LINE =
  'relative after:absolute after:inset-y-0 after:-left-4.5 after:w-hair after:bg-warn'
/** The same, for the lines a note is being written at. */
export const NOTING_LINE =
  'relative after:absolute after:inset-y-0 after:-left-4.5 after:w-hair after:bg-accent'

/** The notes to draw: those not dealt with, at their lines, and those whose
 *  lines are gone. */
export function openNotes(notes: readonly PlacedNote[]): {
  placed: (PlacedNote & { at: LineRun })[]
  lost: PlacedNote[]
} {
  const open = notes.filter((note) => note.done_at === null)
  return {
    placed: open.filter((note): note is PlacedNote & { at: LineRun } => note.at !== null),
    lost: open.filter((note) => note.at === null),
  }
}

interface Props {
  of: MarginOf
  notes: readonly (PlacedNote & { at: LineRun })[]
  boxes: readonly LineBox[]
  /** The text on screen, whose lines are what a note is handed over with. */
  text: string
  /** The lines a new note is being written at, or null. */
  writing: LineRun | null
  onWritten: () => void
}

/**
 * The notes in the margin of a version (v1.38, ADR 0195): a card level with the
 * lines it is about, below the card before it where the two would meet. One
 * being written stands among them at its own lines.
 */
export function MarginNotes({ of, notes, boxes, text, writing, onWritten }: Props) {
  const { t } = useTranslation()
  const [editing, setEditing] = useState<string | null>(null)
  const cards = [
    ...notes.map((note) => ({ key: note.id, at: note.at, note })),
    ...(writing === null ? [] : [{ key: 'new', at: writing, note: null }]),
  ].sort((a, b) => a.at.from - b.at.from)

  // A card is as tall as its words, so where the next one may begin is known
  // only once it is drawn.
  const column = useRef<HTMLElement>(null)
  const [tops, setTops] = useState<readonly number[]>([])
  const wanted = cards.map((card) => boxes[card.at.from]?.top ?? 0).join(' ')
  useLayoutEffect(() => {
    const box = column.current
    if (box === null) return
    const place = () => {
      const levels = wanted === '' ? [] : wanted.split(' ').map(Number)
      let free = 0
      const next = [...box.children].map((card, index) => {
        const top = Math.max(levels[index] ?? 0, free)
        free = top + (card as HTMLElement).offsetHeight + GAP
        return top
      })
      box.style.minHeight = `${String(free)}px`
      setTops((before) => (before.join() === next.join() ? before : next))
    }
    place()
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(place)
    for (const card of box.children) observer.observe(card)
    return () => observer.disconnect()
  }, [wanted, cards.length, editing])

  return (
    <aside ref={column} aria-label={t('margin.title')} className="relative w-60 shrink-0 @3xl:w-80">
      {cards.map((card, index) => (
        <div key={card.key} className="absolute inset-x-3" style={{ top: tops[index] ?? 0 }}>
          {card.note === null ? (
            <NoteForm of={of} at={card.at} onDone={onWritten} />
          ) : editing === card.key ? (
            <NoteForm of={of} at={card.at} note={card.note} onDone={() => setEditing(null)} />
          ) : (
            <NoteCard
              of={of}
              note={card.note}
              at={card.at}
              text={text}
              onEdit={() => setEditing(card.key)}
            />
          )}
        </div>
      ))}
    </aside>
  )
}

const refreshed = [keys.margin]

function NoteCard({
  of,
  note,
  at,
  text,
  onEdit,
}: {
  of: MarginOf
  note: PlacedNote
  at: LineRun
  text: string
  onEdit: () => void
}) {
  const { t } = useTranslation()
  const assistant = useAssistant()
  const remove = useAppMutation({
    mutationFn: () => deleteMarginNote(note.id),
    failure: 'margin.failed',
    refresh: refreshed,
  })
  // A chat of its own about the work, begun with the lines and what was said
  // of them.
  const hand = useAppMutation({
    mutationFn: async () => {
      const chat = await createChat({ work_id: of.workId, title: t('margin.chat') })
      const lines = text.split('\n').slice(at.from, at.to + 1)
      const quoted = lines.map((line) => `> ${line}`).join('\n')
      await startRun(chat.id, t('margin.ask', { name: of.name, lines: quoted, note: note.body }))
      return chat
    },
    failure: 'margin.failed',
    refresh: [keys.allChats, keys.activeTasks],
    onSuccess: (chat) => assistant.open(chat.id),
  })
  const from = note.revision === of.revision ? '' : t('margin.from', { number: note.revision })

  return (
    <article className="group rounded-lg border border-line-2 bg-raise p-3 text-xs shadow-raise">
      <header className="mb-1 flex items-baseline gap-2 text-faint">
        <span>
          {formatDay(note.created_at)}
          {from !== '' && ` · ${from}`}
        </span>
        {note.changed && (
          <span className="text-warn" title={t('margin.changedHint', { lines: note.quote })}>
            {t('margin.changed')}
          </span>
        )}
        <span className="ml-auto font-mono">
          {t('versions.lines', { count: at.to - at.from + 1 })}
        </span>
      </header>
      <p className="selectable text-sm whitespace-pre-wrap text-text [overflow-wrap:anywhere]">
        {note.body}
      </p>
      <footer className="mt-2 flex items-center gap-1">
        <DoneButton id={note.id} />
        <Button
          variant="icon"
          size="xs"
          title={t('margin.handHint')}
          disabled={hand.isPending}
          onClick={() => hand.mutate()}
        >
          <Sparkles aria-hidden />
          {t('margin.hand')}
        </Button>
        <span className="ml-auto flex items-center gap-1 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100">
          <Button
            variant="icon"
            size="icon-xs"
            title={t('margin.edit')}
            aria-label={t('margin.edit')}
            onClick={onEdit}
          >
            <PenLine aria-hidden />
          </Button>
          <Button
            variant="icon"
            size="icon-xs"
            title={t('margin.delete')}
            aria-label={t('margin.delete')}
            disabled={remove.isPending}
            onClick={() => remove.mutate()}
          >
            <Trash2 aria-hidden />
          </Button>
        </span>
      </footer>
    </article>
  )
}

function DoneButton({ id }: { id: string }) {
  const { t } = useTranslation()
  const settle = useAppMutation({
    mutationFn: () => updateMarginNote(id, { done: true }),
    failure: 'margin.failed',
    refresh: refreshed,
  })
  return (
    <Button
      variant="ghost"
      size="xs"
      title={t('margin.doneHint')}
      disabled={settle.isPending}
      onClick={() => settle.mutate()}
    >
      <Check aria-hidden />
      {t('margin.done')}
    </Button>
  )
}

/** A note being written, or said otherwise. */
function NoteForm({
  of,
  at,
  note,
  onDone,
}: {
  of: MarginOf
  at: LineRun
  note?: PlacedNote
  onDone: () => void
}) {
  const { t } = useTranslation()
  const [body, setBody] = useState(note?.body ?? '')
  const ready = body.trim() !== ''
  const save = useAppMutation({
    mutationFn: () =>
      note === undefined
        ? createMarginNote({ version_id: of.versionId, lines: at, body })
        : updateMarginNote(note.id, { body }),
    failure: 'margin.failed',
    refresh: refreshed,
    onSuccess: onDone,
  })
  const count = at.to - at.from + 1
  const title = t('margin.about', { count })
  const send = () => {
    if (ready && !save.isPending) save.mutate()
  }
  const onKeyDown = (event: KeyboardEvent) => {
    if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
      event.preventDefault()
      send()
    }
    if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      onDone()
    }
  }

  return (
    <div className="flex flex-col gap-2 rounded-lg border border-accent bg-raise p-3 shadow-raise">
      <span className="text-xs text-dim">{title}</span>
      <Textarea
        autoFocus
        rows={3}
        value={body}
        aria-label={title}
        onChange={(event) => setBody(event.target.value)}
        onKeyDown={onKeyDown}
      />
      <div className="flex justify-end gap-1.5">
        <Button variant="icon" size="sm" onClick={onDone}>
          {t('dialog.cancel')}
        </Button>
        <Button
          variant="primary"
          size="sm"
          title="Ctrl+Enter"
          disabled={!ready || save.isPending}
          onClick={send}
        >
          {t('margin.save')}
        </Button>
      </div>
    </div>
  )
}

/**
 * The notes of a pane too narrow for a margin (v1.38): under the text, each by
 * the first of its lines, which leads to them.
 */
export function NotesUnder({
  notes,
  onFind,
}: {
  notes: readonly (PlacedNote & { at: LineRun })[]
  onFind: (line: number) => void
}) {
  const { t } = useTranslation()
  if (notes.length === 0) return null
  return (
    <div
      role="group"
      aria-label={t('margin.title')}
      className="flex max-h-40 shrink-0 flex-col gap-1 overflow-y-auto border-t border-line px-2 py-2 text-xs"
    >
      {notes.map((note) => (
        <div key={note.id} className="flex items-center gap-2">
          <Button
            variant="ghost"
            size="xs"
            className="max-w-2/5 min-w-0 shrink-0 font-mono"
            title={note.quote}
            onClick={() => onFind(note.at.from)}
          >
            <span className="truncate">{note.quote.split('\n')[0]}</span>
          </Button>
          <span className="selectable min-w-0 flex-1 truncate" title={note.body}>
            {note.body}
          </span>
          <DoneButton id={note.id} />
        </div>
      ))}
    </div>
  )
}

/**
 * The notes whose lines are gone from this version: under the text, each with
 * what its lines said, to be dealt with or left for the version that has them.
 */
export function LostNotes({ notes }: { notes: readonly PlacedNote[] }) {
  const { t } = useTranslation()
  if (notes.length === 0) return null
  return (
    <div
      role="group"
      aria-label={t('margin.lost')}
      className="flex max-h-40 shrink-0 flex-col gap-1 overflow-y-auto border-t border-line px-3.5 py-2 text-xs"
    >
      {notes.map((note, index) => (
        <div key={note.id} className="flex items-center gap-2">
          <span className={cn('shrink-0 text-dim', index > 0 && 'invisible')}>
            {t('margin.lost')} · {notes.length}
          </span>
          <s
            className="max-w-1/2 min-w-0 shrink-0 truncate font-mono text-faint"
            title={note.quote}
          >
            {note.quote.split('\n')[0]}
          </s>
          <span className="min-w-0 flex-1 truncate text-dim" title={note.body}>
            {note.body}
          </span>
          <DoneButton id={note.id} />
        </div>
      ))}
    </div>
  )
}
