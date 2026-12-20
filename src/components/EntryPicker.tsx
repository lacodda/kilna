import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { LibraryEntry, Note, NoteKind } from '@/lib/api/types'
import { entryHeadline, entryOf, mediumOf, nearestEntries } from '@/lib/boards'
import { queries } from '@/lib/query/queries'
import { say as sayLabel } from '@/lib/useProfile'
import { EmptyState } from '@/components/ui/empty-state'
import { Input } from '@/components/ui/input'
import { RowButton } from '@/components/ui/list-row'

interface Props {
  /** The library's kind: its notes are the entries. */
  library: NoteKind
  /** The entry being replaced or merged: left out of the list, and what the
   *  list is ordered by - the likeliest to be the same work first. */
  near?: LibraryEntry | null
  picked: Note | null
  onPick: (entry: Note) => void
}

/**
 * One entry of the library, chosen by its names or its author (v0.244).
 *
 * Opened on an entry, it stands the ones most like it first: two entries
 * about one film share a title or its director, and whoever opened this is
 * looking for exactly that one.
 */
export function EntryPicker({ library, near = null, picked, onPick }: Props) {
  const { t } = useTranslation()
  const [query, setQuery] = useState('')
  const notes = useQuery(queries.notesMatching({ kind: library.key }))
  const entries = nearestEntries(notes.data ?? [], near, query).slice(0, 60)

  return (
    <div className="flex flex-col gap-2">
      <Input
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        placeholder={t('library.search')}
        aria-label={t('library.search')}
      />
      {entries.length === 0 ? (
        notes.isPending ? null : (
          <EmptyState plain title={t('library.noneMatch')} className="p-2" />
        )
      ) : (
        <ul className="max-h-64 overflow-y-auto rounded-md border border-line">
          {entries.map((note) => {
            const entry = entryOf(note)
            const medium = mediumOf(library, entry.medium)
            const said = [medium === undefined ? '' : sayLabel(medium.label), ...entry.aliases]
              .filter((part) => part !== '')
              .join(' · ')
            return (
              <li key={note.id}>
                <RowButton
                  selected={picked?.id === note.id}
                  onClick={() => onPick(note)}
                  description={said === '' ? undefined : said}
                >
                  {entryHeadline(entry)}
                </RowButton>
              </li>
            )
          })}
        </ul>
      )}
    </div>
  )
}
