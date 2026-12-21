import { useCallback, useRef, useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowUpRight, Link2, Pencil, Sprout, Trash2, X } from 'lucide-react'
import { createNote, deleteNote, updateNote } from '@/lib/api/notes'
import type { Note, NotePatch, NoteState } from '@/lib/api/types'
import { toggleTask } from '@/lib/checklist'
import { isBlankNote, isMaterial, newNoteOf, NOTE_STATES } from '@/lib/notes'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useDraftRow } from '@/lib/useDraftRow'
import { announceDeleted } from '@/lib/trash'
import { plainNoteKindsOf } from '@/lib/canon'
import { labelOf, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'
import { Markdown } from '@/components/Markdown'
import { TextScroll } from '@/components/TextScroll'
import { Select } from '@/components/AppSelect'
import { SaveState, type SaveStatus } from '@/components/ui/save-state'
import { PickWorkDialog } from '@/components/PickWorkDialog'
import { LibraryFields } from '@/features/notes/LibraryFields'
import { NoteBodyEditor } from '@/features/notes/NoteBodyEditor'
import { NoteTagAdder } from '@/features/notes/NoteTagAdder'
import { PromoteNoteDialog } from '@/features/notes/PromoteNoteDialog'
import { useNoteBody } from '@/features/notes/useNoteBody'
import { useKeptScroll } from '@/lib/trail'
import { useFollowedDraft } from '@/lib/useFollowedDraft'

interface Props {
  /** The note, or one nobody has written yet (`blankNote`). */
  note: Note
  /** Every tag in use, for completing the next one. */
  tags: string[]
  /** Open straight into the editor — a note just made has nothing to read. */
  startEditing: boolean
  /** Narrow the list to a tag, from a click on one. */
  onTag: (tag: string) => void
  /** A note nobody had written has its first words, and is in the database. */
  onMade: (note: Note) => void
  /** The note left: deleted, or promoted to a work. */
  onGone: () => void
}

/**
 * One note, open: its title and kind along the top with what can be done to
 * it, the body in the middle, the tags along the bottom.
 *
 * The body reads as rendered markdown — links resolve, checklists tick — and
 * turns into its text on "Edit". Reading is the default because a note is
 * opened far more often to be read, or to tick a box, than to be rewritten.
 *
 * A new note opens here before it exists (v0.233): the first words make it,
 * and an editor left empty leaves nothing behind.
 */
export function NoteDetail({ note: given, tags, startEditing, onTag, onMade, onGone }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const client = useQueryClient()
  const { config } = useProfile()
  // What was picked on a page still empty - its kind, a tag - kept here until
  // there is a note to keep it in. The ref is for the writes, which outlive
  // the render they began on.
  const [held, setHeld] = useState(given)
  const blank = useRef(given)
  const note = given.id === '' ? held : given
  const row = useDraftRow<Note, NotePatch>({
    id: given.id,
    create: () => createNote(newNoteOf(blank.current)),
    update: updateNote,
    onMade,
  })
  const write = async (change: NotePatch) => {
    if (!row.exists()) {
      blank.current = { ...blank.current, ...change } as Note
      setHeld(blank.current)
      if (isBlankNote(blank.current)) return blank.current
    }
    return row.write(change)
  }
  // A plain note stays a plain note here: a card's kinds belong to the canon.
  const kinds = plainNoteKindsOf(config)
  // An idea or a phrase is spent by works, not moved into them (ADR 0045):
  // going to a work marks it used, and it says where it stands.
  const material = isMaterial(config, note.kind)
  // An entry of the library is a work of culture, one for the whole
  // workspace (ADR 0066): the boards link to it, it is attached to none and
  // grows into no work.
  const library = config.note_kinds.find((kind) => kind.key === note.kind && kind.library === true)
  // A long document is read rather than edited until asked (v0.145).
  const document = config.note_kinds.some(
    (kind) => kind.key === note.kind && kind.document === true,
  )

  const [title, setTitle] = useFollowedDraft(note.title ?? '')
  // How far down the note was read, for the way back and the rail (v0.197).
  const kept = useKeptScroll('notes.note')
  const [editing, setEditing] = useState(startEditing)
  const [promoting, setPromoting] = useState(false)
  const [attaching, setAttaching] = useState(false)

  // What a note changes when it is edited: the lists that show it, the tags the
  // rest of the app completes from, and the history line the edit writes.
  const settle = useCallback(() => {
    for (const key of [...refresh.note, keys.journal])
      void client.invalidateQueries({ queryKey: key })
  }, [client])

  const patch = useAppMutation({
    mutationFn: write,
    failure: 'toast.noteSaveFailed',
    refresh: refresh.note,
  })

  const body = useNoteBody(note, settle, t('toast.noteSaveFailed'), (text) => write({ body: text }))
  // Nothing to delete, and nothing to grow a work from.
  const unwritten = given.id === '' && title.trim() === '' && body.text.trim() === ''

  const remove = useAppMutation({
    mutationFn: async () => {
      // Whatever is still pending goes in first, so the trash holds the note
      // as it was last seen and a restore brings back the last word.
      await body.flush()
      return row.exists() ? deleteNote(await row.ensure({})) : null
    },
    failure: 'toast.noteSaveFailed',
    onSuccess: (deletionId) => {
      if (deletionId === null) {
        onGone()
        return
      }
      announceDeleted({
        client,
        deletionId,
        message: t('toast.noteDeleted'),
        refresh: refresh.note,
      })
      onGone()
    },
  })

  const work = useQuery({
    ...queries.work(note.work_id ?? ''),
    enabled: note.work_id !== null,
  })

  const saveTitle = () => {
    const next = title.trim()
    if (next === (note.title ?? '')) return
    patch.mutate({ title: next === '' ? null : next })
  }

  // The kind the note carries stays pickable even when the profile no longer
  // names it: an old value shown rather than silently rewritten.
  const kindOptions = [
    ...kinds.map((one) => ({ value: one.key, label: labelOf(kinds, one.key) })),
    ...(kinds.some((one) => one.key === note.kind) ? [] : [{ value: note.kind, label: note.kind }]),
  ]

  const status: SaveStatus = body.status === 'saving' || patch.isPending ? 'saving' : body.status

  return (
    <section className="flex min-h-0 flex-1 flex-col overflow-hidden ring-in rounded-lg border border-line bg-raise">
      <header className="flex shrink-0 flex-wrap items-center gap-2 border-b border-line px-3 py-2">
        <Input
          value={title}
          onChange={(event) => setTitle(event.target.value)}
          onBlur={saveTitle}
          onKeyDown={(event) => {
            if (event.key === 'Enter') event.currentTarget.blur()
          }}
          placeholder={t('notes.titlePlaceholder')}
          aria-label={t('notes.titleLabel')}
          className="min-w-40 flex-1 border-transparent bg-transparent px-1.5 text-sm font-semibold hover:border-line focus:border-line"
        />
        <SaveState savingLabel={t('save.saving')} savedLabel={t('save.saved')} status={status} />
        {material && (
          <Select
            value={note.state}
            onChange={(next) => {
              if (next !== '' && next !== note.state) patch.mutate({ state: next as NoteState })
            }}
            options={NOTE_STATES.map((one) => ({ value: one, label: t(`notes.state.${one}`) }))}
            aria-label={t('notes.stateLabel')}
            className="w-36"
          />
        )}
        {kindOptions.length > 1 && (
          <Select
            value={note.kind}
            onChange={(next) => {
              if (next !== '' && next !== note.kind) patch.mutate({ kind: next })
            }}
            options={kindOptions}
            aria-label={t('notes.kind')}
            className="w-36"
          />
        )}
        {library === undefined && (
          <Button
            size="sm"
            disabled={unwritten}
            onClick={() => {
              void body.flush().then(() => setPromoting(true))
            }}
            title={t('notes.promoteHint')}
          >
            <Sprout aria-hidden />
            {t('notes.promote')}
          </Button>
        )}
        <Button
          size="icon-sm"
          variant="danger"
          title={t('notes.delete')}
          aria-label={t('notes.delete')}
          disabled={remove.isPending}
          onClick={() => remove.mutate()}
        >
          <Trash2 aria-hidden />
        </Button>
      </header>

      {/* What the note is about, when it is about a work: one click to the
          card, one to let go. Attaching is how a seed written on its own
          joins the song it turned out to be for (ADR 0064). */}
      {library !== undefined && (
        <LibraryFields note={note} library={library} onPatch={(change) => patch.mutate(change)} />
      )}
      <div className="flex shrink-0 items-center gap-1.5 border-b border-line px-3 py-1.5 text-xs text-dim">
        <Link2 aria-hidden className="size-3.5 text-faint" />
        {library !== undefined ? (
          <span>{t('library.linkedFromBoards')}</span>
        ) : note.work_id === null ? (
          <Button variant="link" onClick={() => setAttaching(true)}>
            {t('notes.attach')}
          </Button>
        ) : (
          <>
            <Button
              variant="link"
              className="min-w-0"
              onClick={() => void navigate(`/works/${note.work_id ?? ''}`)}
            >
              <span className="truncate">{work.data?.title ?? '…'}</span>
              <ArrowUpRight aria-hidden />
            </Button>
            <Button
              size="icon-xs"
              variant="icon"
              title={t('notes.detach')}
              aria-label={t('notes.detach')}
              // Let go of the work, and nothing else: where a note stands is
              // its own word, said apart.
              onClick={() => patch.mutate({ work_id: null })}
            >
              <X aria-hidden />
            </Button>
          </>
        )}
        <Button
          size="xs"
          variant="ghost"
          className="ml-auto"
          aria-pressed={editing}
          onClick={() => {
            if (editing) void body.flush()
            setEditing(!editing)
          }}
        >
          <Pencil aria-hidden />
          {editing ? t('notes.done') : t('notes.edit')}
        </Button>
      </div>

      {/* The line's overlay bar, as every other part of a frame scrolls. The
          box being typed into takes the whole column and scrolls itself
          past it; the note read is a page that scrolls here. */}
      <TextScroll label={t('notes.bodyLabel')} viewportRef={kept}>
        {editing ? (
          // A picture pasted or dropped goes into the text (v0.93).
          <NoteBodyEditor
            noteId={() => row.ensure({})}
            autoFocus
            value={body.text}
            onText={(text) => body.setText(text)}
            onKeyDown={(event) => {
              // Escape leaves the text the way it leaves any editor here.
              if (event.key === 'Escape') {
                void body.flush()
                setEditing(false)
              }
            }}
            placeholder={t('notes.bodyPlaceholder')}
            aria-label={t('notes.bodyLabel')}
            className="w-full resize-none rounded-none border-0 bg-transparent px-5 py-4 font-mono text-sm leading-relaxed focus-visible:ring-0"
          />
        ) : body.text.trim() === '' ? (
          // An empty note offers the editor in the words its placeholder
          // uses, so the way in reads the same as the box it opens.
          <div className="px-5 py-4 text-sm">
            <Button
              variant="link"
              className="text-left whitespace-normal"
              onClick={() => setEditing(true)}
            >
              {t('notes.bodyPlaceholder')}
            </Button>
          </div>
        ) : document ? (
          <DocumentReader text={body.text} onEdit={() => setEditing(true)} />
        ) : (
          <div className="px-5 py-4" onDoubleClick={() => setEditing(true)}>
            <Markdown
              body={body.text}
              className="text-sm"
              onToggleTask={(index) => body.setText(toggleTask(body.text, index), true)}
            />
          </div>
        )}
      </TextScroll>

      <footer className="flex shrink-0 flex-wrap items-center gap-1.5 border-t border-line px-3 py-2">
        {/* A tag is two actions side by side, not one inside the other: its
            word narrows the list to it, its cross takes it off the note. */}
        {note.tags.map((tag) => (
          <Chip
            key={tag}
            onRemove={() => patch.mutate({ tags: note.tags.filter((have) => have !== tag) })}
            removeLabel={t('notes.removeTag', { tag })}
          >
            <Button
              variant="link"
              title={t('notes.filterByTag', { tag })}
              onClick={() => onTag(tag)}
            >
              {tag}
            </Button>
          </Chip>
        ))}
        <NoteTagAdder
          have={note.tags}
          known={tags}
          onAdd={(tag) => {
            if (!note.tags.some((have) => have.toLowerCase() === tag.toLowerCase())) {
              patch.mutate({ tags: [...note.tags, tag] })
            }
          }}
        />
      </footer>

      <PromoteNoteDialog
        open={promoting}
        onOpenChange={setPromoting}
        note={{ ...note, body: body.text }}
        onPromoted={(workId) => void navigate(`/works/${workId}`)}
      />
      <PickWorkDialog
        open={attaching}
        onOpenChange={setAttaching}
        title={t('notes.attachTitle')}
        // Attached for the work, not yet spent by it.
        onPick={(picked) => patch.mutate({ work_id: picked.work_id })}
      />
    </section>
  )
}

/**
 * A long document as it is read (v0.145, FR-09 9.1): its headings as an
 * outline beside it, each a press to its place, and the text set for reading -
 * a measure a line can be followed along, a size a page is read at.
 */
function DocumentReader({ text, onEdit }: { text: string; onEdit: () => void }) {
  const { t } = useTranslation()
  const page = useRef<HTMLDivElement>(null)
  const outline = outlineOf(text)
  return (
    <div className="flex gap-6 px-5 py-4">
      {outline.length > 1 && (
        <nav aria-label={t('notes.outline')} className="sticky top-0 w-48 shrink-0 self-start">
          <b className="text-2xs tracking-caption text-faint uppercase">{t('notes.outline')}</b>
          <ul className="mt-1 flex flex-col gap-0.5 text-xs">
            {outline.map((heading, index) => (
              <li
                key={`${String(index)}-${heading.text}`}
                style={{ paddingLeft: (heading.level - 1) * 10 }}
              >
                <Button
                  variant="link"
                  className="text-left text-xs whitespace-normal"
                  onClick={() => {
                    const headings = page.current?.querySelectorAll('h1, h2, h3')
                    headings?.[index]?.scrollIntoView({ block: 'start', behavior: 'smooth' })
                  }}
                >
                  {heading.text}
                </Button>
              </li>
            ))}
          </ul>
        </nav>
      )}
      <div ref={page} className="max-w-prose min-w-0 flex-1" onDoubleClick={onEdit}>
        <Markdown body={text} className="text-base leading-relaxed" />
      </div>
    </div>
  )
}

/** The headings of a markdown text, first to third level, outside code. */
export function outlineOf(text: string): { level: number; text: string }[] {
  const out: { level: number; text: string }[] = []
  let fenced = false
  for (const line of text.split('\n')) {
    if (line.trimStart().startsWith('```')) {
      fenced = !fenced
      continue
    }
    if (fenced) continue
    const found = /^(#{1,3})\s+(.+?)\s*#*\s*$/.exec(line)
    if (found?.[1] !== undefined && found[2] !== undefined) {
      out.push({ level: found[1].length, text: found[2] })
    }
  }
  return out
}
