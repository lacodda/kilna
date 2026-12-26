import { type ReactNode, useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import type { ProfileDifference, SpaceOfType, TypeRenewal } from '@/lib/api/types'
import { renewSpaceType, takeBackSpaceType } from '@/lib/api/spaces'
import { formatBytes, formatMoment } from '@/lib/format'
import { offerOwn } from '@/lib/offerUndo'
import { calledIn, fieldsOf, linesOf, placeOf } from '@/lib/profileDifference'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import type { FieldChange } from '@/lib/shippedOffer'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Dialog } from '@/components/AppDialog'
import { LineDiff } from '@/components/LineDiff'
import { Loaded } from '@/components/Loaded'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { SpaceGlyph } from '@/features/spaces/look'

/** What stands for the styles among the things picked. */
const STYLES = 'styles:'

/**
 * Renew a type from the open space (v1.40, ADR 0212): what the space has
 * otherwise than the type, each thing with a tick, and what the renewal will
 * be to every space made of it. Nothing is written until the button: and the
 * spaces take it as each is opened, their owner's words left as they are.
 */
export function RenewTypeDialog({ id, onClose }: { id: string; onClose: () => void }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const space = useQuery(queries.currentSpace()).data?.space
  const renewal = useQuery(queries.spaceTypeRenewal(id))
  // What was unticked: whatever arrives with the answer goes in unless said.
  const [left, setLeft] = useState<ReadonlySet<string>>(new Set())
  const renew = useAppMutation({
    mutationFn: ({ picked, styles }: { picked: string[]; styles: boolean }) =>
      renewSpaceType(id, picked, styles),
    refresh: refresh.spaceTypes,
    failure: 'spaces.renew.failed',
    onSuccess: (renewed) => {
      offerOwn(client, t('spaces.renew.done', { name: renewed.name }), () => takeBackSpaceType(id))
      onClose()
    },
  })

  const all = renewal.data === undefined ? [] : offered(renewal.data)
  const picked = all.filter((one) => !left.has(one))
  const name = renewal.data?.type.name ?? ''

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={t('spaces.renew.title', { name })}
      description={
        renewal.data &&
        t('spaces.renew.from', {
          count: all.length,
          space: space?.name ?? '',
          day: formatMoment(renewal.data.type.updated_at),
        })
      }
      size="xl"
      footer={
        <Button
          variant="primary"
          disabled={picked.length === 0 || renew.isPending}
          onClick={() =>
            renew.mutate({
              picked: picked.filter((one) => one !== STYLES),
              styles: picked.includes(STYLES),
            })
          }
        >
          {t('spaces.renew.confirm')}
        </Button>
      }
    >
      <Loaded query={renewal}>
        {(read) =>
          all.length === 0 ? (
            <p className="text-sm text-dim">{t('spaces.renew.nothing')}</p>
          ) : (
            <div className="grid gap-5 sm:grid-cols-[minmax(0,1fr)_16rem]">
              <WhatGoesIn
                renewal={read}
                left={left}
                onToggle={(one, on) =>
                  setLeft((was) => {
                    const next = new Set(was)
                    if (on) next.delete(one)
                    else next.add(one)
                    return next
                  })
                }
                onAll={(on) => setLeft(new Set(on ? [] : all))}
                whole={picked.length > 0}
              />
              <MadeOfIt spaces={read.spaces} />
            </div>
          )
        }
      </Loaded>
    </Dialog>
  )
}

/** Everything a renewal offers, by the names it is ticked under. */
const offered = (renewal: TypeRenewal): string[] => [
  ...renewal.changes.map((one) => one.id),
  ...(renewal.styles.changed ? [STYLES] : []),
]

function WhatGoesIn({
  renewal,
  left,
  onToggle,
  onAll,
  whole,
}: {
  renewal: TypeRenewal
  left: ReadonlySet<string>
  onToggle: (one: string, on: boolean) => void
  onAll: (on: boolean) => void
  /** Something is ticked: the button takes the ticks off. */
  whole: boolean
}) {
  const { t } = useTranslation()
  const { styles } = renewal
  return (
    <section className="flex min-w-0 flex-col gap-2" aria-label={t('spaces.renew.goesIn')}>
      <div className="flex items-center gap-2">
        <h3 className="caption flex-1">{t('spaces.renew.goesIn')}</h3>
        <Button variant="ghost" size="sm" onClick={() => onAll(!whole)}>
          {t(whole ? 'spaces.renew.none' : 'spaces.renew.all')}
        </Button>
      </div>
      <ul className="flex flex-col divide-y divide-line rounded-lg border border-line">
        {renewal.changes.map((one) => (
          <Difference
            key={one.id}
            one={one}
            on={!left.has(one.id)}
            onToggle={(on) => onToggle(one.id, on)}
          />
        ))}
        {styles.changed && (
          <Row
            how={styles.was === 0 ? 'added' : 'changed'}
            on={!left.has(STYLES)}
            onToggle={(on) => onToggle(STYLES, on)}
            title={t('spaces.renew.styles', { count: styles.count })}
            detail={styles.of.map((one) => `${sayLabel(one.label)}: ${one.count}`).join(', ')}
          />
        )}
      </ul>
      {styles.changed && (
        <p className="text-xs text-dim">
          {styles.bytes > 0
            ? t('spaces.renew.stylesHint', { size: formatBytes(styles.bytes) })
            : t('spaces.renew.stylesHintBare')}
        </p>
      )}
    </section>
  )
}

