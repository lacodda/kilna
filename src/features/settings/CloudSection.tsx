import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { CloudDownload, CloudSync, CloudUpload, RotateCcw, X } from 'lucide-react'
import { cloudCancel, cloudRetry, cloudSendEverything, cloudTakeStock } from '@/lib/api/cloud'
import type { CloudConfig, CopiesConfig, Freed, Stock, Transfer } from '@/lib/api/types'
import i18n from '@/i18n'
import { humanError } from '@/lib/errors'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useProfile } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Progress } from '@/components/ui/progress'
import { Radio, RadioGroup } from '@/components/ui/radio-group'
import { Section } from '@/features/cover/Section'
import { Choice, Row } from '@/features/settings/FieldRow'
import { OffloadRules } from '@/features/settings/StorageSection'

/** How many transfers the queue lists before it counts the rest. */
const LISTED = 20

const NONE = ''

/**
 * Where in a cloud the space keeps its files (v0.193, ADR 0113): the storage
 * plugin, the folder, and what a file freed on the disk becomes - the
 * profile's, saved with it from the bar at the foot of the pane. Below, what
 * is done with them: the cloud's files taken as they are, everything not
 * there sent up, and the queue of what goes, one file at a time.
 */
export function CloudSection({
  cloud,
  raw,
  onChange,
}: {
  cloud: CloudConfig | undefined
  /** The space's folder for raw files: what a new rule frees. */
  raw: string
  onChange: (cloud: CloudConfig) => void
}) {
  const { t } = useTranslation()
  const storages = useQuery(queries.cloudStorages()).data ?? []
  // What is done goes to the place saved, not the one being typed.
  const saved = useProfile().config.files?.cloud
  const ready =
    saved?.plugin !== undefined &&
    saved.plugin !== '' &&
    saved.folder.replaceAll('/', '').trim() !== '' &&
    sameCloud(saved, cloud)
  const [stock, setStock] = useState<Stock | null>(null)

  const take = useAppMutation({
    mutationFn: () => cloudTakeStock(i18n.language),
    failure: 'cloudSettings.takeFailed',
    refresh: [['assets']],
    onSuccess: setStock,
  })
  const everything = useAppMutation({
    mutationFn: () => cloudSendEverything(i18n.language),
    failure: 'cloudSettings.everythingFailed',
    refresh: [keys.cloudTransfers],
    onSuccess: (asked) =>
      asked.count === 0
        ? say.ok(t('cloudSettings.everythingThere'))
        : say.ok(
            t('cloud.askedUp', { count: asked.count, size: formatBytes(asked.bytes) }),
            t('cloudSettings.everythingHint'),
          ),
  })

  if (cloud === undefined) return null
  const change = (patch: Partial<CloudConfig>) => onChange({ ...cloud, ...patch })
  const known = storages.some((one) => one.executable === cloud.plugin)

  return (
    <Section id="files.cloud" title={t('cloudSettings.title')} hint={t('cloudSettings.hint')}>
      <Row label={t('cloudSettings.plugin')}>
        <Select
          aria-label={t('cloudSettings.plugin')}
          className="w-72"
          value={cloud.plugin ?? NONE}
          placeholder={t('cloudSettings.none')}
          options={[
            ...storages.map((one) => ({
              value: one.executable,
              label: !one.usable
                ? t('cloudSettings.unusable', { service: one.service })
                : !one.enabled
                  ? t('cloudSettings.turnedOff', { service: one.service })
                  : one.service,
            })),
            // A plugin the profile names that this machine lacks, kept
            // chosen and said to be missing - not quietly dropped.
            ...(cloud.plugin !== undefined && cloud.plugin !== NONE && !known
              ? [
                  {
                    value: cloud.plugin,
                    label: t('cloudSettings.missing', { plugin: cloud.plugin }),
                  },
                ]
              : []),
          ]}
          onChange={(next) => change({ plugin: next === NONE ? undefined : next })}
        />
      </Row>
      {storages.length === 0 && <p className="text-xs text-dim">{t('cloudSettings.noPlugin')}</p>}
      <Row label={t('cloudSettings.folder')}>
        <Input
          aria-label={t('cloudSettings.folder')}
          className="w-72 font-mono"
          value={cloud.folder}
          placeholder={t('cloudSettings.folderPlaceholder')}
          onChange={(event) => change({ folder: event.target.value })}
        />
      </Row>
      <p className="text-xs text-dim">{t('cloudSettings.folderHint')}</p>
      <p className="pt-2 text-xs text-dim">{t('cloudSettings.freed')}</p>
      <RadioGroup
        aria-label={t('cloudSettings.freed')}
        value={cloud.freed}
        onValueChange={(value) => change({ freed: value as Freed })}
      >
        {(['recycleBin', 'delete'] as const).map((way) => (
          <Radio key={way} value={way}>
            <Choice
              label={t(`cloudSettings.freedAs.${way}`)}
              hint={t(`cloudSettings.freedAs.${way}Hint`)}
            />
          </Radio>
        ))}
      </RadioGroup>
      <p className="pt-2 text-xs text-dim">{t('storage.rules.title')}</p>
      <OffloadRules cloud={cloud} raw={raw} onChange={change} />
      <CopiesKept copies={cloud.copies} onChange={(copies) => change({ copies })} />

      <div className="flex flex-col gap-2 pt-2">
        {ready ? (
          <div className="flex flex-wrap items-center gap-2">
            <Button
              size="sm"
              variant="soft"
              disabled={take.isPending}
              onClick={() => take.mutate()}
            >
              <CloudDownload aria-hidden />
              {take.isPending ? t('cloudSettings.taking') : t('cloudSettings.take')}
            </Button>
            <Button size="sm" disabled={everything.isPending} onClick={() => everything.mutate()}>
              <CloudUpload aria-hidden />
              {t('cloudSettings.everything')}
            </Button>
          </div>
        ) : (
          <p className="text-xs text-dim">
            {saved?.plugin === undefined || !sameCloud(saved, cloud)
              ? t('cloudSettings.saveFirst')
              : t('cloudSettings.noFolder')}
          </p>
        )}
        <p className="text-xs text-dim">{t('cloudSettings.takeHint')}</p>
        {stock !== null && <StockSaid stock={stock} />}
        {ready && <CloudQueue />}
      </div>
    </Section>
  )
}

