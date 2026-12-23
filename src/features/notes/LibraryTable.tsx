import { useMemo } from 'react'
import { useTranslation } from 'react-i18next'
import type { Note, NoteKind } from '@/lib/api/types'
import { useEntryState } from '@/lib/trail'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { say as sayLabel } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableRow,
  TableScroll,
  TableSortHeader,
} from '@/components/ui/table'

const COLUMNS = ['title', 'author', 'year', 'medium'] as const
type Column = (typeof COLUMNS)[number]
interface Order {
  column: Column
  direction: 'asc' | 'desc'
}

/**
 * The library as a table (v1.36): a work of culture a row - its title, who
 * made it, when, in what - sorted by any of them. The entry opened from it
 * stands beside the plain list, as any note does.
 */
export function LibraryTable({
  notes,
  library,
  onOpen,
}: {
  notes: readonly Note[]
  library: NoteKind
  onOpen: (id: string) => void
}) {
  const { t, i18n } = useTranslation()
  const [order, setOrder] = useEntryState<Order>('notes.librarySort', {
    column: 'author',
    direction: 'asc',
  })
  const rows = useMemo(() => {
    const media = new Map((library.media ?? []).map((one) => [one.key, sayLabel(one.label)]))
    const read = notes.map((note) => ({
      id: note.id,
      title: note.title?.trim() ?? '',
      author: note.attribution?.trim() ?? '',
      year: note.year == null ? '' : String(note.year).trim(),
      medium: note.medium == null ? '' : (media.get(note.medium) ?? note.medium),
    }))
    const told = (one: string, other: string) =>
      one.localeCompare(other, i18n.language, { numeric: true, sensitivity: 'base' })
    const way = order.direction === 'asc' ? 1 : -1
    return read.sort((a, b) => {
      const [one, other] = [a[order.column], b[order.column]]
      // What an entry does not say stands last, whichever way it is sorted.
      if ((one === '') !== (other === '')) return one === '' ? 1 : -1
      return way * told(one, other) || told(a.title, b.title)
    })
  }, [notes, library.media, order, i18n.language])
  const { shown, sentinel } = useGrowingWindow(rows.length, 'library')

  const reorder = (name: string) => {
    const column = COLUMNS.find((one) => one === name)
    if (column === undefined) return
    setOrder({
      column,
      direction: order.column === column && order.direction === 'asc' ? 'desc' : 'asc',
    })
  }

  return (
    <TableScroll label={sayLabel(library.label)} className="min-h-0 flex-1">
      <Table>
        <TableHead sticky>
          <tr>
            {COLUMNS.map((column) => (
              <TableSortHeader
                key={column}
                column={column}
                sort={order}
                onSortChange={reorder}
                numeric={column === 'year'}
              >
                {t(`library.${column}`)}
              </TableSortHeader>
            ))}
          </tr>
        </TableHead>
        <TableBody>
          {rows.slice(0, shown).map((row) => (
            <TableRow key={row.id}>
              <TableCell>
                <Button variant="link" className="font-semibold" onClick={() => onOpen(row.id)}>
                  {row.title === '' ? t('notes.untitled') : row.title}
                </Button>
              </TableCell>
              <TableCell>{row.author}</TableCell>
              <TableCell numeric>{row.year}</TableCell>
              <TableCell>{row.medium}</TableCell>
            </TableRow>
          ))}
          {shown < rows.length && (
            <tr ref={sentinel} aria-hidden>
              <td colSpan={COLUMNS.length} className="h-8" />
            </tr>
          )}
        </TableBody>
      </Table>
    </TableScroll>
  )
}
