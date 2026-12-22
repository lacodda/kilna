import { useState } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ChevronDown, ChevronRight, Eye, Network, Plus } from 'lucide-react'
import type { CardView } from '@/lib/api/types'
import { cardKindOf, type LensChoice } from '@/lib/canon'
import { queries } from '@/lib/query/queries'
import { useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { RowButton } from '@/components/ui/list-row'
import { Pane } from '@/components/ui/frame'
import { CardAvatar } from '@/features/canon/CardAvatar'
import { CardPictures } from '@/features/canon/CardPictures'
import { CanonProposals } from '@/features/canon/CanonProposals'
import { SeenDialog } from '@/features/canon/SeenDialog'
import { MiniGraph } from '@/features/canon/MiniGraph'
import { graphAt } from '@/features/canon/CanonGraph'
import { RelationDialog } from '@/features/canon/RelationDialog'

interface Props {
  view: CardView
  lens: LensChoice
  onOpen: (id: string) => void
}

/**
 * The right of an open card: its pictures, each with its role - the ones a
 * generator is handed beside the description - the cards it stands beside,
 * what the assistant proposes for it, and how the assistant reads it.
 */
export function CardSide({ view, lens, onOpen }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { config } = useProfile()
  const [seeing, setSeeing] = useState(false)
  const [listed, setListed] = useState(false)
  const [relating, setRelating] = useState(false)
  const card = view.card
  const proposals = useQuery(queries.canonProposals())
  const mine = (proposals.data ?? []).filter((one) => one.cards.includes(card.id))

  return (
    <Pane label={t('canon.side')} bodyClassName="flex flex-col gap-4 p-3">
      {/* A character's stand in the card itself, as its reference sheet
          (v1.21). */}
      {cardKindOf(config, card.kind)?.character !== true && <CardPictures view={view} />}

      {/* The card among its neighbours, drawn, and every relation listed
          under the drawing - until v0.143 the list stopped at eight. */}
      <section className="flex flex-col gap-1">
        <header className="flex items-center gap-2">
          <b className="text-sm font-semibold">{t('canon.around')}</b>
          <span className="text-2xs text-faint">{t('canon.aroundHint')}</span>
          {view.relations.length > 0 && (
            <Button
              variant="icon"
              size="icon-xs"
              className="ml-auto"
              aria-label={t('canon.showOnGraph')}
              title={t('canon.showOnGraph')}
              onClick={() => void navigate(graphAt(card.id))}
            >
              <Network aria-hidden />
            </Button>
          )}
        </header>
        {view.relations.length > 0 && (
          <MiniGraph view={view} onOpen={onOpen} onAll={() => void navigate(graphAt(card.id, 1))} />
        )}
        {view.relations.length > 0 && (
          <>
            <Button
              size="xs"
              variant="ghost"
              className="self-start"
              aria-expanded={listed}
              onClick={() => setListed(!listed)}
            >
              {listed ? <ChevronDown aria-hidden /> : <ChevronRight aria-hidden />}
              {t('canon.allRelations', { count: view.relations.length })}
            </Button>
            {listed &&
              view.relations.map((relation) => (
                <RowButton
                  key={relation.link.id}
                  onClick={() => onOpen(relation.other_id)}
                  className="gap-2 px-1 py-0.5"
                  start={<CardAvatar title={relation.other_title} portrait={null} size="sm" />}
                  end={
                    relation.label !== null ? (
                      <span className="truncate text-2xs">{relation.label}</span>
                    ) : undefined
                  }
                >
                  {relation.other_title ?? t('canon.untitled')}
                </RowButton>
              ))}
          </>
        )}
        <Button
          variant="ghost"
          size="sm"
          onClick={() => setRelating(true)}
          className="justify-start border border-dashed border-line-2 text-faint"
        >
          <Plus aria-hidden />
          {t('canon.addRelation')}
        </Button>
        {relating && <RelationDialog open onOpenChange={setRelating} card={view.card} kinds={[]} />}
      </section>

      {mine.length > 0 && <CanonProposals proposals={mine} />}

      <section className="flex flex-col gap-1.5">
        <b className="text-sm font-semibold">{t('canon.howRead')}</b>
        <p className="text-xs text-faint">{t('canon.howReadBody')}</p>
        <Button size="sm" variant="ghost" className="self-start" onClick={() => setSeeing(true)}>
          <Eye aria-hidden />
          {t('canon.seeAsTask')}
        </Button>
      </section>

      {seeing && (
        <SeenDialog
          open
          onOpenChange={setSeeing}
          cardId={card.id}
          lens={lens === 'all' ? 'work' : lens}
        />
      )}
    </Pane>
  )
}
