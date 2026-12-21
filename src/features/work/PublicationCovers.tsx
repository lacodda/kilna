import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Link } from 'react-router'
import type { Publication, Work } from '@/lib/api/types'
import { coverFor } from '@/lib/cover'
import { queries } from '@/lib/query/queries'
import { useCovers } from '@/lib/useCovers'
import { hasDoors, labelOf, useProfile } from '@/lib/useProfile'
import { SideStrip } from '@/components/SideStrip'
import { PreviewCard, PreviewCardPopup, PreviewCardTrigger } from '@/components/ui/preview-card'
import { PublicationFactChip } from '@/features/work/PublicationFactChip'

/**
 * The covers of what a song goes out as, at the end of the row of its tabs
 * (v0.246): the clip, the audio, the shorts, each a press away from the song
 * and from any tab of it.
 *
 * They stood only in the Overview's list, as tiles of twenty-eight pixels, so
 * looking over a song's covers together meant opening each of its
 * publications in turn. Here each is as tall as the row lets it be and as wide
 * as the picture is - a clip lies, a short stands - and shown large on hover.
 *
 * From two publications on: the only one of a song is a press away in the
 * list. One with no picture yet is not here - its colour is on its row, and a
 * square of it among the covers would say nothing but take the room of one.
 */
export function PublicationCovers({ work }: { work: Work }) {
  const { t } = useTranslation()
  const profile = useProfile()
  // One size for the strip and the large one its hover opens: one fetch.
  const covers = useCovers(384)
  // A work that goes out itself has releases, not publications.
  const publications = useQuery({
    ...queries.publications(work.id),
    enabled: !hasDoors(profile.config, work.kind),
  })
  const items = publications.data?.items ?? []
  const shown = items.flatMap((publication) => {
    const cover = covers.get(publication.work_id)
    return cover === undefined ? [] : [{ publication, cover }]
  })
  if (items.length < 2 || shown.length === 0) return null

  return (
    <SideStrip
      label={t('publications.covers')}
      backLabel={t('publications.coversBack')}
      moreLabel={t('publications.coversMore')}
      className="max-w-1/3 shrink-0"
      rowClassName="items-center gap-1 pt-1.75 pr-4 pb-1 pl-2"
      edgeClassName="mt-0.75"
    >
      {shown.map(({ publication, cover }) => (
        <PublicationCover
          key={publication.work_id}
          publication={publication}
          kind={labelOf(profile.config.work_kinds, publication.kind)}
          cover={cover}
        />
      ))}
    </SideStrip>
  )
}

/** One publication's cover, and the card that shows it large. */
function PublicationCover({
  publication,
  kind,
  cover,
}: {
  publication: Publication
  kind: string
  cover: string
}) {
  const id = publication.work_id
  return (
    <PreviewCard>
      <PreviewCardTrigger
        render={
          <Link
            to={`/works/${id}`}
            aria-label={`${publication.title} · ${kind}`}
            className="block shrink-0 rounded-sm focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent"
          />
        }
      >
        <img
          src={cover}
          alt=""
          draggable={false}
          className="h-8 w-auto max-w-15 min-w-4 rounded-sm object-cover"
          // The work's colour until the picture is there, as everywhere.
          style={{ background: coverFor(id) }}
        />
      </PreviewCardTrigger>

      {/* All of it is in the Overview's list and on the publication's own
          card: this is the shortcut, never the one place a fact lives. */}
      <PreviewCardPopup size="sm" align="end" className="flex flex-col gap-2 p-2">
        <img
          src={cover}
          alt=""
          className="max-h-[min(24rem,60vh)] self-center rounded-md object-contain"
        />
        <span className="px-1 text-sm leading-tight font-semibold">{publication.title}</span>
        <span className="flex flex-wrap items-center gap-1.5 px-1 pb-1 text-xs text-dim">
          {kind}
          <PublicationFactChip publication={publication} />
        </span>
      </PreviewCardPopup>
    </PreviewCard>
  )
}
