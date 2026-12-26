import { useTranslation } from 'react-i18next'
import { GalleryHorizontalEnd, LayoutGrid, Rows3, Star, Tags, type LucideIcon } from 'lucide-react'
import type { WorkKind } from '@/lib/api/types'
import type { CatalogueRow } from '@/lib/catalogue'
import { coverStyle } from '@/lib/cover'
import { formatDay } from '@/lib/format'
import { badgeVariantOf } from '@/lib/markIcon'
import { PANEL_VIEWS, type PanelView } from '@/lib/panels'
import { KindTile } from '@/components/KindTile'
import { stageAt } from '@/lib/stages'
import { useEntryState } from '@/lib/trail'
import { useCovers } from '@/lib/useCovers'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { axesOf, resolveVibe, vibeWords } from '@/lib/vibe'
import { cn } from '@/lib/utils'
import { RowStar } from '@/components/RowStar'
import { stageWords } from '@/components/StageDial'
import { ViewSwitch } from '@/components/ViewSwitch'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
  TableScroll,
} from '@/components/ui/table'
import { LeadPanel } from '@/features/dashboard/LeadPanel'
import { Nothing } from '@/features/dashboard/Nothing'
import { usePanelPlace } from '@/features/dashboard/panelFrame'

/** How many works a panel shows before the rest are asked for: about the same
 *  height in every view. */
const FIRST: Record<PanelView, number> = { tile: 6, table: 6, chips: 12, cover: 4 }

const VIEW_ICON: Record<PanelView, LucideIcon> = {
  tile: LayoutGrid,
  table: Rows3,
  chips: Tags,
  cover: GalleryHorizontalEnd,
}

/** How many pixels across a cover is drawn in the large view. */
const COVER = 72

type Open = (workId: string) => void

interface Props {
  kind: WorkKind
  works: readonly CatalogueRow[]
  view: PanelView
  onView: (view: PanelView) => void
  onSelect: Open
}

/** The works of one kind being made (v1.18): what to go on with, and how each
 *  stands - starred or not, how far along, in what mood, going out when.
 *  Drawn as the panel says (v1.19). */
export function InHand({ kind, works, view, onView, onSelect }: Props) {
  const { t } = useTranslation()
  const profile = useProfile()
  const [everything, setEverything] = useEntryState(`dashboard.inHand.${kind.key}`, false)
  const first = FIRST[view]
  const shown = works.slice(0, everything ? undefined : first)
  // Half the column has room for the kind's name and not for the sentence.
  const { wide } = usePanelPlace()
  const name = sayLabel(kind.label)
  const title = wide ? t('dashboard.inHand', { kind: name }) : name
  return (
    <LeadPanel
      icon={
        <KindTile
          config={profile.config}
          kind={kind.key}
          className="size-4.5 rounded-sm"
          glyph="size-3"
        />
      }
      title={title}
      count={works.length}
      aside={
        <ViewSwitch
          label={t('dashboard.view.label')}
          value={view}
          choices={PANEL_VIEWS.map((one) => ({
            value: one,
            label: t(`dashboard.view.${one}`),
            icon: VIEW_ICON[one],
          }))}
          onChange={onView}
          className="-my-1 shrink-0"
        />
      }
    >
      {works.length === 0 && <Nothing />}
      {works.length > 0 && view === 'table' && (
        <WorkTable label={title} works={shown} kind={kind} onSelect={onSelect} />
      )}
      {works.length > 0 && view !== 'table' && (
        <ul
          className={cn(
            view === 'chips' && 'flex flex-wrap gap-1.5',
            view === 'tile' &&
              'grid grid-cols-[repeat(auto-fill,minmax(min(13rem,100%),1fr))] gap-2',
            view === 'cover' &&
              'grid grid-cols-[repeat(auto-fill,minmax(min(15rem,100%),1fr))] gap-2.5',
          )}
        >
          {shown.map((work) => {
            const Work = view === 'chips' ? WorkChip : view === 'cover' ? WorkCover : WorkTile
            return <Work key={work.work_id} work={work} kind={kind} onSelect={onSelect} />
          })}
        </ul>
      )}
      {works.length > first && (
        <Button
          variant="ghost"
          size="xs"
          className="self-start"
          aria-expanded={everything}
          onClick={() => setEverything(!everything)}
        >
          {everything ? t('dashboard.fewer') : t('dashboard.more', { count: works.length - first })}
        </Button>
      )}
    </LeadPanel>
  )
}

interface OneProps {
  work: CatalogueRow
  kind: WorkKind
  onSelect: Open
}

/** The work's mood in words, or null when nobody set one. */
function useMood(work: CatalogueRow): string | null {
  const { i18n } = useTranslation()
  const profile = useProfile()
  const vibe = resolveVibe(axesOf(profile.config), work.vibe?.vibe)
  return vibe === null ? null : vibeWords(vibe, i18n.resolvedLanguage ?? 'en')
}

function Mood({ work }: { work: CatalogueRow }) {
  const mood = useMood(work)
  return mood === null ? null : (
    <span className="min-w-0 truncate text-xs text-dim" title={mood}>
      {mood}
    </span>
  )
}

function Status({ work, kind }: { work: CatalogueRow; kind: WorkKind }) {
  const status = kind.statuses?.find((one) => one.key === work.status)
  return (
    <Badge variant={badgeVariantOf(status?.colour)} className="shrink-0">
      {status === undefined ? work.status : sayLabel(status.label)}
    </Badge>
  )
}

