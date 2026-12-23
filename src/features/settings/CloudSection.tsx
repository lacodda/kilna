import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from 'react-router'
import { CloudDownload, CloudUpload, FolderOpen, PlugZap } from 'lucide-react'
import { cloudCheck, cloudSendEverything, cloudTakeStock } from '@/lib/api/cloud'
import type { CloudConfig, CopiesConfig, Freed, Stock, StorageOffer } from '@/lib/api/types'
import i18n from '@/i18n'
import { formatBytes } from '@/lib/format'
import { openExternal } from '@/lib/link'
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
  const chosen = storages.find(
    (one) => one.executable === cloud.plugin && one.usable && one.enabled,
  )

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
      <OtherStorages installed={storages.map((one) => one.executable)} />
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
      {chosen !== undefined && (
        <CloudCheck
          key={`${chosen.executable} ${cloud.folder}`}
          storage={chosen}
          folder={cloud.folder}
        />
      )}
      {saved?.plugin !== undefined && !samePlace(saved, cloud) && <LeftBehind />}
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

/** The storage plugins kilna's own authors keep, offered to a machine that
 *  lacks them (v1.26). Any other is found once it is put beside kilna. */
const STORAGES = [
  { executable: 'kilna-plugin-mega', service: 'MEGA' },
  { executable: 'kilna-plugin-s3', service: 'S3' },
  { executable: 'kilna-plugin-webdav', service: 'WebDAV' },
  { executable: 'kilna-plugin-rclone', service: 'rclone' },
] as const

/** Where else files can be kept: what is not on this machine yet, each with
 *  what it is and the page it is installed from. */
function OtherStorages({ installed }: { installed: string[] }) {
  const { t } = useTranslation()
  const others = STORAGES.filter((one) => !installed.includes(one.executable))
  if (others.length === 0) return null
  return (
    <div className="flex flex-col items-start gap-1 text-xs text-dim">
      <p>{t(installed.length === 0 ? 'cloudSettings.noPlugin' : 'cloudSettings.morePlugins')}</p>
      <ul className="flex flex-col gap-1">
        {others.map(({ executable, service }) => (
          <li key={executable} className="flex flex-wrap items-baseline gap-x-2">
            <Button
              size="xs"
              variant="link"
              onClick={() => void openExternal(`https://github.com/lacodda/${executable}`)}
            >
              {service}
            </Button>
            <span>{t(`cloudSettings.storages.${executable}`)}</span>
          </li>
        ))}
      </ul>
    </div>
  )
}

/** Asks the chosen storage for the folder as it is typed, so that a wrong key
 *  or address shows here and not by the first file sent (v1.26). */
function CloudCheck({ storage, folder }: { storage: StorageOffer; folder: string }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { service } = storage
  const [there, setThere] = useState<boolean | null>(null)
  const check = useAppMutation({
    mutationFn: () => cloudCheck(storage.executable, folder, i18n.language),
    failure: 'cloudSettings.checkFailed',
    onSuccess: setThere,
  })
  return (
    <div className="flex flex-wrap items-center gap-2 text-xs">
      <Button
        size="sm"
        disabled={check.isPending}
        onClick={() => {
          setThere(null)
          check.mutate()
        }}
      >
        <PlugZap aria-hidden />
        {check.isPending ? t('cloudSettings.checking') : t('cloudSettings.check')}
      </Button>
      <Button size="sm" variant="ghost" onClick={() => void navigate('/settings/plugins')}>
        {t('cloudSettings.pluginSettings', { service })}
      </Button>
      {there !== null && (
        <p role="status" className="text-text">
          {t(there ? 'cloudSettings.answersThere' : 'cloudSettings.answersNew', { service })}
        </p>
      )}
    </div>
  )
}

/** Said before the space is set to another cloud: what only the present one
 *  holds stays there, and kilna carries nothing between them (v1.26). */
function LeftBehind() {
  const { t } = useTranslation()
  const count = useQuery(queries.cloudOnlyThere()).data ?? 0
  if (count === 0) return null
  return (
    <p role="status" className="text-xs text-warn">
      {t('cloudSettings.leftBehind', { count })}
    </p>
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

/** Whether two settings name one storage and one folder in it. */
function samePlace(a: CloudConfig | undefined, b: CloudConfig | undefined): boolean {
  return (a?.plugin ?? NONE) === (b?.plugin ?? NONE) && (a?.folder ?? '') === (b?.folder ?? '')
}

/** Whether the place typed is the place saved. */
function sameCloud(a: CloudConfig | undefined, b: CloudConfig | undefined): boolean {
  return samePlace(a, b) && a?.freed === b?.freed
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
