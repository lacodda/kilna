import { useTranslation } from 'react-i18next'
import { takeIdea, takeSiblingCover } from '@/lib/api/ideas'
import { thumbSrc } from '@/lib/api/assets'
import type { Asset, Cover, CoverBoard, IdeaLook } from '@/lib/api/types'
import { gradientOf, shortlist } from '@/lib/ideas'
import { placeName } from '@/lib/coverPlace'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { styleName } from '@/lib/styleBrick'
import { layoutKey } from '@/lib/subjectWords'
import { styleTypesOf, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { HoverCard, type HoverFact } from '@/components/HoverCard'
import { SideStrip } from '@/components/SideStrip'
import { Button } from '@/components/ui/button'
import { SchemeView } from '@/features/cover/SchemeView'

interface Props {
  workId: string
  board: CoverBoard
  cover: Cover
}

/** One square: a starred idea, or a neighbour's cover. */
interface Square {
  key: string
  name: string
  /** Where it came from, as the board says it. */
  source: string
  concept: Cover
  look: IdeaLook
  picture: Asset | null
  take: () => void
}

/**
 * The shortlist beside the button that gives the constructor the window
 * (v1.4): every starred idea as a square of that button's size, one press to
 * build the cover from it. The one it is built from now stands ringed.
 *
 * A square is the picture a generator made of the idea, or, until there is
 * one, the idea's own colours and its number. What does not fit goes past the
 * edge, a chevron at each end that has more; resting on a square says the
 * whole idea.
 *
 * After the starred ideas, past a line, what the publications made from the
 * same song offer (v0.173): their covers not yet copied here.
 *
 * It was a section of the column until v1.4 - a list to open, read and shut,
 * and shut whenever another was open, while going from idea to idea is what
 * the constructor is for.
 */
export function Shortlist({ workId, board, cover }: Props) {
  const { t } = useTranslation()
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

  const starred: Square[] = shortlist(board).map((card) => ({
    key: card.idea.id,
    name:
      card.idea.headline.trim() ||
      card.look.heroes.join(', ') ||
      // A person's own idea has neither: it is called by its words.
      card.idea.concept.idea.trim() ||
      (card.idea.source === 'sibling' && card.from_title !== null
        ? t('ideas.source.from', { title: card.from_title })
        : t(`ideas.untitled.${card.idea.source}`)),
    source: [t(`ideas.source.${card.idea.source}`), card.idea.angle.trim()]
      .filter((part) => part !== '')
      .join(' · '),
    concept: card.idea.concept,
    look: card.look,
    picture: card.picture,
    take: () => take.mutate(card.idea.id),
  }))
  const neighbours: Square[] = board.siblings.map((sibling) => ({
    key: `sibling-${sibling.work_id}`,
    name: sibling.title,
    source: t('ideas.source.from', { title: sibling.title }),
    concept: sibling.concept,
    look: sibling.look,
    picture: sibling.picture,
    take: () => takeSibling.mutate(sibling.work_id),
  }))
  if (starred.length === 0 && neighbours.length === 0) return null

  const busy = take.isPending || takeSibling.isPending
  const draw = (square: Square, number: number) => (
    <IdeaSquare
      key={square.key}
      square={square}
      number={number}
      current={
        square.concept.idea.trim() === cover.idea.trim() &&
        square.concept.scene.trim() === cover.scene.trim()
      }
      busy={busy}
    />
  )

  return (
    <SideStrip
      label={t('ideas.shortlist')}
      backLabel={t('ideas.shortlistBack')}
      moreLabel={t('ideas.shortlistMore')}
      ground="bg"
      // Room for the ring of the square at each end.
      rowClassName="items-center gap-1.5 p-0.5"
    >
      {starred.map((square, index) => draw(square, index + 1))}
      {starred.length > 0 && neighbours.length > 0 && (
        <span aria-hidden className="mx-0.5 h-4 w-px shrink-0 bg-line" />
      )}
      {neighbours.map((square, index) => draw(square, starred.length + index + 1))}
    </SideStrip>
  )
}

function IdeaSquare({
  square,
  number,
  current,
  busy,
}: {
  square: Square
  number: number
  current: boolean
  busy: boolean
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const { look, concept, picture } = square
  const types = styleTypesOf(config)
  const said: [string, string | null | undefined][] = [
    [t('cover.style.title'), look.style && styleName(look.style)],
    [t('cover.ground.title'), look.background && styleName(look.background)],
    [t('cover.framing.title'), look.layout && t(layoutKey(look.layout, look.subject ?? undefined))],
    [
      t('cover.hero.title'),
      look.heroes.join(', ') || (look.subject && t(`cover.subject.${look.subject}`)),
    ],
    [t('cover.accent.title'), concept.accent && (concept.accent.name || concept.accent.color)],
    [t('cover.mark.title'), look.mark && (look.mark.code ?? look.mark.name)],
    ...look.layers.map((one): [string, string] => [
      placeName(one.place, types, t),
      styleName(one.brick),
    ]),
  ]
  const facts: HoverFact[] = said.flatMap(([label, value]) =>
    value == null || value === '' ? [] : [{ label, value }],
  )

  // What the idea says, unless the card is headed by those very words.
  const words = [concept.idea.trim(), concept.scene.trim()].find(
    (text) => text !== '' && text !== square.name,
  )

  return (
    <HoverCard
      align="end"
      trigger={
        <Button
          variant="icon"
          size="icon-sm"
          aria-label={square.name}
          aria-pressed={current}
          disabled={busy}
          onClick={() => {
            if (!current) square.take()
          }}
          className={cn('size-7 shrink-0 overflow-hidden p-0', current && 'ring-2 ring-accent')}
          style={
            picture === null
              ? { background: gradientOf(concept, look, square.key), forcedColorAdjust: 'none' }
              : undefined
          }
        >
          {picture === null ? (
            // On the idea's own colours, whatever they are: a plate of its own.
            <span className="rounded-xs bg-raise px-1 font-mono text-2xs text-text">{number}</span>
          ) : (
            <img
              src={thumbSrc(picture.path, 56)}
              alt=""
              draggable={false}
              className="size-full object-cover"
            />
          )}
        </Button>
      }
      picture={
        picture !== null ? (
          <img
            src={thumbSrc(picture.path, 384)}
            alt=""
            className="max-h-[min(20rem,45vh)] rounded-md object-contain"
          />
        ) : look.scheme !== null ? (
          <div className="flex h-36 w-full justify-center rounded-md bg-soft p-1">
            <SchemeView scheme={look.scheme} label={t('ideas.scheme')} fit className="size-full" />
          </div>
        ) : undefined
      }
      title={square.name}
      note={square.source}
      text={words === undefined ? undefined : <p className="line-clamp-6">{words}</p>}
      facts={facts}
    />
  )
}
