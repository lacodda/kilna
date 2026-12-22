import { useTranslation } from 'react-i18next'
import type { WorkKind } from '@/lib/api/types'
import type { CatalogueRow } from '@/lib/catalogue'
import { formatDay } from '@/lib/format'
import { badgeVariantOf } from '@/lib/markIcon'
import { WorkGlyph } from '@/lib/releaseIcon'
import { stageAt } from '@/lib/stages'
import { useEntryState } from '@/lib/trail'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { axesOf, resolveVibe, vibeWords } from '@/lib/vibe'
import { cn } from '@/lib/utils'
import { RowStar } from '@/components/RowStar'
import { stageWords } from '@/components/StageDial'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import { LeadPanel } from '@/features/dashboard/LeadPanel'

/** How many works a panel shows before the rest are asked for: two rows. */
const FIRST = 6

interface Props {
  kind: WorkKind
  works: readonly CatalogueRow[]
  onSelect: (workId: string) => void
}

/** The works of one kind being made (v1.18): what to go on with, and how each
 *  stands - starred or not, how far along, in what mood, going out when. */
export function InHand({ kind, works, onSelect }: Props) {
  const { t } = useTranslation()
  const profile = useProfile()
  const [everything, setEverything] = useEntryState(`dashboard.inHand.${kind.key}`, false)
  return (
    <LeadPanel
      icon={<WorkGlyph config={profile.config} kind={kind.key} className="size-3.5" />}
      title={t('dashboard.inHand', { kind: sayLabel(kind.label) })}
      count={works.length}
    >
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-2">
        {works.slice(0, everything ? undefined : FIRST).map((work) => (
          <WorkTile key={work.work_id} work={work} kind={kind} onSelect={onSelect} />
        ))}
      </ul>
      {works.length > FIRST && (
        <Button
          variant="ghost"
          size="xs"
          className="self-start"
          aria-expanded={everything}
          onClick={() => setEverything(!everything)}
        >
          {everything ? t('dashboard.fewer') : t('dashboard.more', { count: works.length - FIRST })}
        </Button>
      )}
    </LeadPanel>
  )
}

function WorkTile({
  work,
  kind,
  onSelect,
}: {
  work: CatalogueRow
  kind: WorkKind
  onSelect: Props['onSelect']
}) {
  const { t, i18n } = useTranslation()
  const profile = useProfile()
  const vibe = resolveVibe(axesOf(profile.config), work.vibe?.vibe)
  const mood = vibe === null ? null : vibeWords(vibe, i18n.resolvedLanguage ?? 'en')
  const status = kind.statuses?.find((one) => one.key === work.status)
  const day = work.next_release?.scheduled_at ?? null
  return (
    <li
      data-goes={`/works/${work.work_id}`}
      className="relative flex min-w-0 flex-col gap-1.5 rounded-lg border border-line px-2.5 py-2 hover:bg-soft"
    >
      <div className="flex min-w-0 items-center gap-1">
        {/* The whole tile is pressed by its name: the name's button is
            stretched over it, and the star stands on top. */}
        <Button
          variant="link"
          title={work.title}
          onClick={() => onSelect(work.work_id)}
          className="min-w-0 flex-1 justify-start text-text after:absolute after:inset-0 after:rounded-lg"
        >
          <span className="truncate font-semibold">{work.title}</span>
        </Button>
        <span className="relative -my-1 -mr-1 shrink-0">
          <RowStar row={work} />
        </span>
      </div>
      <Progress
        value={work.stage}
        size="sm"
        label={stageWords(t, stageAt(profile.config, work.stage))}
      />
      <div className="flex min-w-0 items-center gap-1.5 text-xs">
        <Badge variant={badgeVariantOf(status?.colour)} className="shrink-0">
          {status === undefined ? work.status : sayLabel(status.label)}
        </Badge>
        {mood !== null && (
          <span className="min-w-0 truncate text-dim" title={mood}>
            {mood}
          </span>
        )}
      </div>
      <p className={cn('text-xs', day === null ? 'text-faint' : 'font-mono text-dim')}>
        {day === null ? t('dashboard.noDay') : formatDay(day)}
      </p>
    </li>
  )
}
