import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { queries } from '@/lib/query/queries'
import { EmptyState } from '@/components/ui/empty-state'
import { Frame } from '@/components/ui/frame'
import { Skeleton } from '@/components/ui/skeleton'
import { CardDetail } from '@/features/canon/CardDetail'
import { CardSide } from '@/features/canon/CardSide'

/**
 * One character, open from the screen of them (v1.21): the canon's own card,
 * given the whole width - the list it was chosen from is a step back, as it
 * was left. A card it is related to opens here as well when it is somebody,
 * and in the canon when it is not.
 */
export function CharacterView({ id }: { id: string }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const card = useQuery(queries.card(id))
  const cast = useQuery(queries.characters()).data
  const open = (other: string) =>
    void navigate(
      cast?.some((one) => one.card.id === other) === true
        ? `/characters/${other}`
        : `/canon/${other}`,
    )
  return (
    <Frame>
      {card.data !== undefined ? (
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_320px] gap-2.5 max-[900px]:grid-cols-1">
          <CardDetail
            key={card.data.card.id}
            view={card.data}
            lens="all"
            onOpen={open}
            onGone={() => void navigate('/characters', { replace: true })}
          />
          <div className="flex min-h-0 flex-col max-[900px]:hidden">
            <CardSide view={card.data} lens="all" onOpen={open} />
          </div>
        </div>
      ) : card.isError ? (
        <EmptyState className="flex-1" title={t('canon.gone')} body={t('canon.goneBody')} />
      ) : (
        <Skeleton className="flex-1 rounded-lg" />
      )}
    </Frame>
  )
}
