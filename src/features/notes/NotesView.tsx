import { useSelections } from '@/lib/selections'
import { WikilinkDialog } from '@/features/notes/WikilinkDialog'
import { useMemo, useState } from 'react'
import { useNavigate, useParams, useSearchParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Link2, ListChecks, Pin, Plus } from 'lucide-react'
import type { Note, NoteKind, NoteState } from '@/lib/api/types'
import { progressOf } from '@/lib/checklist'
import { blankNote, isLine, isMaterial, NOTE_STATES, titleOf } from '@/lib/notes'
import { queries } from '@/lib/query/queries'
import { plainNoteKindsOf } from '@/lib/canon'
import { labelOf, say as sayLabel, useProfile } from '@/lib/useProfile'
import { useDebounced } from '@/lib/useDebounced'
import { NEW } from '@/lib/useDraftRow'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { formatDay } from '@/lib/format'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'
import { RowButton } from '@/components/ui/list-row'
import { Select } from '@/components/AppSelect'
import { EmptyState } from '@/components/ui/empty-state'
import { SkeletonList } from '@/components/ui/skeleton'
import { Frame, ListDetail, Pane } from '@/components/ui/frame'
import { Loaded } from '@/components/Loaded'
import { LibraryTable } from '@/features/notes/LibraryTable'
import { LineBank } from '@/features/notes/LineBank'
import { NoteDetail } from '@/features/notes/NoteDetail'
import { TagMenu } from '@/features/notes/TagMenu'
import { useEntryState, useKeptScroll } from '@/lib/trail'

/** Where the kind on show is kept in the address: `/notes?kind=phrase`. */
const KIND = 'kind'

/** The state filter's "every state", beside the four states. */
const ANY_STATE = 'any'

/**
 * The material for works to come, on two shelves (ADR 0064): the phrases - a
 * word, a line, a quote, whatever turns up in a head as one line - and the
 * notes, a thought from a seed to a written page. A chip each, one kind on
 * show at a time.
 *
 * Until v0.76 a note could be written only from a work's card and read only
 * there, which is why the notes that were not about a work had nowhere to
 * live, and why editing one was impossible anywhere: `update_note` had no
 * caller. This is their home; the card's tab stays as the view from one work.
 *
 * Until v0.98 there were four chips - notes, ideas, phrases and a bank of
 * words - and an idea differed from a note by one flag, a word from a phrase
 * by being a row of another table. A person could not tell them apart, so
 * they are two.
 *
 * The kind on show and the open note are part of the address, so the back
 * button walks between them and a proposal or a search hit can land on one
 * directly. A kind of one line - a phrase - is a row each, with its shelves
 * (ADR 0045); a kind that is material is read by its state, fresh first.
 */