/** How many days the cloud may keep a copy, offered; 0 keeps every one. */
const COPY_DAYS = [7, 30, 90, 365, 0]

/**
 * How the space's copies are kept once it has a cloud (v0.222, ADR 0123):
 * how many of the newest stay on this disk, and how long the cloud keeps
 * the rest. The newest few stay in the cloud whatever their age.
 */
function CopiesKept({
  copies,
  onChange,
}: {
  copies: CopiesConfig
  onChange: (copies: CopiesConfig) => void
}) {
  const { t } = useTranslation()
  const days = COPY_DAYS.includes(copies.days) ? COPY_DAYS : [...COPY_DAYS, copies.days]
  return (
    <>
      <p className="pt-2 text-xs text-dim">{t('cloudSettings.copies')}</p>
      <Row label={t('cloudSettings.copiesOnDisk')}>
        <Select
          aria-label={t('cloudSettings.copiesOnDisk')}
          className="w-72"
          value={String(copies.onDisk)}
          options={[1, 2, 3].map((count) => ({
            value: String(count),
            label: t('cloudSettings.copiesOnDiskCount', { count }),
          }))}
          onChange={(next) => onChange({ ...copies, onDisk: Number(next) })}
        />
      </Row>
      <Row label={t('cloudSettings.copiesDays')}>
        <Select
          aria-label={t('cloudSettings.copiesDays')}
          className="w-72"
          value={String(copies.days)}
          options={days.map((count) => ({
            value: String(count),
            label:
              count === 0
                ? t('cloudSettings.copiesDaysAll')
                : t('cloudSettings.copiesDaysCount', { count }),
          }))}
          onChange={(next) => onChange({ ...copies, days: Number(next) })}
        />
      </Row>
      <p className="text-xs text-dim">{t('cloudSettings.copiesHint')}</p>
    </>
  )
}

/** Whether the place typed is the place saved. */
function sameCloud(a: CloudConfig | undefined, b: CloudConfig | undefined): boolean {
  return (
    (a?.plugin ?? NONE) === (b?.plugin ?? NONE) &&
    (a?.folder ?? '') === (b?.folder ?? '') &&
    a?.freed === b?.freed
  )
}

/** What taking the cloud's files found: matched, only there, changed, and
 *  what the cloud holds of nothing under the media folder. */
function StockSaid({ stock }: { stock: Stock }) {
  const { t } = useTranslation()
  return (
    <div role="status" className="flex flex-col gap-1 text-xs">
      <p className="text-text">
        {t('cloudSettings.stock', {
          matched: stock.matched,
          onlyThere: stock.only_there,
          changed: stock.changed.length,
        })}
      </p>
      {stock.changed.length > 0 && (
        <p className="text-dim">
          {t('cloudSettings.stockChanged', { paths: stock.changed.slice(0, 5).join(', ') })}
        </p>
      )}
      {stock.lost.length > 0 && (
        <p className="text-dim">
          {t('cloudSettings.stockLost', {
            count: stock.lost.length,
            paths: stock.lost.slice(0, 5).join(', '),
          })}
        </p>
      )}
    </div>
  )
}