const SIGNS = { added: '+', changed: '~', removed: '−', moved: '↕' } as const
const TONES = {
  added: 'text-good',
  changed: 'text-accent',
  removed: 'text-bad',
  moved: 'text-accent',
} as const

function Row({
  how,
  on,
  onToggle,
  title,
  detail,
  children,
}: {
  how: keyof typeof SIGNS
  on: boolean
  onToggle: (on: boolean) => void
  title: string
  detail?: string
  children?: ReactNode
}) {
  return (
    <li className="flex flex-col gap-1 px-3 py-2">
      <Checkbox checked={on} onCheckedChange={onToggle}>
        <span className="flex gap-2">
          <span aria-hidden className={cn('w-2.5 shrink-0 font-mono font-semibold', TONES[how])}>
            {SIGNS[how]}
          </span>
          <span className="flex min-w-0 flex-col">
            <span className="text-sm font-medium">{title}</span>
            {detail !== undefined && detail !== '' && (
              <span className="text-xs text-dim">{detail}</span>
            )}
          </span>
        </span>
      </Checkbox>
      {children}
    </li>
  )
}

function Difference({
  one,
  on,
  onToggle,
}: {
  one: ProfileDifference
  on: boolean
  onToggle: (on: boolean) => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const [open, setOpen] = useState(false)
  const { list, of } = placeOf(one.collection, [config])
  const word = t(`settings.shipped.list.${list || one.key}`, { defaultValue: list || one.key })
  const fields = fieldsOf(one)
  const long = fields.filter((field) => field.long)

  const title =
    one.how === 'moved'
      ? t('spaces.renew.order', { list: word })
      : one.collection === ''
        ? word
        : t('spaces.renew.named', { list: word, name: calledIn(one) })
  const said = [
    of.join(' · '),
    one.how === 'added' && one.after !== null
      ? t('spaces.renew.after', { name: sayLabel(one.after) })
      : '',
    one.how === 'removed' ? t('spaces.renew.removed') : '',
    ...fields.map((field) => wordsOf(field, t)),
  ].filter((part) => part !== '')

  return (
    <Row how={one.how} on={on} onToggle={onToggle} title={title} detail={said.join(' · ')}>
      {long.length > 0 && (
        <div className="flex flex-col gap-2 pl-10">
          <Button
            variant="link"
            size="sm"
            className="self-start"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {t(open ? 'spaces.renew.hideText' : 'spaces.renew.showText')}
          </Button>
          {open &&
            long.map((field) => (
              <LineDiff key={field.field} was={field.mine} becomes={field.standard} />
            ))}
        </div>
      )}
    </Row>
  )
}

/** The longest value told beside the one it was: past it, that it changed. */
const SHORT = 32

function wordsOf(field: FieldChange, t: ReturnType<typeof useTranslation>['t']): string {
  const word = t(`settings.shipped.field.${field.field}`, { defaultValue: field.field })
  if (field.long) return t('spaces.renew.lines', { field: word, count: linesOf(field) })
  if (field.mine.length > SHORT || field.standard.length > SHORT) {
    return t('spaces.renew.otherwise', { field: word })
  }
  return t('spaces.renew.became', {
    field: word,
    was: field.mine === '' ? '—' : field.mine,
    now: field.standard === '' ? '—' : field.standard,
  })
}

/** The spaces that follow the type, and what the renewal is to each. */
function MadeOfIt({ spaces }: { spaces: readonly SpaceOfType[] }) {
  const { t } = useTranslation()
  return (
    <section className="flex min-w-0 flex-col gap-2" aria-label={t('spaces.renew.madeOfIt')}>
      <h3 className="caption">{t('spaces.renew.madeOfIt')}</h3>
      {spaces.length === 0 ? (
        <p className="text-xs text-dim">{t('spaces.renew.noSpaces')}</p>
      ) : (
        <>
          <ul className="flex flex-col gap-2">
            {spaces.map((space) => (
              <li key={space.id} className="flex items-center gap-2">
                <SpaceGlyph space={space} />
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="truncate text-sm font-medium" title={space.name}>
                    {space.name}
                  </span>
                  <span className="text-xs text-dim">
                    {t('spaces.renew.own', { count: space.own })}
                  </span>
                </span>
                {space.open ? (
                  <Badge>{t('spaces.renew.here')}</Badge>
                ) : space.pinned ? (
                  <Badge variant="soft">{t('spaces.renew.pinned')}</Badge>
                ) : (
                  <Badge variant="good">{t('spaces.renew.willRenew')}</Badge>
                )}
              </li>
            ))}
          </ul>
          <p className="text-xs text-dim">{t('spaces.renew.spacesHint')}</p>
        </>
      )}
    </section>
  )
}
