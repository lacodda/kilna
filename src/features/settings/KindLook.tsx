import { useTranslation } from 'react-i18next'
import type { ProfileConfig, WorkKind } from '@/lib/api/types'
import { moveTo } from '@/lib/collections'
import { glyphOf, iconNames, KindGlyph } from '@/lib/releaseIcon'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { KindTile } from '@/components/KindTile'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { ReorderGrip, ReorderIndicator, useReorder } from '@/components/ui/reorderable-list'
import { Switch } from '@/components/ui/switch'
import { OwnBlock } from '@/features/settings/OwnBlock'
import { SPACE_COLOURS } from '@/features/spaces/look'
import {
  arrangementOf,
  comesBack,
  DEFAULT_TAB,
  type Tab,
  tabsOfKind,
  tabsToArrange,
} from '@/features/work/tabs'

/**
 * How a kind is told from the others, and the card its works open as (v1.40,
 * ADR 0210): its glyph, the colour under it, and the tabs of the card in an
 * order of its own, with the ones it does without hidden. What is chosen is
 * drawn beside it, as a card would be.
 */
export function KindLook({
  config,
  kind,
  onChange,
}: {
  config: ProfileConfig
  kind: WorkKind
  onChange: (changes: Partial<WorkKind>) => void
}) {
  const at = `work_kinds/${kind.key}`
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-x-6 gap-y-3">
        <OwnBlock at={at} fields={['icon']} of={kind} onChange={onChange}>
          <Glyphs config={config} kind={kind} onChange={onChange} />
        </OwnBlock>
        <OwnBlock at={at} fields={['colour']} of={kind} onChange={onChange}>
          <Colours kind={kind} onChange={onChange} />
        </OwnBlock>
      </div>
      <OwnBlock at={at} fields={['tabs']} of={kind} onChange={onChange}>
        <CardTabs config={config} kind={kind} onChange={onChange} />
      </OwnBlock>
    </div>
  )
}

interface PartProps {
  config: ProfileConfig
  kind: WorkKind
  onChange: (changes: Partial<WorkKind>) => void
}

function Glyphs({ config, kind, onChange }: PartProps) {
  const { t } = useTranslation()
  const chosen = glyphOf(config, kind.key)
  return (
    <FieldGroup label={t('editor.look.icon')}>
      <div className="flex max-w-80 flex-wrap gap-1">
        {iconNames().map((name) => (
          <Button
            key={name}
            variant="icon"
            size="icon-sm"
            title={t(`editor.look.icons.${name}`)}
            aria-label={t(`editor.look.icons.${name}`)}
            aria-pressed={name === chosen}
            className={cn(name === chosen && 'bg-accent-soft text-accent')}
            onClick={() => onChange({ icon: name })}
          >
            <KindGlyph icon={name} />
          </Button>
        ))}
      </div>
    </FieldGroup>
  )
}

function Colours({ kind, onChange }: Omit<PartProps, 'config'>) {
  const { t } = useTranslation()
  const chosen = kind.colour?.toUpperCase() ?? null
  // A colour written in the profile by hand stands among the rest.
  const offered: string[] = [...SPACE_COLOURS]
  if (chosen !== null && !offered.includes(chosen)) offered.push(chosen)
  return (
    <FieldGroup label={t('editor.look.colour')}>
      <div className="flex flex-wrap gap-1">
        {[null, ...offered].map((colour) => (
          <Button
            key={colour ?? 'none'}
            variant="icon"
            size="icon-sm"
            title={colour ?? t('editor.look.colourNone')}
            aria-label={colour ?? t('editor.look.colourNone')}
            aria-pressed={colour === chosen}
            className={cn(colour === chosen && 'ring-2 ring-accent')}
            onClick={() => onChange({ colour })}
          >
            <span
              aria-hidden
              className={cn(
                'size-4 rounded-sm',
                colour === null ? 'border border-line bg-soft' : 'forced-datum',
              )}
              style={colour === null ? undefined : { backgroundColor: colour }}
            />
          </Button>
        ))}
      </div>
    </FieldGroup>
  )
}

/** The tabs in their order, each switched off where the kind does without
 *  it, beside the card they make. */