/**
 * What goes to the cloud and comes back, in the order it goes: the file in
 * hand and how far along, what waits, what failed and why. It survives a
 * restart - the queue is the space's - and goes on by itself.
 */
function CloudQueue() {
  const { t } = useTranslation()
  const transfers = useQuery(queries.cloudTransfers()).data ?? []
  const stop = useAppMutation({
    mutationFn: cloudCancel,
    failure: 'cloud.cancelFailed',
    refresh: [keys.cloudTransfers],
  })
  const retry = useAppMutation({
    mutationFn: cloudRetry,
    failure: 'cloud.retryFailed',
    refresh: [keys.cloudTransfers],
  })
  if (transfers.length === 0) {
    return <p className="text-xs text-dim">{t('cloudSettings.queueEmpty')}</p>
  }
  const failed = transfers.filter((one) => one.state === 'failed').length
  const waiting = transfers.filter((one) => one.state !== 'failed')
  const bytes = waiting.reduce((sum, one) => sum + one.size, 0)
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-2 text-xs">
        <span className="text-text">
          {t('cloudSettings.queue', { count: waiting.length, size: formatBytes(bytes) })}
        </span>
        {failed > 0 && (
          <Button
            size="xs"
            variant="ghost"
            disabled={retry.isPending}
            onClick={() => retry.mutate()}
          >
            <RotateCcw aria-hidden />
            {t('cloudSettings.retry', { count: failed })}
          </Button>
        )}
      </div>
      <ul className="flex flex-col gap-1" aria-label={t('cloudSettings.queueLabel')}>
        {transfers.slice(0, LISTED).map((transfer) => (
          <TransferLine
            key={transfer.id}
            transfer={transfer}
            onStop={() => stop.mutate(transfer.id)}
          />
        ))}
      </ul>
      {transfers.length > LISTED && (
        <p className="text-xs text-faint">
          {t('cloudSettings.more', { count: transfers.length - LISTED })}
        </p>
      )}
    </div>
  )
}

/** What stopping a transfer says it does, by which way it goes. */
const STOP = {
  up: 'cloud.menu.stopUp',
  down: 'cloud.menu.stopDown',
  move: 'cloud.menu.stopMove',
  // A replacement called off sends nothing, and the copy it was to replace
  // stays where it is (v0.260).
  replace: 'cloud.menu.stopUp',
} as const

function TransferLine({ transfer, onStop }: { transfer: Transfer; onStop: () => void }) {
  const { t } = useTranslation()
  const name = transfer.written.slice(transfer.written.lastIndexOf('/') + 1)
  const Icon = {
    up: CloudUpload,
    down: CloudDownload,
    move: CloudSync,
    replace: CloudUpload,
  }[transfer.direction]
  // A move says where its copy comes from, as well as where it goes (v0.257);
  // a replacement, the copy it takes the place of (v0.260).
  const steps =
    transfer.moved_from === undefined
      ? transfer.written
      : `${transfer.moved_from} → ${transfer.written}`
  return (
    <li className="flex min-w-0 flex-col gap-1 rounded-md border border-line px-2 py-1.5 text-xs">
      <span className="flex min-w-0 items-center gap-2">
        <Icon aria-hidden className="size-3.5 shrink-0 text-faint" />
        <span className="min-w-0 truncate font-mono" title={steps}>
          {name}
        </span>
        <span className="shrink-0 text-faint">
          {t(`cloudSettings.state.${transfer.state}`)}
          {transfer.free && ` · ${t('cloudSettings.freeing')}`}
        </span>
        <span className="ml-auto shrink-0 font-mono text-faint tabular-nums">
          {formatBytes(transfer.size)}
        </span>
        {/* A move under way is a moment's work, and is not stopped. */}
        {!(transfer.direction === 'move' && transfer.state === 'running') && (
          <Button
            size="icon-xs"
            variant="icon"
            title={t(STOP[transfer.direction])}
            aria-label={t(STOP[transfer.direction])}
            onClick={onStop}
          >
            <X aria-hidden />
          </Button>
        )}
      </span>
      {transfer.state === 'running' && (
        <Progress
          size="sm"
          label={t('cloudSettings.progress', { name })}
          value={transfer.share === undefined ? null : transfer.share * 100}
        />
      )}
      {transfer.state === 'failed' && (
        <span className="text-bad">{humanError(transfer.error)}</span>
      )}
    </li>
  )
}
