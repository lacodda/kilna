import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Play, Repeat, Repeat1, Save, Shuffle, Trash2, Volume2, X } from 'lucide-react'
import { createMixtape } from '@/lib/api/mixtapes'
import { usePlaying } from '@/lib/player'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import {
  asMixtape,
  clearQueue,
  mixQueue,
  moveQueued,
  setRepeat,
  startAt,
  stepQueue,
  unqueue,
  useQueue,
  type QueueItem,
  type Repeat as RepeatWay,
} from '@/lib/queue'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { PromptDialog } from '@/components/AppDialog'
import { Scroll } from '@/components/Scroll'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/ui/empty-state'
import { ReorderGrip, ReorderIndicator, useReorder } from '@/components/ui/reorderable-list'
import { Mixtapes } from '@/features/listen/Mixtapes'

const AFTER: Readonly<Record<RepeatWay, RepeatWay>> = { off: 'all', all: 'one', one: 'off' }

/**
 * The player's queue as a tool of the dock (v1.34, ADR 0189): what plays, what
 * is next, and the lists kept to come back to.
 */
export function QueueTool() {
  const { t } = useTranslation()
  const { items, at, repeat } = useQueue()
  const { track } = usePlaying()
  const [naming, setNaming] = useState(false)
  const here = items.findIndex((one) => one.key === at)
  const ahead = items.length - here - 1
  // The titles as they are now: a work renamed since is named as it is.
  const works = useQuery(queries.works())
  const titles = new Map(works.data?.map((work) => [work.id, work.title]))

  const keep = useAppMutation({
    mutationFn: (name: string) => createMixtape({ name, items: asMixtape(items) }),
    failure: 'listen.keepFailed',
    refresh: [keys.mixtapes],
    onSuccess: (kept) => say.ok(t('listen.kept', { name: kept.name })),
  })
  const order = useReorder({ order: items.map((one) => one.key), onMove: moveQueued })
  const nowPlaying = track?.turn !== undefined && track.turn === at

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="mr-auto text-xs text-dim tabular-nums">
          {t('listen.count', { count: items.length })}
        </span>
        {!nowPlaying && items.length > 0 && (
          <Button
            size="sm"
            variant="primary"
            onClick={() => (at === null ? stepQueue(1) : startAt(at))}
          >
            <Play aria-hidden />
            {t('listen.start')}
          </Button>
        )}
        <Button
          size="icon-sm"
          variant={repeat === 'off' ? 'icon' : 'soft'}
          aria-label={t(`listen.repeat.${repeat}`)}
          title={t(`listen.repeat.${repeat}`)}
          onClick={() => setRepeat(AFTER[repeat])}
        >
          {repeat === 'one' ? <Repeat1 aria-hidden /> : <Repeat aria-hidden />}
        </Button>
        <Button
          size="icon-sm"
          variant="icon"
          disabled={ahead < 2}
          aria-label={t('listen.mix')}
          title={t('listen.mix')}
          onClick={() => mixQueue()}
        >
          <Shuffle aria-hidden />
        </Button>
        <Button
          size="icon-sm"
          variant="icon"
          disabled={items.length === 0}
          aria-label={t('listen.keep')}
          title={t('listen.keep')}
          onClick={() => setNaming(true)}
        >
          <Save aria-hidden />
        </Button>
        <Button
          size="icon-sm"
          variant="icon"
          disabled={items.length === 0}
          aria-label={t('listen.clear')}
          title={t('listen.clear')}
          onClick={() => say.undoable(t('listen.cleared'), t('undo.putBack'), clearQueue())}
        >
          <Trash2 aria-hidden />
        </Button>
      </div>

      {items.length === 0 ? (
        <EmptyState title={t('listen.empty')} body={t('listen.emptyBody')} className="m-auto" />
      ) : (
        <Scroll label={t('listen.title')} className="min-h-0 flex-1">
          <ol {...order.listProps} aria-label={t('listen.title')} className="relative">
            {items.map((one, index) => (
              <Row
                key={one.key}
                item={one}
                title={titles.get(one.workId) ?? one.title}
                current={one.key === at}
                sounds={nowPlaying}
                heard={index < here}
                row={order.rowProps(one.key)}
                grip={order.gripProps(one.key)}
                dragging={order.dragging === one.key}
              />
            ))}
            <ReorderIndicator offset={order.slotOffset} />
          </ol>
        </Scroll>
      )}

      <Mixtapes titles={titles} />

      <PromptDialog
        open={naming}
        onOpenChange={setNaming}
        title={t('listen.keep')}
        label={t('listen.name')}
        description={t('listen.keepBody')}
        initialValue=""
        confirmLabel={t('listen.keepConfirm')}
        onSubmit={(name) => {
          if (name.trim() !== '') keep.mutate(name)
        }}
      />
    </div>
  )
}

function Row({
  item,
  title,
  current,
  sounds,
  heard,
  row,
  grip,
  dragging,
}: {
  item: QueueItem
  title: string
  current: boolean
  /** Whether the one whose turn it is is in the player now. */
  sounds: boolean
  heard: boolean
  row: ReturnType<ReturnType<typeof useReorder<string>>['rowProps']>
  grip: React.HTMLAttributes<HTMLElement>
  dragging: boolean
}) {
  const { t } = useTranslation()
  return (
    <li
      {...row}
      aria-current={current || undefined}
      className={cn(
        'group/row flex min-w-0 items-center gap-1.5 rounded-md px-1.5 py-1',
        current ? 'bg-softer' : 'hover:bg-softer',
        dragging && 'opacity-60',
      )}
    >
      <ReorderGrip {...grip} />
      <Button
        variant="ghost"
        onClick={() => startAt(item.key)}
        title={t('player.play', { name: title })}
        className={cn(
          'h-auto min-w-0 flex-1 flex-col border-transparent items-start gap-0 px-1 py-0.5 leading-tight font-normal',
          heard && !current ? 'text-dim' : 'text-text',
        )}
      >
        <span className={cn('max-w-full truncate text-sm', current && 'font-semibold')}>
          {title}
        </span>
        {item.file !== undefined && (
          <span className="max-w-full truncate text-xs text-faint">{item.file}</span>
        )}
      </Button>
      {current && sounds && <Volume2 aria-hidden className="size-3.5 shrink-0 text-accent" />}
      <Button
        size="icon-sm"
        variant="icon"
        aria-label={t('listen.remove', { title })}
        title={t('listen.remove', { title })}
        onClick={() => unqueue(item.key)}
      >
        <X aria-hidden />
      </Button>
    </li>
  )
}