function CardTabs({ config, kind, onChange }: PartProps) {
  const { t } = useTranslation()
  const rows = tabsToArrange(config, kind.key)
  const movable = rows.filter((row) => row.tab !== DEFAULT_TAB)
  const keep = (next: typeof rows) => onChange({ tabs: arrangementOf(next) })
  const order = movable.map((row) => row.tab)
  const reorder = useReorder<Tab>({
    order,
    onMove: (tab, to) => {
      const next = moveTo(order, tab, to)
      keep([rows[0]!, ...next.flatMap((key) => movable.filter((row) => row.tab === key))])
    },
  })
  const drawn = tabsOfKind(config, kind.key)
  const kept = rows.find((row) => row.hidden && comesBack(row.tab))?.tab

  return (
    <div className="flex flex-wrap items-start gap-x-6 gap-y-4">
      <FieldGroup
        className="min-w-72 flex-1"
        label={t('editor.look.tabs')}
        help={t('editor.look.tabsHint')}
      >
        <div className="ring-in overflow-hidden rounded-lg border border-line text-sm">
          <div className="flex h-8 items-center gap-2 border-b border-line px-2.5">
            <span aria-hidden className="w-4 shrink-0" />
            <span className="w-28 shrink-0 truncate font-medium">
              {t(`card.tab.${DEFAULT_TAB}`)}
            </span>
            <span className="truncate text-xs text-dim">{t('editor.look.always')}</span>
          </div>
          <ul {...reorder.listProps} className="relative flex flex-col divide-y divide-line">
            {movable.map(({ tab, hidden }) => (
              <li
                key={tab}
                {...reorder.rowProps(tab)}
                title={t('editor.moveHint')}
                className={cn(
                  'flex min-h-8 items-center gap-2 px-2.5 py-1',
                  reorder.dragging === tab && 'opacity-50',
                )}
              >
                <ReorderGrip
                  {...reorder.gripProps(tab)}
                  title={t('editor.look.moveTab', { tab: t(`card.tab.${tab}`) })}
                />
                <span className={cn('w-28 shrink-0 truncate font-medium', hidden && 'text-dim')}>
                  {t(`card.tab.${tab}`)}
                </span>
                <span className="min-w-0 flex-1 text-xs text-dim">
                  {hidden ? t('editor.look.hidden') : t(`editor.look.tabHint.${tab}`)}
                </span>
                <Switch
                  checked={!hidden}
                  onCheckedChange={(on) =>
                    keep(rows.map((row) => (row.tab === tab ? { tab, hidden: !on } : row)))
                  }
                  aria-label={t('editor.look.shown', { tab: t(`card.tab.${tab}`) })}
                />
              </li>
            ))}
            <ReorderIndicator offset={reorder.slotOffset} />
          </ul>
        </div>
      </FieldGroup>
      <div className="flex min-w-72 flex-1 flex-col gap-3">
        <Sketch
          config={config}
          kind={kind}
          heading={t('editor.look.sketch')}
          title={t('editor.look.sample')}
          tabs={drawn}
          note={t('editor.look.sketchNote')}
        />
        {kept !== undefined && (
          <Sketch
            config={config}
            kind={kind}
            heading={t('editor.look.kept')}
            title={t('editor.look.keptSample')}
            tabs={rows.map((row) => row.tab).filter((tab) => tab === kept || drawn.includes(tab))}
            lit={kept}
            note={t('editor.look.keptNote', { tab: t(`card.tab.${kept}`) })}
          />
        )}
      </div>
    </div>
  )
}

/** A card of the kind drawn small: its mark, a name, its tabs. */
function Sketch({
  config,
  kind,
  heading,
  title,
  tabs,
  lit,
  note,
}: Omit<PartProps, 'onChange'> & {
  heading: string
  title: string
  tabs: readonly Tab[]
  lit?: Tab
  note: string
}) {
  const { t } = useTranslation()
  return (
    <figure className="flex flex-col gap-1.5" aria-label={heading}>
      <figcaption className="caption">{heading}</figcaption>
      <div className="ring-in overflow-hidden rounded-xl border border-line bg-raise">
        <div className="flex items-center gap-2 px-3 pt-2.5 pb-1.5">
          <KindTile config={config} kind={kind.key} className="size-6" />
          <b className="truncate text-sm font-semibold">{title}</b>
          <span className="truncate text-xs text-dim">{sayLabel(kind.label)}</span>
        </div>
        <ul className="flex flex-wrap gap-x-3.5 border-b border-line px-3 text-xs text-dim">
          {tabs.map((tab) => (
            <li
              key={tab}
              className={cn(
                'py-1.5',
                tab === lit && 'border-b-2 border-accent font-semibold text-text',
              )}
            >
              {t(`card.tab.${tab}`)}
            </li>
          ))}
        </ul>
        <p className="px-3 py-2 text-xs text-dim">{note}</p>
      </div>
    </figure>
  )
}
