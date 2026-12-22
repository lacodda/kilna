import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Link } from 'react-router'
import type { Publication, Work } from '@/lib/api/types'
import { coverFor } from '@/lib/cover'
import { queries } from '@/lib/query/queries'
import { WorkGlyph } from '@/lib/releaseIcon'
import { useCovers } from '@/lib/useCovers'
import { labelOf, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { SideStrip } from '@/components/SideStrip'
import { PreviewCard, PreviewCardPopup, PreviewCardTrigger } from '@/components/ui/preview-card'
import { PublicationFactChip } from '@/features/work/PublicationFactChip'

/** One work of the family: the song, or a publication of it. */
interface Member {
  id: string
  title: string
  kind: string
  /** Absent for the work the rest is made from. */
  publication?: Publication
}

/**
 * A song and everything made from it, at the end of the row of tabs (v0.246,
 * v1.2): the song, the clip, the audio, the shorts, each a press away from any
 * tab of any of them.
 *
 * The same row on every card of the family, in the same order, so the hand
 * finds a work where it was a card ago; the one that is open keeps its place
 * and leads nowhere. Until v1.2 only the song had it, so the way from its clip
 * to its short went back through the song.
 *
 * A work with a cover shows it, as tall as the row lets it be and as wide as
 * the picture is - a clip lies, a short stands - and large on hover. One
 * without shows the glyph of its kind in a square: a song never has a cover,
 * and a short made a minute ago is worth reaching all the same.
 */
export function FamilyStrip({ work }: { work: Work }) {
  const { t } = useTranslation()
  const own = useQuery(queries.publications(work.id))
  const root = own.data?.root ?? null
  // The same query once more for the head of a family, its own otherwise.
  const family = useQuery({
    ...queries.publications(root?.work_id ?? work.id),
    enabled: own.data !== undefined,
  })
  const items = family.data?.items ?? []
  if (items.length === 0) return null

  const members: Member[] = [
    { id: work.id, title: work.title, kind: work.kind },
    ...items.map((publication) => ({
      id: publication.work_id,
      title: publication.title,
      kind: publication.kind,
      publication,
    })),
  ]
  if (root !== null) members[0] = { id: root.work_id, title: root.title, kind: root.kind }

  return (
    <SideStrip
      label={t('publications.family')}
      backLabel={t('publications.familyBack')}
      moreLabel={t('publications.familyMore')}
      className="max-w-1/3 shrink-0"
      rowClassName="items-center gap-1 pt-1.75 pr-4 pb-1 pl-2"
      edgeClassName="mt-0.75"
    >
      {members.map((member) => (
        <FamilyMember key={member.id} member={member} open={member.id === work.id} />
      ))}
    </SideStrip>
  )
}

/** One work of the family, and the card that says which. */
function FamilyMember({ member, open }: { member: Member; open: boolean }) {
  const { config } = useProfile()
  // One size for the strip and the large one its hover opens: one fetch.
  const cover = useCovers(384).get(member.id)
  const kind = labelOf(config.work_kinds, member.kind)
  const name = `${member.title} · ${kind}`

  return (
    <PreviewCard>
      <PreviewCardTrigger
        render={
          open ? (
            // Where the reader is: in its place in the row, and no way anywhere.
            // `true` and not `page`: the page is the open tab, beside it.
            <span role="link" aria-disabled="true" aria-current="true" aria-label={name} />
          ) : (
            <Link to={`/works/${member.id}`} aria-label={name} />
          )
        }
        className={cn(
          'block shrink-0 rounded-sm focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent',
          open && 'cursor-default opacity-45',
        )}
      >
        {cover === undefined ? (
          <span className="flex size-8 items-center justify-center rounded-sm border border-line bg-soft text-dim">
            <WorkGlyph config={config} kind={member.kind} className="size-4" />
          </span>
        ) : (
          <img
            src={cover}
            alt=""
            draggable={false}
            className="h-8 w-auto max-w-15 min-w-4 rounded-sm object-cover"
            // The work's colour until the picture is there, as everywhere.
            style={{ background: coverFor(member.id) }}
          />
        )}
      </PreviewCardTrigger>

      {/* All of it is on the work's own card: this is the shortcut, never the
          one place a fact lives. */}
      <PreviewCardPopup size="sm" align="end" className="flex flex-col gap-2 p-2">
        {cover !== undefined && (
          <img
            src={cover}
            alt=""
            className="max-h-[min(24rem,60vh)] self-center rounded-md object-contain"
          />
        )}
        <span className="px-1 text-sm leading-tight font-semibold">{member.title}</span>
        <span className="flex flex-wrap items-center gap-1.5 px-1 pb-1 text-xs text-dim">
          {kind}
          {member.publication !== undefined && (
            <PublicationFactChip publication={member.publication} />
          )}
        </span>
      </PreviewCardPopup>
    </PreviewCard>
  )
}
