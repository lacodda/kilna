import { useEffect, useRef, useState, type ReactNode } from 'react'
import type { TFunction } from 'i18next'
import { useTranslation } from 'react-i18next'
import { useLocation, useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { ArrowDownToLine, ArrowUpFromLine, ExternalLink, RefreshCw, Undo2 } from 'lucide-react'
import type { ChannelApart, PlaylistApart, PlaylistItem, PlaylistSettled } from '@/lib/api/types'
import { CLOSED_LOOK } from '@/lib/availability'
import {
  apartKey,
  costOf,
  effectsOf,
  goes,
  goesWithAll,
  isWhole,
  partsOf,
  settledOf,
  settlesAny,
  type ApartPart,
  type Effect,
  type Way,
} from '@/lib/channelApart'
import { humanError } from '@/lib/errors'
import { formatMoment, formatNumber } from '@/lib/format'
import { openExternal } from '@/lib/link'
import type { Publisher } from '@/lib/publishers'
import { queries } from '@/lib/query/queries'
import { cn } from '@/lib/utils'
import { ConfirmAction } from '@/components/ConfirmAction'
import { Loaded } from '@/components/Loaded'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { EmptyState } from '@/components/ui/empty-state'
import { Pane } from '@/components/ui/frame'
import { SkeletonList } from '@/components/ui/skeleton'
import { PlatformLeft } from '@/features/releases/PlatformLeft'
import { RunBar } from '@/features/work/tabs/build/usePluginRun'
import { ReleaseFace, ReleaseFacts } from './ReleaseLine'
import { useChannel, type Asked } from './useChannel'

/**
 * The space's playlists against the ones on the channel (v0.253, ADR 0148),
 * as the plugin last read them there: each that is not the same on both
 * sides, taken apart into what differs. The person leaves ticked what is to
 * be settled and says which side is right - this playlist, or all of them.
 *
 * The platform is asked only by the buttons: a screen that opens spends none
 * of its allowance, and shows the last reading with the edits made here since.
 */
export function ChannelPlaylists({ publisher }: { publisher: Publisher }) {
  const { t } = useTranslation()
  const { service, executable } = publisher
  const channels = useQuery(queries.channelPlaylists())
  const channel = channels.data?.find((one) => one.plugin === executable)
  const { running, stop, busy, failure, done, changed, before, read, push, restore, take } =
    useChannel(publisher)
  const [unticked, setUnticked] = useState<ReadonlySet<string>>(new Set())
  // What is asked about before it goes: all of them, or one the channel has
  // not - made there, it is deleted only there.
  const [sure, setSure] = useState<Asked[] | null>(null)

  const apart = channel?.apart ?? []
  const settled = (one: PlaylistApart) =>
    settledOf(one, (part) => !unticked.has(`${apartKey(one)}:${part}`))
  const toggle = (one: PlaylistApart, part: ApartPart, on: boolean) =>
    setUnticked((before) => {
      const after = new Set(before)
      if (on) after.delete(`${apartKey(one)}:${part}`)
      else after.add(`${apartKey(one)}:${part}`)
      return after
    })
  const everything = (way: Way): Asked[] =>
    apart
      .map((one) => ({ one, asked: settled(one) }))
      .filter(({ one, asked }) => goesWithAll(one, way) && settlesAny(asked))
  const allPush = everything('push')
  const allTake = everything('take')
  const asking = sure ?? []
  const makes = asking.some(({ one }) => one.page === undefined)
  const cost = asking.reduce(
    (sum, { one, asked }) => sum + costOf(one, asked, channel?.prices ?? {}),
    0,
  )
  const pricing = usePricing(executable)

  return (
    <Pane
      label={t('playlists.channel.title', { service })}
      bodyClassName="flex flex-col gap-3 p-3 text-sm"
      head={
        <>
          <h2 className="shrink-0 text-base font-semibold">
            {t('playlists.channel.title', { service })}
          </h2>
          {channel !== undefined && (
            <p className="min-w-0 truncate text-sm text-dim">
              {t('playlists.channel.readAt', { at: formatMoment(channel.read_at) })}
              {channel.same > 0 && ` · ${t('playlists.channel.same', { count: channel.same })}`}
            </p>
          )}
          {channel !== undefined && (
            <Button size="sm" className="ml-auto" disabled={busy} onClick={read}>
              <RefreshCw aria-hidden />
              {t('playlists.channel.readAgain')}
            </Button>
          )}
        </>
      }
      foot={
        apart.length < 2 ? undefined : (
          <div className="flex w-full flex-wrap items-center gap-2">
            <span className="min-w-0 flex-1 text-sm text-dim">
              {t('playlists.channel.differ', { count: apart.length })}
            </span>
            {allTake.length > 0 && (
              <Button disabled={busy} onClick={() => take(allTake)}>
                <ArrowDownToLine aria-hidden />
                {t('playlists.channel.takeAll', { count: allTake.length, service })}
              </Button>
            )}
            {allPush.length > 0 && (
              <Button variant="primary" disabled={busy} onClick={() => setSure(allPush)}>
                <ArrowUpFromLine aria-hidden />
                {t('playlists.channel.pushAll', { count: allPush.length, service })}
              </Button>
            )}
          </div>
        )
      }
    >
      {running !== null && (
        <div className="flex items-center gap-2">
          <RunBar
            running={running}
            label={t('playlists.channel.running', { service })}
            onStop={stop}
          />
        </div>
      )}
      {failure !== null && <p className="text-warn">{humanError(failure)}</p>}
      {done !== null && (
        <div role="status" className="flex flex-col gap-1">
          {done.message != null && done.message.trim() !== '' && <p>{done.message}</p>}
          {done.stop === 'quota' && (
            <p className="text-warn">{t('playlists.channel.spent', { service })}</p>
          )}
          <PlatformLeft
            left={done.left}
            label={
              changed ? t('playlists.channel.notDone', { count: done.left.length }) : undefined
            }
          />
        </div>
      )}
      {before.length > 0 && !busy && (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border border-line bg-soft px-3 py-2">
          <span className="min-w-0 flex-1 text-dim">
            {t('playlists.channel.before', { count: before.length, service })}
          </span>
          <Button size="sm" onClick={restore}>
            <Undo2 aria-hidden />
            {t('undo.putBack')}
          </Button>
        </div>
      )}
      <Loaded
        query={channels}
        skeleton={<SkeletonList rows={4} />}
        isEmpty={() => apart.length === 0}
        emptyState={
          channel === undefined ? (
            <EmptyState
              plain
              title={t('playlists.channel.unread')}
              body={t('playlists.channel.unreadBody', { service })}
              action={
                <Button variant="primary" disabled={busy} onClick={read}>
                  <RefreshCw aria-hidden />
                  {t('playlists.channel.read')}
                </Button>
              }
              className="p-2"
            />
          ) : (
            <EmptyState
              plain
              title={t('playlists.channel.allSame')}
              body={t('playlists.channel.allSameBody', { service })}
              className="p-2"
            />
          )
        }
        plain
      >
        {() => (
          <ul aria-label={t('playlists.channel.list')} className="flex flex-col gap-3">
            {apart.map((one) => (
              <Apart
                key={apartKey(one)}
                one={one}
                publisher={publisher}
                prices={channel?.prices ?? {}}
                asked={settled(one)}
                busy={busy}
                onTick={(part, on) => toggle(one, part, on)}
                onPush={(all) => (one.page === undefined ? setSure(all) : push(all))}
                onTake={take}
              />
            ))}
          </ul>
        )}
      </Loaded>
      <ConfirmAction
        open={sure !== null}
        onOpenChange={() => setSure(null)}
        title={t('playlists.channel.sure', { count: asking.length, service })}
        description={[
          sayTotals(asking, t),
          pricing.sentence(cost),
          t('playlists.channel.sureBody', { service }),
          makes ? t('playlists.channel.sureMakes', { service }) : '',
        ]
          .filter((part) => part !== '')
          .join(' ')}
        actionLabel={t('playlists.channel.sureGo', { service })}
        onConfirm={() => {
          setSure(null)
          push(asking)
        }}
      />
    </Pane>
  )
}

/** One playlist that is not the same on both sides. */
function Apart({
  one,
  publisher,
  prices,
  asked,
  busy,
  onTick,
  onPush,
  onTake,
}: {
  one: PlaylistApart
  publisher: Publisher
  prices: ChannelApart['prices']
  asked: PlaylistSettled
  busy: boolean
  onTick: (part: ApartPart, on: boolean) => void
  onPush: (asked: Asked[]) => void
  onTake: (asked: Asked[]) => void
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { service, executable } = publisher
  const { playlist_id: id, page } = one
  const whole = isWhole(one)
  const price = usePricing(executable).phrase(costOf(one, asked, prices))
  // The one a person came here for, from its own page.
  const { state } = useLocation() as { state: { at?: string } | null }
  const row = useRef<HTMLLIElement>(null)
  const meant = id !== undefined && state?.at === id
  useEffect(() => {
    if (meant) row.current?.scrollIntoView({ block: 'nearest' })
  }, [meant])

  return (
    <li
      ref={row}
      aria-label={one.title}
      className={cn(
        'flex flex-col gap-2.5 rounded-lg border bg-soft p-3',
        meant ? 'border-accent' : 'border-line',
      )}
    >
      <div className="flex min-w-0 items-center gap-2">
        {id === undefined ? (
          <span className="min-w-0 truncate font-semibold">{one.title}</span>
        ) : (
          <Button
            variant="link"
            className="h-auto min-w-0 truncate text-sm font-semibold text-text"
            onClick={() => void navigate(`/playlists/${id}`)}
          >
            {one.title}
          </Button>
        )}
        {whole && (
          <Badge variant={id === undefined ? 'info' : 'accent'}>
            {id === undefined
              ? t('playlists.channel.onlyThere', { service })
              : t('playlists.channel.onlyHere')}
          </Badge>
        )}
        {page?.closed !== undefined && (
          <span className={cn('shrink-0 text-xs', CLOSED_LOOK[page.closed].ink)}>
            {t(`playlists.channel.closed.${page.closed}`, { service })}
          </span>
        )}
        {page !== undefined && (
          <Button
            variant="icon"
            size="icon-sm"
            className="ml-auto"
            title={t('playlists.channel.openPage', { service })}
            aria-label={t('playlists.channel.openPageOf', { service, title: one.title })}
            onClick={() => void openExternal(page.url)}
          >
            <ExternalLink aria-hidden />
          </Button>
        )}
      </div>

      {partsOf(one).map((part) => (
        <div key={part} className="flex flex-col gap-1.5">
          <Checkbox
            checked={asked[part]}
            disabled={busy}
            onCheckedChange={(on) => onTick(part, on)}
          >
            {part === 'words' && t('playlists.channel.part.words')}
            {part === 'here' && t('playlists.channel.part.here', { count: one.here.length })}
            {part === 'there' &&
              t('playlists.channel.part.there', { count: one.there.length, service })}
            {part === 'order' && t('playlists.channel.part.order', { count: one.moves })}
          </Checkbox>
          {part === 'words' && one.words !== undefined && (
            <Words words={one.words} service={service} />
          )}
          {part === 'here' && <Releases name={t('playlists.channel.here')} items={one.here} />}
          {part === 'there' && (
            <Releases name={t('playlists.channel.there', { service })} items={one.there} />
          )}
        </div>
      ))}
      {whole && (
        <Releases
          name={
            id === undefined
              ? t('playlists.channel.there', { service })
              : t('playlists.channel.here')
          }
          items={id === undefined ? one.there : one.here}
        />
      )}
      {(one.unknown > 0 || one.waiting > 0) && (
        <p className="text-xs text-dim">
          {[
            one.unknown > 0 && t('playlists.channel.unknown', { count: one.unknown, service }),
            one.waiting > 0 && t('playlists.channel.waiting', { count: one.waiting, service }),
          ]
            .filter(Boolean)
            .join(' ')}
        </p>
      )}

      <div className="flex flex-col gap-1.5">
        {goes(one, 'push') && (
          <Direction
            icon={<ArrowUpFromLine aria-hidden />}
            label={t('playlists.channel.push', { service })}
            said={[sayEffects(effectsOf(one, asked, 'push'), t), price]}
            disabled={busy || !settlesAny(asked)}
            onGo={() => onPush([{ one, asked }])}
          />
        )}
        {goes(one, 'take') && (
          <Direction
            icon={<ArrowDownToLine aria-hidden />}
            label={t('playlists.channel.take', { service })}
            said={[sayEffects(effectsOf(one, asked, 'take'), t)]}
            disabled={busy || !settlesAny(asked)}
            onGo={() => onTake([{ one, asked }])}
          />
        )}
      </div>
    </li>
  )
}

/** One of the two ways, with what it does said beside it. */
function Direction({
  icon,
  label,
  said,
  disabled,
  onGo,
}: {
  icon: ReactNode
  label: string
  said: string[]
  disabled: boolean
  onGo: () => void
}) {
  return (
    <div className="flex min-w-0 items-center gap-2">
      <Button size="sm" variant="soft" disabled={disabled} onClick={onGo} className="shrink-0">
        {icon}
        {label}
      </Button>
      <span className="min-w-0 text-xs text-dim">
        {said.filter((part) => part !== '').join(' · ')}
      </span>
    </div>
  )
}

/** The name and the text on both sides, one beside the other. */
function Words({
  words,
  service,
}: {
  words: NonNullable<PlaylistApart['words']>
  service: string
}) {
  const { t } = useTranslation()
  const sides = [
    { side: t('playlists.channel.here'), title: words.title_here, text: words.text_here },
    {
      side: t('playlists.channel.there', { service }),
      title: words.title_there,
      text: words.text_there,
    },
  ]
  return (
    <div className="grid grid-cols-2 gap-3 pl-6">
      {sides.map(({ side, title, text }) => (
        <div key={side} className="flex min-w-0 flex-col gap-0.5">
          <span className="caption">{side}</span>
          {words.title_here !== words.title_there && <b className="font-semibold">{title}</b>}
          {words.text_here !== words.text_there &&
            (text.trim() === '' ? (
              <span className="text-faint">{t('playlists.channel.noText')}</span>
            ) : (
              <p className="selectable line-clamp-6 text-xs whitespace-pre-line">{text}</p>
            ))}
        </div>
      ))}
    </div>
  )
}

/** How many releases of a side are shown before they are asked for. */
const FEW = 4

/** The releases one side alone has, the first few until the rest are asked
 *  for. */
function Releases({ name, items }: { name: string; items: readonly PlaylistItem[] }) {
  const { t } = useTranslation()
  const [open, setOpen] = useState(false)
  if (items.length === 0) return null
  const shown = open || items.length <= FEW + 1 ? items : items.slice(0, FEW)
  return (
    <div className="flex flex-col gap-1 pl-6">
      <ul aria-label={name} className="flex flex-col gap-1">
        {shown.map((item) => (
          <li key={item.release_id} className="flex min-w-0 items-center gap-2">
            <ReleaseFace item={item} />
            <span className="min-w-0 flex-1 truncate">{item.title}</span>
            <ReleaseFacts item={item} />
          </li>
        ))}
      </ul>
      {shown.length < items.length && (
        <Button size="xs" variant="ghost" className="self-start" onClick={() => setOpen(true)}>
          {t('playlists.channel.more', { count: items.length - shown.length })}
        </Button>
      )}
    </div>
  )
}

/** What a way does, step by step: "puts in 3 · takes out 1". */
function sayEffects(effects: readonly Effect[], t: TFunction): string {
  return effects
    .map((one) =>
      'count' in one
        ? t(`playlists.channel.does.${one.kind}`, { count: one.count })
        : t(`playlists.channel.does.${one.kind}`),
    )
    .join(' · ')
}

/** The same over several playlists, in a sentence. */
function sayTotals(all: readonly Asked[], t: TFunction): string {
  const totals = new Map<Effect['kind'], number>()
  for (const { one, asked } of all) {
    for (const effect of effectsOf(one, asked, 'push')) {
      const count = effect.kind === 'make' || !('count' in effect) ? 1 : effect.count
      totals.set(effect.kind, (totals.get(effect.kind) ?? 0) + count)
      if (effect.kind === 'make') totals.set('in', (totals.get('in') ?? 0) + effect.count)
    }
  }
  return [...totals]
    .filter(([, count]) => count > 0)
    .map(([kind, count]) => t(`playlists.channel.total.${kind}`, { count }))
    .join(' ')
}

/**
 * What a change costs there, said beside its button and in the question
 * before all of them go - with what the last run said was left, and that it
 * will not all go in one day when that is more. Nothing when the plugin names
 * no prices.
 */
function usePricing(executable: string) {
  const { t } = useTranslation()
  const quotas = useQuery(queries.pluginQuotas())
  const [spent] = quotas.data?.[executable] ?? []
  const left = spent?.left ?? null
  const said = (cost: number) => ({
    cost: formatNumber(cost, 0),
    unit: spent?.unit ?? '',
    left: left === null ? '' : formatNumber(left, 0),
  })
  const known = spent !== undefined
  const hasLeft = left !== null
  return {
    phrase: (cost: number) =>
      cost <= 0
        ? ''
        : t(
            !known
              ? 'playlists.channel.cost'
              : hasLeft
                ? 'playlists.channel.costOf'
                : 'playlists.channel.costIn',
            said(cost),
          ),
    sentence: (cost: number) =>
      cost <= 0
        ? ''
        : [
            t(
              !known
                ? 'playlists.channel.sureCost'
                : hasLeft
                  ? 'playlists.channel.sureCostOf'
                  : 'playlists.channel.sureCostIn',
              said(cost),
            ),
            left !== null && cost > left ? t('playlists.channel.sureShort') : '',
          ]
            .filter((part) => part !== '')
            .join(' '),
  }
}
