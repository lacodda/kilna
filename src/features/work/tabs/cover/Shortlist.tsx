import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronDown, ChevronRight, Star } from 'lucide-react'
import { takeIdea, takeSiblingCover } from '@/lib/api/ideas'
import type { Cover, CoverBoard } from '@/lib/api/types'
import { useFolded } from '@/lib/folded'
import { shortlist } from '@/lib/ideas'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'

interface Props {
  workId: string
  board: CoverBoard
  cover: Cover
}

/** Past this many, the shortlist offers a search. */
const SEARCHED_FROM = 5

/** What the shortlist lists: the starred ideas, or what the neighbours offer. */
type Filter = 'star' | 'sibling'

/** One row of the shortlist: an idea on the board, or a neighbour's cover. */
interface Row {
  key: string
  name: string
  /** Where it came from, as the board says it. */
  source: string
  preview: string
  current: boolean
  take: () => void
}

/**
 * The shortlist at the top of the constructor (v0.135, FR-07 7.3): every
 * starred idea as a row - where it came from, its headline and a line or two
 * of it - held at the top while the column scrolls, one press to build the
 * cover from it. The one the cover is built from now stands pressed. A long
 * shortlist is searched.
 *
 * "From a neighbour" (v0.173) lists instead what the publications made from
 * the same song offer: their covers not yet copied here, and the ideas
 * copied from them - one press to build this cover from one, as on the
 * board.
 *
 * It folds to one line (v0.146): its caption is a switch, and folded it says
 * how many are starred and which the cover is built from. Open, it took a
 * quarter of the column, and on a laptop's screen the choices under it had
 * three rows left. Remembered with the folded sections (`useFolded`).
 *
 * Nothing when nothing is starred and no neighbour offers anything: the
 * board is one press away above.
 */
export function Shortlist({ workId, board, cover }: Props) {
  const { t } = useTranslation()
  const [text, setText] = useState('')
  const [folded, setFolded] = useFolded('cover.shortlist')
  const [filter, setFilter] = useState<Filter>('star')
  const refreshed = [keys.work(workId), keys.coverBoard(workId), keys.pictures, keys.covers]
  const take = useAppMutation({
    mutationFn: (id: string) => takeIdea(id),
    failure: 'ideas.takeFailed',
    refresh: refreshed,
  })
  const takeSibling = useAppMutation({
    mutationFn: (siblingId: string) => takeSiblingCover(workId, siblingId),
    failure: 'ideas.takeFailed',
    refresh: refreshed,
  })

  const isCurrent = (concept: Cover) =>
    concept.idea.trim() === cover.idea.trim() && concept.scene.trim() === cover.scene.trim()
  const idea = (card: CoverBoard['ideas'][number]): Row => {
    const name =
      card.idea.headline.trim() ||
      card.look.hero ||
      (card.idea.source === 'sibling' && card.from_title !== null
        ? t('ideas.source.from', { title: card.from_title })
        : t(`ideas.untitled.${card.idea.source}`))
    return {
      key: card.idea.id,
      name,
      source: t(`ideas.source.${card.idea.source}`),
      preview: card.idea.concept.idea.trim() || card.idea.concept.scene.trim(),
      current: isCurrent(card.idea.concept),
      take: () => take.mutate(card.idea.id),
    }
  }

  const starred: Row[] = shortlist(board).map((card) => idea(card))
  const neighbours: Row[] = [
    ...board.ideas.filter((card) => card.idea.source === 'sibling').map((card) => idea(card)),
    ...board.siblings.map((sibling) => ({
      key: `sibling-${sibling.work_id}`,
      name: sibling.title,
      source: t('ideas.source.from', { title: sibling.title }),
      preview: sibling.concept.idea.trim() || sibling.concept.scene.trim(),
      current: isCurrent(sibling.concept),
      take: () => takeSibling.mutate(sibling.work_id),
    })),
  ]
  if (starred.length === 0 && neighbours.length === 0) return null

  // An empty list under the filter chosen gives way to the other.
  const shownFilter: Filter =
    filter === 'star' && starred.length === 0
      ? 'sibling'
      : filter === 'sibling' && neighbours.length === 0
        ? 'star'
        : filter
  const rows = shownFilter === 'star' ? starred : neighbours
  const built = [...starred, ...neighbours].find((row) => row.current)
  const needle = text.trim().toLowerCase()
  const shown = rows.filter(
    (row) => needle === '' || `${row.name} ${row.preview}`.toLowerCase().includes(needle),
  )
  const busy = take.isPending || takeSibling.isPending

  return (
    <div className="sticky top-0 z-10 -mx-3 flex flex-col gap-1.5 border-b border-line bg-raise px-3 py-2">
      <div className="flex min-w-0 items-center gap-2">
        <Button
          variant="icon"
          size="xs"
          aria-expanded={!folded}
          title={folded ? t('cover.unfold') : t('cover.fold')}
          onClick={() => setFolded(!folded)}
          className="caption -ml-1 shrink-0 gap-1.5 px-1"
        >
          {folded ? <ChevronRight aria-hidden /> : <ChevronDown aria-hidden />}
          <Star aria-hidden className="size-3 fill-current text-warn" />
          {t('ideas.shortlist')}
          <span className="font-mono text-faint">{starred.length}</span>
        </Button>
        {folded && built !== undefined && (
          <span className="min-w-0 flex-1 truncate text-right text-xs text-dim">{built.name}</span>
        )}
        {!folded && starred.length > 0 && neighbours.length > 0 && (
          <SegmentedControl
            aria-label={t('ideas.shortlistFilter')}
            value={shownFilter}
            onValueChange={(next) => setFilter(next as Filter)}
            className="ml-auto"
          >
            <Segment value="star" className="px-2 text-xs">
              {t('ideas.filters.star')}
            </Segment>
            <Segment value="sibling" className="px-2 text-xs">
              {t('ideas.filters.sibling')}
              <span className="font-mono text-faint">{neighbours.length}</span>
            </Segment>
          </SegmentedControl>
        )}
      </div>
      {!folded && rows.length >= SEARCHED_FROM && (
        <Input
          type="search"
          value={text}
          placeholder={t('ideas.searchShortlist')}
          aria-label={t('ideas.searchShortlist')}
          onChange={(event) => setText(event.target.value)}
        />
      )}
      {!folded && (
        <ul
          aria-label={shownFilter === 'star' ? t('ideas.shortlist') : t('ideas.filters.sibling')}
          className="flex max-h-56 flex-col gap-1 overflow-y-auto"
        >
          {shown.map((row) => (
            <li key={row.key}>
              <Button
                variant="icon"
                size={null}
                aria-pressed={row.current}
                disabled={busy}
                onClick={() => {
                  if (!row.current) row.take()
                }}
                className={cn(
                  'w-full flex-col items-start gap-0.5 px-2 py-1.5 text-left font-normal whitespace-normal',
                  row.current && 'bg-accent-soft',
                )}
              >
                <span className="flex w-full min-w-0 items-baseline gap-2">
                  <b className="min-w-0 flex-1 truncate text-sm font-semibold text-text">
                    {row.name}
                  </b>
                  <span className="shrink-0 text-2xs text-dim">{row.source}</span>
                </span>
                {row.preview !== '' && (
                  <span className="line-clamp-2 text-xs text-dim">{row.preview}</span>
                )}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