export function NotesView() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { config } = useProfile()
  const { noteId } = useParams()
  const [params] = useSearchParams()
  // A card of the canon is a note too, but it lives on the Canon screen
  // (ADR 0043): this list is the plain notes, and so are its kinds.
  const kinds = plainNoteKindsOf(config)
  // Every note of the profile: the chips' counts, and the kind of a note the
  // address opens without naming one.
  const everything = useQuery(queries.notesMatching({ canon: false }))
  const asked =
    params.get(KIND) ?? (everything.data ?? []).find((note) => note.id === noteId)?.kind ?? null
  // The kind on show: the one the address names, or the craft's first.
  const kind = kinds.find((one) => one.key === asked)?.key ?? kinds[0]?.key
  const setKind = (next: string) => {
    void navigate(`/notes?${new URLSearchParams({ [KIND]: next }).toString()}`)
  }

  // The filters belong to the entry of the history (v0.194): back from a
  // work a note led to, the list is filtered as it was left.
  const [state, setState] = useEntryState<NoteState | typeof ANY_STATE>('notes.state', 'fresh')
  const [tag, setTag] = useEntryState('notes.tag', '')
  const [text, setText] = useEntryState('notes.text', '')
  const [medium, setMedium] = useEntryState('notes.medium', '')
  const kept = useKeptScroll('notes')
  // The list is a query; typing into it unthrottled would refetch per letter.
  const query = useDebounced(text.trim(), 200)
  // The page a new note is written on, counted so that a second one starts
  // empty, and the note the first words on it made: the page goes on being
  // the same page when the note gets an address of its own.
  const [page, setPage] = useState(0)
  const [made, setMade] = useState<Note | null>(null)
  const [converting, setConverting] = useState(false)
  // The pinned selections of the side panel (v0.145, FR-09 9.1).
  const { selections, pin, unpin } = useSelections()

  const material = isMaterial(config, kind)
  const line = isLine(config, kind)
  const filter = {
    kind,
    tag: tag === '' ? undefined : tag,
    search: query === '' ? undefined : query,
    canon: false,
    state: material && state !== ANY_STATE ? state : undefined,
  }
  const notes = useQuery({ ...queries.notesMatching(filter), enabled: !line })
  // Every tag in use, most used first: the filter's choices, and what the
  // tag field of the open note completes from.
  const tags = useQuery(queries.tags())
  const counts = useMemo(() => {
    const map = new Map<string, number>()
    for (const note of everything.data ?? []) map.set(note.kind, (map.get(note.kind) ?? 0) + 1)
    return map
  }, [everything.data])

  const open = (id: string | null, replace = false) => {
    const search = kind === undefined ? '' : `?${KIND}=${encodeURIComponent(kind)}`
    void navigate(id === null ? `/notes${search}` : `/notes/${id}${search}`, { replace })
  }

  const add = () => {
    setPage(page + 1)
    setMade(null)
    open(NEW)
  }

  // The library is read by who made a thing and in what (v1.36): a table of
  // its own until an entry is opened, narrowed by the medium.
  const library = kinds.find((one) => one.key === kind && one.library === true)
  const rows = (notes.data ?? []).filter(
    (note) => library === undefined || medium === '' || note.medium === medium,
  )
  // A long list is drawn a step at a time (v0.167), as the catalogue is: a
  // space with thousands of rows laid every one of them out before the first
  // could be read. The rest come as the list is scrolled toward them.
  const { shown, sentinel } = useGrowingWindow(rows.length, 'notes')
  const justMade = made !== null && made.id === noteId ? made : undefined
  const selected: Note | undefined =
    noteId === NEW
      ? // In the kind being looked at, so it does not vanish from the list it
        // was made in.
        blankNote(kind ?? '', tag === '' ? [] : [tag])
      : (rows.find((note) => note.id === noteId) ??
        (everything.data ?? []).find((note) => note.id === noteId) ??
        // Made a moment ago, and the lists have yet to hear of it.
        justMade)
  const writing = noteId === NEW || justMade !== undefined
  const total = kind === undefined ? 0 : (counts.get(kind) ?? 0)
  const filtered =
    tag !== '' ||
    query !== '' ||
    (material && state !== ANY_STATE) ||
    (library !== undefined && medium !== '')

  return (
    <Frame
      head={
        <>
          {/* The kinds as chips, one always on: the two shelves are two
              screens of one place, not a filter that can be let go of. */}
          <ChipGroup
            aria-label={t('notes.kind')}
            required
            value={kind === undefined ? [] : [kind]}
            onValueChange={([picked]) => {
              if (picked !== undefined) setKind(picked)
            }}
          >
            {kinds.map((one) => (
              <Chip key={one.key} value={one.key} count={counts.get(one.key) ?? 0}>
                {labelOf(kinds, one.key)}
              </Chip>
            ))}
          </ChipGroup>
          {/* Where the material stands: fresh first, because what is still
              there to use is what a bank is opened for. */}
          {material && (
            <Select
              value={state}
              onChange={(next) =>
                setState(next === '' ? 'fresh' : (next as NoteState | typeof ANY_STATE))
              }
              options={[
                ...NOTE_STATES.map((one) => ({ value: one, label: t(`notes.states.${one}`) })),
                { value: ANY_STATE, label: t('notes.anyState') },
              ]}
              aria-label={t('notes.stateLabel')}
              className="w-44"
            />
          )}
          {library !== undefined && (library.media ?? []).length > 0 && (
            <Select
              value={medium}
              onChange={setMedium}
              placeholder={t('library.anyMedium')}
              options={(library.media ?? []).map((one) => ({
                value: one.key,
                label: sayLabel(one.label),
              }))}
              aria-label={t('library.medium')}
              className="w-44"
            />
          )}
          <Input
            value={text}
            onChange={(event) => setText(event.target.value)}
            placeholder={t('notes.search')}
            aria-label={t('notes.search')}
            className="w-56"
          />
          {(tags.data ?? []).length > 0 && (
            <Select
              value={tag}
              onChange={setTag}
              placeholder={t('notes.anyTag')}
              options={(tags.data ?? []).map(([name, uses]) => ({
                value: name,
                label: `${name} · ${String(uses)}`,
              }))}
              aria-label={t('notes.tag')}
              className="w-44"
            />
          )}
          {/* The tag on show can be renamed, or taken off every note. */}
          {tag !== '' && <TagMenu tag={tag} onTag={setTag} />}
          {/* A tag of a kind on show, pinned to the side panel. */}
          {tag !== '' &&
            kind !== undefined &&
            !selections.some((one) => one.kind === kind && one.tag === tag) && (
              <Button variant="ghost" onClick={() => pin({ kind, tag })}>
                <Pin aria-hidden />
                {t('notes.pinSelection')}
              </Button>
            )}
          <Button
            variant="icon"
            size="icon-md"
            aria-label={t('notes.wikilinks')}
            title={t('notes.wikilinks')}
            onClick={() => setConverting(true)}
          >
            <Link2 aria-hidden />
          </Button>
          {!line && kind !== undefined && (
            <Button variant="primary" className="ml-auto" onClick={add}>
              <Plus aria-hidden />
              {t('notes.new')}
            </Button>
          )}
        </>
      }
    >
      {line && kind !== undefined ? (
        <LineBank kind={kind} filter={filter} tag={tag} filtered={filtered} total={total} />
      ) : library !== undefined && noteId === undefined && rows.length > 0 ? (
        <Pane label={sayLabel(library.label)} bodyClassName="flex min-h-0 flex-col p-0">
          <LibraryTable notes={rows} library={library} onOpen={open} />
        </Pane>
      ) : (
        <ListDetail
          open={selected !== undefined}
          list={
            <Pane
              label={t('nav.notes')}
              viewportRef={kept}
              bodyClassName="p-1.5"
              head={
                selections.length > 0 ? (
                  <div className="flex flex-col gap-1">
                    <b className="text-2xs tracking-caption text-faint uppercase">
                      {t('notes.selections')}
                    </b>
                    <div className="flex flex-wrap gap-1">
                      {selections.map((one) => (
                        <Chip
                          key={`${one.kind}:${one.tag}`}
                          onRemove={() => unpin(one)}
                          removeLabel={t('notes.unpinSelection', { tag: one.tag })}
                        >
                          <Button
                            variant="link"
                            onClick={() => {
                              setTag(one.tag)
                              if (one.kind !== kind) setKind(one.kind)
                            }}
                          >
                            {one.tag}
                            <span className="text-faint">
                              {' · '}
                              {labelOf(kinds, one.kind)}
                            </span>
                          </Button>
                        </Chip>
                      ))}
                    </div>
                  </div>
                ) : undefined
              }
            >
              <Loaded
                query={notes}
                skeleton={<SkeletonList rows={6} />}
                isEmpty={(data) => data.length === 0}
                emptyState={
                  <EmptyState
                    plain
                    variant={filtered ? 'filtered' : 'empty'}
                    title={filtered ? t('notes.noMatches') : t('notes.none')}
                    className="p-2"
                  />
                }
                plain
              >
                {() => (
                  <ul className="flex flex-col gap-0.5">
                    {rows.slice(0, shown).map((note) => (
                      <li key={note.id}>
                        <NoteRow
                          note={note}
                          kindLabel={labelOf(kinds, note.kind)}
                          library={kinds.find(
                            (one) => one.key === note.kind && one.library === true,
                          )}
                          material={isMaterial(config, note.kind)}
                          active={note.id === noteId}
                          onOpen={() => open(note.id)}
                        />
                      </li>
                    ))}
                    {shown < rows.length && <li ref={sentinel} aria-hidden className="h-8" />}
                  </ul>
                )}
              </Loaded>
            </Pane>
          }
          detail={
            selected !== undefined ? (
              <NoteDetail
                key={writing ? `${NEW} ${String(page)}` : selected.id}
                note={selected}
                tags={(tags.data ?? []).map(([name]) => name)}
                startEditing={writing}
                onTag={(name) => setTag(name)}
                onMade={(note) => {
                  setMade(note)
                  open(note.id, true)
                }}
                onGone={() => open(null)}
              />
            ) : noteId !== undefined && !notes.isPending && !everything.isPending ? (
              <EmptyState title={t('notes.gone')} body={t('notes.goneBody')} className="flex-1" />
            ) : (
              <EmptyState
                className="flex-1"
                title={total === 0 ? t('notes.empty') : t('notes.pick')}
                body={total === 0 ? t('notes.emptyBody') : undefined}
                action={
                  total === 0 ? (
                    <Button variant="primary" onClick={add}>
                      <Plus aria-hidden />
                      {t('notes.new')}
                    </Button>
                  ) : undefined
                }
              />
            )
          }
        />
      )}
      {converting && <WikilinkDialog onClose={() => setConverting(false)} />}
    </Frame>
  )
}

