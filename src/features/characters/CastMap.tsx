import { useMemo } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ArrowUpRight } from 'lucide-react'
import type { Character } from '@/lib/api/types'
import { useLastingState } from '@/lib/lasting'
import { queries } from '@/lib/query/queries'
import { isBoolean } from '@/lib/spaceStore'
import { useEntryState } from '@/lib/trail'
import type { Company } from '@/lib/characters'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { Stage } from '@/components/Stage'
import { CardAvatar } from '@/features/canon/CardAvatar'
import { GraphMap } from '@/features/canon/GraphMap'
import { degreesOf, layout, tiesOf, type Camera } from '@/features/canon/map'
import { framed } from '@/features/characters/grouped'

/**
 * The characters by what they are to each other: the canon's own map with
 * nobody else on it, and with every group in a frame of its own while they
 * are grouped. A character in two groups stands in the first of them - nobody
 * stands in two places on a map.
 */
export function CastMap({
  people,
  companies,
  nameOf,
  onOpen,
}: {
  people: readonly Character[]
  /** The groups to frame, each character in one; none, no frames. */
  companies: readonly Company[] | null
  nameOf: (company: Company) => string
  onOpen: (one: Character) => void
}) {
  const { t } = useTranslation()
  const links = useQuery(queries.canonLinks())
  const [picked, setPicked] = useEntryState<string | null>('characters.map.picked', null)
  const [camera, setCamera] = useEntryState<Camera | null>('characters.map.camera', null)
  const [staged, setStaged] = useLastingState('characters.map.staged', isBoolean, false)

  const cards = useMemo(() => people.map((one) => one.card), [people])
  const ties = useMemo(() => {
    const here = new Set(cards.map((card) => card.id))
    return tiesOf(
      (links.data ?? []).filter((link) => here.has(link.from_id) && here.has(link.to_id)),
    )
  }, [links.data, cards])
  const degrees = useMemo(() => degreesOf(ties), [ties])
  const placed = useMemo(
    () =>
      companies === null
        ? {
            spots: layout(
              cards.map((card) => card.id),
              ties,
            ),
            frames: [],
          }
        : framed(companies, ties),
    [companies, cards, ties],
  )
  const one = people.find((other) => other.card.id === picked)
  const open = (id: string) => {
    const found = people.find((other) => other.card.id === id)
    if (found !== undefined) onOpen(found)
  }

  if (links.data === undefined) return <Skeleton className="flex-1 rounded-lg" />
  const map = (
    <section
      aria-label={t('characters.viewName.map')}
      className="relative flex min-h-96 flex-1 flex-col overflow-hidden rounded-lg border border-line bg-raise ring-in"
    >
      <GraphMap
        // Others on it, or in other groups: a map of its own, looked at anew.
        key={[
          cards.map((card) => card.id).join(),
          placed.frames.map((frame) => frame.key).join(),
        ].join('|')}
        cards={cards}
        ties={ties}
        spots={placed.spots}
        degrees={degrees}
        picked={one?.card.id ?? null}
        found={null}
        camera={camera}
        onCamera={setCamera}
        onPick={setPicked}
        onOpen={open}
        staged={staged}
        onStage={setStaged}
        frames={placed.frames.map((frame, at) => ({ ...frame, label: nameOf(companies![at]!) }))}
      />
      {one !== undefined && (
        <div className="absolute top-2 right-2 flex max-w-80 items-center gap-2.5 rounded-xl border border-line bg-raise p-1.5 pl-2 shadow-raise">
          <CardAvatar title={one.card.title} portrait={one.card.portrait} size="lg" round />
          <span className="flex min-w-0 flex-1 flex-col">
            <b className="truncate text-sm font-semibold">
              {one.card.title ?? t('canon.untitled')}
            </b>
            <span className="truncate text-xs text-dim">{one.role}</span>
          </span>
          <Button size="sm" onClick={() => onOpen(one)}>
            {t('characters.open')}
            <ArrowUpRight aria-hidden />
          </Button>
        </div>
      )}
    </section>
  )
  return staged ? <Stage onClose={() => setStaged(false)}>{map}</Stage> : map
}
