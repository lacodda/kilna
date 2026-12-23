import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from 'react-router'
import { CloudDownload, CloudUpload, FolderOpen } from 'lucide-react'
import { cloudSendEverything, cloudTakeStock } from '@/lib/api/cloud'
import type { CloudConfig, CopiesConfig, Freed, Stock } from '@/lib/api/types'
import i18n from '@/i18n'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useProfile } from '@/lib/useProfile'
import { Select } from '@/components/AppSelect'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Radio, RadioGroup } from '@/components/ui/radio-group'
import { Section } from '@/features/cover/Section'
import { CloudQueue } from '@/features/cloud/CloudQueue'
import { Choice, Row } from '@/features/settings/FieldRow'
import { OffloadRules } from '@/features/settings/StorageSection'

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
  const navigate = useNavigate()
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
            {/* What taking stock found outside the works' folders (v0.262). */}
            <Button size="sm" variant="ghost" onClick={() => void navigate('/cloud')}>
              <FolderOpen aria-hidden />
              {t('cloudOutside.open')}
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
        <Checkbox checked={cloud.sendNew} onCheckedChange={(sendNew) => change({ sendNew })}>
          {t('cloudSettings.sendNew')}
        </Checkbox>
        <p className="text-xs text-dim">{t('cloudSettings.sendNewHint')}</p>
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
      {stock.tidied > 0 && (
        <p className="text-dim">{t('cloudSettings.stockTidied', { count: stock.tidied })}</p>
      )}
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