function Day({ work }: { work: CatalogueRow }) {
  const { t } = useTranslation()
  const day = work.next_release?.scheduled_at ?? null
  return (
    <span
      className={cn(
        'text-xs whitespace-nowrap',
        day === null ? 'text-faint' : 'font-mono text-dim',
      )}
    >
      {day === null ? t('dashboard.noDay') : formatDay(day)}
    </span>
  )
}

function Stage({ work }: { work: CatalogueRow }) {
  const { t } = useTranslation()
  const profile = useProfile()
  return (
    <Progress
      value={work.stage}
      size="sm"
      label={stageWords(t, stageAt(profile.config, work.stage))}
    />
  )
}

/** The name of a card, its button stretched over the whole of it, and the star
 *  standing on top. */
function CardName({ work, onSelect, large = false }: Omit<OneProps, 'kind'> & { large?: boolean }) {
  return (
    <div className="flex min-w-0 items-center gap-1">
      <Button
        variant="link"
        title={work.title}
        onClick={() => onSelect(work.work_id)}
        className="min-w-0 flex-1 justify-start text-text after:absolute after:inset-0 after:rounded-lg"
      >
        <span className={cn('truncate font-semibold', large && 'text-base')}>{work.title}</span>
      </Button>
      <span className="relative -my-1 -mr-1 shrink-0">
        <RowStar row={work} />
      </span>
    </div>
  )
}

const CARD = 'relative flex min-w-0 rounded-lg border border-line hover:bg-soft'

function WorkTile({ work, kind, onSelect }: OneProps) {
  return (
    <li data-goes={`/works/${work.work_id}`} className={cn(CARD, 'flex-col gap-1.5 px-2.5 py-2')}>
      <CardName work={work} onSelect={onSelect} />
      <Stage work={work} />
      <div className="flex min-w-0 items-center gap-1.5">
        <Status work={work} kind={kind} />
        <Mood work={work} />
      </div>
      <Day work={work} />
    </li>
  )
}

function WorkCover({ work, kind, onSelect }: OneProps) {
  const covers = useCovers(COVER)
  return (
    <li data-goes={`/works/${work.work_id}`} className={cn(CARD, 'gap-3 p-2.5')}>
      <span
        aria-hidden
        className="size-18 shrink-0 rounded-md"
        style={coverStyle(work.work_id, covers.get(work.work_id))}
      />
      <div className="flex min-w-0 flex-1 flex-col justify-between gap-1">
        <CardName work={work} onSelect={onSelect} large />
        <Mood work={work} />
        <Stage work={work} />
        <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
          <Status work={work} kind={kind} />
          <Day work={work} />
        </div>
      </div>
    </li>
  )
}

function WorkChip({ work, onSelect }: OneProps) {
  return (
    <li className="min-w-0">
      <Button
        variant="ghost"
        size="xs"
        title={work.title}
        data-goes={`/works/${work.work_id}`}
        onClick={() => onSelect(work.work_id)}
        className="max-w-full rounded-full border border-line px-2.5 text-text"
      >
        {work.bookmarked_at !== null && (
          <Star aria-hidden className="size-3 fill-current text-warn" />
        )}
        <span className="truncate">{work.title}</span>
        <span className="shrink-0 font-mono text-faint">{work.stage}%</span>
      </Button>
    </li>
  )
}

/** A row a work. In half the column's width all but the day gives its room
 *  to the name. */
function WorkTable({
  label,
  works,
  kind,
  onSelect,
}: {
  label: string
  works: readonly CatalogueRow[]
  kind: WorkKind
  onSelect: Open
}) {
  const { t } = useTranslation()
  return (
    <TableScroll label={label}>
      <Table className="table-fixed">
        <TableHead>
          <TableRow>
            <TableHeader>{t('dashboard.column.work')}</TableHeader>
            <TableHeader className="hidden w-16 @md:table-cell">
              {t('dashboard.column.stage')}
            </TableHeader>
            <TableHeader className="hidden w-1/5 @lg:table-cell">
              {t('dashboard.column.mood')}
            </TableHeader>
            <TableHeader className="hidden w-28 @sm:table-cell">
              {t('dashboard.column.status')}
            </TableHeader>
            <TableHeader className="w-20">{t('dashboard.column.day')}</TableHeader>
          </TableRow>
        </TableHead>
        <TableBody>
          {works.map((work) => (
            <TableRow key={work.work_id} data-goes={`/works/${work.work_id}`}>
              <TableCell>
                <span className="flex min-w-0 items-center gap-1">
                  <span className="-my-1 -ml-1 shrink-0">
                    <RowStar row={work} />
                  </span>
                  <Button
                    variant="link"
                    title={work.title}
                    onClick={() => onSelect(work.work_id)}
                    className="min-w-0 justify-start text-text"
                  >
                    <span className="truncate font-medium">{work.title}</span>
                  </Button>
                </span>
              </TableCell>
              <TableCell className="hidden font-mono text-xs @md:table-cell">
                {work.stage}%
              </TableCell>
              <TableCell className="hidden @lg:table-cell">
                <span className="flex min-w-0">
                  <Mood work={work} />
                </span>
              </TableCell>
              <TableCell className="hidden @sm:table-cell">
                <Status work={work} kind={kind} />
              </TableCell>
              <TableCell>
                <Day work={work} />
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </TableScroll>
  )
}
