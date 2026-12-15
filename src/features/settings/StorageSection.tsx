import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { CloudUpload, Plus, RefreshCw, X } from 'lucide-react'
import type { TFunction } from 'i18next'
import type { CloudConfig, FileStorage, Label, OffloadRule } from '@/lib/api/types'
import i18n from '@/i18n'
import { freeFiles } from '@/lib/cloud'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { allOf, labelOf, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { NumberField } from '@/components/ui/number-field'
import { TagInput } from '@/components/ui/tag-input'
import { Section } from '@/features/cover/Section'

/** The days a new rule waits, and the longest a rule may name. */
const FIRST_DAYS = 30
const MOST_DAYS = 3650

/** How many files of a work the proposal lists before it counts the rest. */
const LISTED = 6

/*
 * What the space's files take, and what the cloud could take off the disk
 * (v0.201, task 3205-3207).
 *
 * The rules are the profile's, edited with the cloud's place; what they would
 * free is read here, from the rules saved, on asking - reading it opens every
 * work's folder, which is seconds on a large space, and no transfer is a
 * reason to read it again by itself.
 */

/**
 * The rules the cloud frees the disk by: which works, how long after they
 * went out, which of their folders. Edited in the profile's draft with the
 * rest of the cloud's settings.
 */
export function OffloadRules({
  cloud,
  raw,
  onChange,
}: {
  cloud: CloudConfig
  /** The space's folder for raw files: what a new rule frees. */
  raw: string
  onChange: (patch: Partial<CloudConfig>) => void
}) {
  const { t } = useTranslation()
  const { config } = useProfile()
  const statuses = allOf(config, 'statuses')
  const rules = cloud.rules
  const put = (index: number, patch: Partial<OffloadRule>) =>
    onChange({ rules: rules.map((rule, at) => (at === index ? { ...rule, ...patch } : rule)) })
  const fresh: OffloadRule = {
    statuses: [],
    after_days: FIRST_DAYS,
    folders: raw.trim() === '' ? [] : [raw.trim()],
  }

  return (
    <div className="flex flex-col gap-2 pt-2">
      <p className="text-xs text-dim">{t('storage.rules.hint')}</p>
      {rules.length > 0 && (
        <ol className="flex flex-col gap-2" aria-label={t('storage.rules.title')}>
          {rules.map((rule, index) => (
            <li
              key={index}
              className="flex flex-col gap-2 rounded-md border border-line px-3 py-2 text-xs"
            >
              <div className="flex items-start gap-2">
                <span className="min-w-0 flex-1 text-text">{ruleInWords(rule, statuses, t)}</span>
                <Button
                  size="icon-xs"
                  variant="icon"
                  title={t('storage.rules.remove')}
                  aria-label={t('storage.rules.remove')}
                  onClick={() => onChange({ rules: rules.filter((_, at) => at !== index) })}
                >
                  <X aria-hidden />
                </Button>
              </div>
              <fieldset className="flex flex-wrap gap-x-3 gap-y-1">
                <legend className="pb-1 text-dim">{t('storage.rules.statuses')}</legend>
                {statuses.map((status) => (
                  <Checkbox
                    key={status.key}
                    checked={rule.statuses.includes(status.key)}
                    onCheckedChange={(on) =>
                      put(index, {
                        statuses: on
                          ? [...rule.statuses, status.key]
                          : rule.statuses.filter((key) => key !== status.key),
                      })
                    }
                  >
                    {labelOf(statuses, status.key)}
                  </Checkbox>
                ))}
              </fieldset>
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-dim">{t('storage.rules.after')}</span>
                <span className="w-28">
                  <NumberField
                    min={0}
                    max={MOST_DAYS}
                    step={1}
                    value={rule.after_days}
                    onValueChange={(days) =>
                      put(index, {
                        after_days: Math.min(MOST_DAYS, Math.max(0, Math.round(days ?? 0))),
                      })
                    }
                    aria-label={t('storage.rules.after')}
                  />
                </span>
                <span className="text-dim">{t('storage.rules.days')}</span>
              </div>
              <TagInput
                size="sm"
                aria-label={t('storage.rules.folders')}
                value={rule.folders}
                placeholder={t('storage.rules.foldersPlaceholder')}
                removeLabel={(tag) => t('storage.rules.folderRemove', { tag })}
                onValueChange={(folders) => put(index, { folders })}
              />
            </li>
          ))}
        </ol>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button size="sm" variant="ghost" onClick={() => onChange({ rules: [...rules, fresh] })}>
          <Plus aria-hidden />
          {t('storage.rules.add')}
        </Button>
        <Checkbox
          checked={cloud.automatic}
          disabled={rules.length === 0}
          onCheckedChange={(automatic) => onChange({ automatic })}
        >
          {t('storage.rules.automatic')}
        </Checkbox>
      </div>
    </div>
  )
}

/** A rule as a sentence: "Released, 30 days after going out: raw, v*". */
function ruleInWords(
  rule: OffloadRule,
  statuses: { key: string; label: Label }[],
  t: TFunction,
): string {
  const which =
    rule.statuses.length === 0
      ? t('storage.rules.anyStatus')
      : rule.statuses.map((key) => labelOf(statuses, key)).join(', ')
  const where = rule.folders.length === 0 ? t('storage.rules.everyFolder') : rule.folders.join(', ')
  return t('storage.rules.said', { which, count: rule.after_days, where })
}

/**
 * What the space's files take on this disk and in the cloud, the works that
 * take the most, and what the rules would free now - with the press that
 * frees it.
 */
export function StorageSection() {
  const { t } = useTranslation()
  const read = useQuery(queries.fileStorage())
  const storage = read.data
  const [shown, setShown] = useState(false)

  return (
    <Section id="files.storage" title={t('storage.title')} hint={t('storage.hint')}>
      <div className="flex flex-wrap items-center gap-2">
        <Button
          size="sm"
          variant="soft"
          disabled={read.isFetching}
          onClick={() => void read.refetch()}
        >
          <RefreshCw aria-hidden className={read.isFetching ? 'animate-spin' : undefined} />
          {read.isFetching ? t('storage.reading') : t('storage.readAgain')}
        </Button>
        <span className="text-xs text-dim">{t('storage.readHint')}</span>
      </div>
      {read.isError && <p className="text-xs text-bad">{t('storage.failed')}</p>}
      {storage !== undefined &&
        (storage.root ? (
          <div className="flex flex-col gap-3 pt-1">
            <Figures storage={storage} />
            <Heaviest storage={storage} />
            <Proposal storage={storage} shown={shown} onShow={() => setShown(!shown)} />
          </div>
        ) : (
          <p className="text-xs text-dim">{t('storage.noRoot')}</p>
        ))}
    </Section>
  )
}

/** The space's files in four figures: here, sent, only in the cloud, and
 *  the disk they are on. */
function Figures({ storage }: { storage: FileStorage }) {
  const { t } = useTranslation()
  const lines = [
    { key: 'here', tally: storage.here },
    { key: 'up', tally: storage.up },
    { key: 'onlyThere', tally: storage.only_there },
  ] as const
  return (
    <dl
      className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs"
      aria-label={t('storage.figures')}
    >
      {lines.map(({ key, tally }) => (
        <div key={key} className="contents">
          <dt className="text-dim">{t(`storage.tally.${key}`)}</dt>
          <dd className="font-mono text-text tabular-nums">
            {t('storage.files', { count: tally.files, size: formatBytes(tally.bytes) })}
          </dd>
        </div>
      ))}
      {storage.disk !== null && (
        <div className="contents">
          <dt className="text-dim">{t('storage.tally.disk')}</dt>
          <dd className="font-mono text-text tabular-nums">
            {t('storage.disk', {
              free: formatBytes(storage.disk.free),
              total: formatBytes(storage.disk.total),
            })}
          </dd>
        </div>
      )}
    </dl>
  )
}

/** The works whose files take the most of the disk, each a way to its Files. */
function Heaviest({ storage }: { storage: FileStorage }) {
  const { t } = useTranslation()
  const { config } = useProfile()
  if (storage.heaviest.length === 0) return null
  const kinds = config.work_kinds.map((kind) => ({ key: kind.key, label: kind.label }))
  return (
    <div className="flex flex-col gap-1">
      <h4 className="text-xs font-medium text-text">{t('storage.heaviest')}</h4>
      <ul className="flex flex-col" aria-label={t('storage.heaviest')}>
        {storage.heaviest.map((work) => (
          <li key={work.work_id} className="flex min-w-0 items-center gap-2 py-0.5 text-xs">
            <Link
              to={`/works/${work.work_id}/files`}
              className="min-w-0 truncate text-text underline-offset-2 hover:underline focus-visible:underline"
              title={work.title}
            >
              {work.title}
            </Link>
            <span className="shrink-0 text-faint">{labelOf(kinds, work.kind)}</span>
            {work.only_there.files > 0 && (
              <span className="shrink-0 text-dim">
                {t('storage.alsoThere', { size: formatBytes(work.only_there.bytes) })}
              </span>
            )}
            <span className="ml-auto shrink-0 font-mono text-text tabular-nums">
              {formatBytes(work.here.bytes)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  )
}

/** What the rules would free now, and the press that sends it up and frees
 *  the disk of it. */
function Proposal({
  storage,
  shown,
  onShow,
}: {
  storage: FileStorage
  shown: boolean
  onShow: () => void
}) {
  const { t } = useTranslation()
  const cloud = useProfile().config.files?.cloud
  const free = useAppMutation({
    mutationFn: (paths: string[]) => freeFiles(paths, i18n.language),
    failure: 'storage.freeFailed',
    refresh: [keys.cloudTransfers, keys.fileStorage, ['assets']],
    onSuccess: (asked) =>
      say.ok(
        t('storage.freeing', { count: asked.count, size: formatBytes(asked.bytes) }),
        t('storage.freeingHint'),
      ),
  })
  const offload = storage.offload

  if (cloud?.plugin === undefined || cloud.rules.length === 0) {
    return <p className="text-xs text-dim">{t('storage.noRules')}</p>
  }
  if (offload.works.length === 0) {
    return <p className="text-xs text-dim">{t('storage.nothingToFree')}</p>
  }
  const paths = offload.works.flatMap((work) => work.files.map((file) => file.path))
  return (
    <div className="flex flex-col gap-2">
      <p className="text-xs text-text" role="status">
        {t('storage.proposal', {
          count: offload.works.length,
          size: formatBytes(offload.total.bytes),
          send: formatBytes(offload.to_send.bytes),
        })}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant="ghost" aria-expanded={shown} onClick={onShow}>
          {shown ? t('storage.hideWhat') : t('storage.showWhat')}
        </Button>
        <Button size="sm" disabled={free.isPending} onClick={() => free.mutate(paths)}>
          <CloudUpload aria-hidden />
          {t('storage.freeNow', { size: formatBytes(offload.total.bytes) })}
        </Button>
      </div>
      <p className="text-xs text-dim">
        {cloud.freed === 'delete' ? t('storage.freedDeleted') : t('storage.freedRecycled')}
      </p>
      {shown && (
        <ul className="flex flex-col gap-2" aria-label={t('storage.what')}>
          {offload.works.map((work) => (
            <li key={work.work_id} className="flex flex-col gap-0.5 text-xs">
              <Link
                to={`/works/${work.work_id}/files`}
                className="min-w-0 truncate font-medium text-text underline-offset-2 hover:underline focus-visible:underline"
              >
                {work.title}
              </Link>
              <ul className="flex flex-col pl-3">
                {work.files.slice(0, LISTED).map((file) => (
                  <li key={file.path} className="flex min-w-0 items-center gap-2">
                    <span className="min-w-0 truncate font-mono text-dim" title={file.path}>
                      {file.relative}
                    </span>
                    {file.up && (
                      <span className="shrink-0 text-faint">{t('storage.upAlready')}</span>
                    )}
                    <span className="ml-auto shrink-0 font-mono text-dim tabular-nums">
                      {formatBytes(file.size)}
                    </span>
                  </li>
                ))}
                {work.files.length > LISTED && (
                  <li className="text-faint">
                    {t('storage.moreFiles', { count: work.files.length - LISTED })}
                  </li>
                )}
              </ul>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