function NoteRow({
  note,
  kindLabel,
  library,
  material,
  active,
  onOpen,
}: {
  note: Note
  kindLabel: string
  /** The library's kind, when the note is an entry of it. */
  library?: NoteKind
  /** Whether it is spent by works, and so says where it stands. */
  material: boolean
  active: boolean
  onOpen: () => void
}) {
  const { t } = useTranslation()
  const title = titleOf(note)
  const progress = progressOf(note.body)
  const day = formatDay(note.updated_at)
  const state = material && note.state !== 'fresh' ? ` · ${t(`notes.state.${note.state}`)}` : ''
  // An entry of the library reads by who made it, when, and in what - not
  // by the kind every row on the screen shares.
  const made = [
    note.attribution,
    note.year,
    library?.media?.find((medium) => medium.key === note.medium)?.label,
  ]
    .map((part) => (part == null ? '' : typeof part === 'string' ? part : sayLabel(part)))
    .filter((part) => part.trim() !== '')
    .join(' · ')

  return (
    <RowButton
      selected={active}
      onClick={onOpen}
      description={library !== undefined && made !== '' ? made : `${kindLabel}${state} · ${day}`}
      // How far along a checklist is, where the note has one: the reason to
      // open a to-do list is usually to see what is left.
      end={
        progress.total > 0 ? (
          <span className="flex items-center gap-0.5">
            <ListChecks aria-hidden className="size-3" />
            {progress.done}/{progress.total}
          </span>
        ) : undefined
      }
    >
      {title === '' ? <span className="text-faint">{t('notes.untitled')}</span> : title}
    </RowButton>
  )
}
