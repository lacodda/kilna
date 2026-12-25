import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import { useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useNavigate } from 'react-router'
import { RotateCcw } from 'lucide-react'
import { open } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import {
  compactWorkspace,
  examineWorkspace,
  handBackFile,
  putBackSetAside,
  restoreBackup,
  restoreCloudCopy,
  retrySpaceCopies,
  setAsideStrays,
  setHistoryDays,
} from '@/lib/api/upkeep'
import type { Found, Lost, LostFile, SpaceCopy } from '@/lib/api/types'
import i18n from '@/i18n'
import { humanError, sayReason } from '@/lib/errors'
import { formatBytes, formatStamp } from '@/lib/format'
import { nameOf } from '@/lib/media'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Select } from '@/components/AppSelect'
import { ConfirmAction } from '@/components/ConfirmAction'
import { DuplicatesDialog } from '@/components/DuplicatesDialog'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { Progress } from '@/components/ui/progress'

/*
 * Looking after the open space (v0.114): the copies kilna keeps of it and
 * putting one back, how much room it takes, an examination of it, and how
 * long its history is kept. Four fields of Settings → Data, each its own
 * component so the section stays a list of what is there.
 */

/** A backup to put back: one on the disk, one only the space's cloud
 *  holds, or a file the person picked. */
type Chosen =
  { from: 'disk'; path: string; copy: SpaceCopy | null } | { from: 'cloud'; copy: SpaceCopy }

/**
 * The copies kilna keeps by itself, and putting a backup back.
 *
 * Until v0.114 a restore was four steps taken by hand with kilna closed.
 * It is a button now: the database is restored through SQLite into the open
 * file, what stood before is kept first, and the window reads everything
 * again. The steps stay under it, for a space that will not open.
 *
 * A space with a cloud sends its copies there (v0.222, ADR 0123) and keeps
 * only the newest few on the disk: one list holds both, each copy saying
 * where it is, and one only the cloud holds is brought back to be put back.
 */
export function KeptBackups() {
  const { t } = useTranslation()
  const client = useQueryClient()
  const kept = useQuery(queries.spaceCopies())
  const clouded = kept.data?.cloud === true
  // The cloud's own list, read once in a while: what another machine sent,
  // or what this one sent before the space was put back.
  const listed = useQuery({ ...queries.spaceCopiesListed(), enabled: clouded })
  useEffect(() => {
    if (listed.data !== undefined) client.setQueryData(keys.spaceCopies, listed.data)
  }, [client, listed.data])
  const [chosen, setChosen] = useState<Chosen | null>(null)

  const restore = useAppMutation({
    mutationFn: (chosen: Chosen) =>
      chosen.from === 'cloud'
        ? restoreCloudCopy(chosen.copy.name, i18n.language)
        : restoreBackup(chosen.path),
    failure: 'data.restoreFailed',
    onSuccess: (restored) => {
      setChosen(null)
      // Every row the window holds is of the space that is gone, the last
      // examination's with them. Reset, not removed: a removed query leaves
      // the field on screen holding the old one, deaf to the next.
      void client.resetQueries({ queryKey: keys.examination })
      void client.invalidateQueries()
      say.ok(t('data.restored', { path: restored.before }))
      // The copy is the database only (8039 p.2): files attached since it
      // was made are named by nothing, files deleted for good since are
      // named and gone. Said, and the examination below opened on them.
      if (restored.lost > 0 || restored.stray > 0) {
        say.warn(t('data.restoredApart', { lost: restored.lost, stray: restored.stray }))
        void client.fetchQuery(queries.examination())
      }
    },
  })
  const retry = useAppMutation({
    mutationFn: retrySpaceCopies,
    refresh: [keys.spaceCopies],
  })

  const pick = async () => {
    try {
      const path = await open({
        title: t('data.restoreFileTitle'),
        filters: [{ name: 'kilna', extensions: ['db'] }],
      })
      if (typeof path === 'string') setChosen({ from: 'disk', path, copy: null })
    } catch (cause) {
      say.failed(cause)
    }
  }

  const copies = kept.data?.copies ?? []
  const held = kept.data?.held
  const failed = copies.some((copy) => copy.going === 'failed')

  return (
    <FieldGroup
      label={t('data.backups')}
      help={clouded ? t('data.backupsCloudHint') : t('data.backupsHint')}
    >
      {kept.data !== undefined && copies.length === 0 && (
        <p className="text-sm text-dim">{t('data.backupsNone')}</p>
      )}
      {held !== undefined && held !== null && (
        <p className="text-xs text-warn">{t('data.copiesHeld', { reason: humanError(held) })}</p>
      )}
      {copies.length > 0 && (
        <ul className="flex flex-col rounded-md border border-line">
          {copies.map((copy) => (
            <li
              key={copy.name}
              className="flex items-center gap-2 border-b border-line px-2.5 py-1.5 last:border-b-0"
            >
              <span className="min-w-0 flex-1">
                <span className="block truncate text-sm text-text">{formatStamp(copy.madeAt)}</span>
                <span className="block truncate text-xs text-dim">
                  {t(BACKUP_KIND_KEYS[copy.kind])} · {formatBytes(copy.bytes)}
                  {clouded && <> · {whereCopy(copy, t)}</>}
                </span>
                {/* Under the line, across it, and only when the plugin says
                    how far: beside the words it cut them short, and a bar
                    that never moves says less than "going to the cloud"
                    already does (v0.262). */}
                {copy.going === 'sending' && copy.share !== undefined && (
                  <Progress
                    size="sm"
                    className="mt-1"
                    label={t('data.copySending', { when: formatStamp(copy.madeAt) })}
                    value={copy.share * 100}
                  />
                )}
              </span>
              <Button
                size="sm"
                aria-label={t('data.restoreNamed', { when: formatStamp(copy.madeAt) })}
                onClick={() =>
                  setChosen(
                    copy.path === undefined
                      ? { from: 'cloud', copy }
                      : { from: 'disk', path: copy.path, copy },
                  )
                }
              >
                {t('data.restoreThis')}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className="flex flex-wrap gap-2">
        <Button className="self-start" onClick={() => void pick()}>
          {t('data.restoreFile')}
        </Button>
        {failed && (
          <Button variant="ghost" disabled={retry.isPending} onClick={() => retry.mutate()}>
            <RotateCcw aria-hidden />
            {t('data.copiesRetry')}
          </Button>
        )}
      </div>

      <ConfirmAction
        open={chosen !== null}
        onOpenChange={(open) => {
          if (!open) setChosen(null)
        }}
        title={t('data.restoreTitle')}
        description={
          chosen === null
            ? ''
            : chosen.from === 'cloud'
              ? t('data.restoreCloudBody', { when: formatStamp(chosen.copy.madeAt) })
              : chosen.copy === null
                ? t('data.restoreFileBody', { name: nameOf(chosen.path) })
                : t('data.restoreBody', { when: formatStamp(chosen.copy.madeAt) })
        }
        actionLabel={
          chosen?.from === 'cloud' ? t('data.restoreCloudConfirm') : t('data.restoreConfirm')
        }
        pending={restore.isPending}
        onConfirm={() => {
          if (chosen !== null) restore.mutate(chosen)
        }}
      />
    </FieldGroup>
  )
}

/** Where a copy of a space with a cloud is: the disk, the cloud, both, or
 *  on its way. */
function whereCopy(copy: SpaceCopy, t: TFunction): string {
  switch (copy.going) {
    case 'sending':
      return t('data.copyWhere.sending')
    case 'failed':
      return t('data.copyWhere.failed')
    case 'waiting':
      return t('data.copyWhere.waiting')
    case undefined:
      return copy.path === undefined ? t('data.copyWhere.cloud') : t('data.copyWhere.both')
  }
}

/** A word per kind of copy, written out so a new kind is a type error here. */
const BACKUP_KIND_KEYS: Record<SpaceCopy['kind'], string> = {
  daily: 'data.backupKind.daily',
  beforeUpgrade: 'data.backupKind.beforeUpgrade',
  beforeAlpha: 'data.backupKind.beforeAlpha',
  beforeRestore: 'data.backupKind.beforeRestore',
  outside: 'data.backupKind.outside',
}

/** How much room the space takes, and giving back what the database holds
 * and no longer uses. */
export function StorageField() {
  const { t } = useTranslation()
  const storage = useQuery(queries.storage())

  const compact = useAppMutation({
    mutationFn: compactWorkspace,
    refresh: [keys.storage],
    failure: 'data.compactFailed',
    onSuccess: (done) =>
      say.ok(
        t('data.compacted', {
          before: formatBytes(done.beforeBytes),
          after: formatBytes(done.afterBytes),
        }),
      ),
  })

  const size = storage.data
  const rows: [string, number][] =
    size === undefined
      ? []
      : [
          [t('data.sizeDatabase'), size.databaseBytes],
          [t('data.sizeMedia', { count: size.mediaFiles }), size.mediaBytes],
          [t('data.sizeBackups', { count: size.backups }), size.backupsBytes],
          ...(size.asideFiles > 0
            ? [
                [t('data.sizeAside', { count: size.asideFiles }), size.asideBytes] as [
                  string,
                  number,
                ],
              ]
            : []),
        ]

  return (
    <FieldGroup label={t('data.size')} help={t('data.sizeHint')}>
      {rows.length > 0 && (
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
          {rows.map(([label, bytes]) => (
            <div key={label} className="contents">
              <dt className="text-dim">{label}</dt>
              <dd className="font-mono text-text">{formatBytes(bytes)}</dd>
            </div>
          ))}
        </dl>
      )}
      {size !== undefined && size.asideFiles > 0 && (
        <Button
          size="sm"
          variant="ghost"
          className="self-start"
          onClick={() => reveal(size.asideFolder)}
        >
          {t('data.showFolder')}
        </Button>
      )}
      {size !== undefined && (
        <p className="text-sm text-dim">
          {size.reclaimableBytes > 0
            ? t('data.compactHint', { size: formatBytes(size.reclaimableBytes) })
            : t('data.compactNothing')}
        </p>
      )}
      <Button
        className="self-start"
        disabled={compact.isPending || size === undefined || size.reclaimableBytes === 0}
        onClick={() => compact.mutate()}
      >
        {t('data.compact')}
      </Button>
    </FieldGroup>
  )
}

/**
 * The files the space holds twice (v0.190, ADR 0110): the same bytes under
 * two names in the media folder, or among the files it records anywhere
 * else. Found, and cleaned up, in a dialog of their own.
 */
export function DuplicatesField() {
  const { t } = useTranslation()
  const [open, setOpen] = useState(false)
  return (
    <FieldGroup label={t('data.duplicates')} help={t('data.duplicatesHint')}>
      <Button className="self-start" onClick={() => setOpen(true)}>
        {t('duplicates.findInSpace')}
      </Button>
      <DuplicatesDialog open={open} onOpenChange={setOpen} />
    </FieldGroup>
  )
}

/** Show a place in the system's file manager, saying so if it cannot. */
const reveal = (path: string) => {
  revealItemInDir(path).catch((cause: unknown) => say.failed(cause))
}

/**
 * An examination of the space: what the database says of itself, what the
 * disk says of the files, and whether the plugins and the assistant's CLI
 * can be reached. It looks first; what it offers to do about a file is the
 * person's to press (v0.220): files nothing names are set aside beside the
 * space, never deleted, and a lost one is put back from there, handed back
 * from wherever the person has it, or found in its work's folder.
 */
export function ExamineField() {
  const { t } = useTranslation()
  const client = useQueryClient()
  // Held where a restore can open it too (v0.220).
  const examination = useQuery(queries.examination())
  const found = examination.data ?? null
  // Asked when the examination is: both are already answered for their own
  // screens, and a second way of asking would be a second answer.
  const plugins = useQuery({ ...queries.plugins(), enabled: found !== null })
  const cli = useQuery({ ...queries.assistantStatus(), enabled: found !== null })

  const examine = useAppMutation({
    mutationFn: examineWorkspace,
    failure: 'data.examineFailed',
    onSuccess: (data) => client.setQueryData(keys.examination, data),
  })
  const again = () => examine.mutate()

  const setAside = useAppMutation({
    mutationFn: setAsideStrays,
    failure: 'data.setAsideFailed',
    refresh: [keys.storage],
    onSuccess: (done) => {
      if (done.count > 0)
        say.withAction(
          t('data.setAsideDone', { count: done.count, size: formatBytes(done.bytes) }),
          t('data.showFolder'),
          () => reveal(done.folder),
        )
      if (done.left > 0) say.warn(t('data.setAsideLeft', { count: done.left }))
      again()
    },
  })

  const putBack = useAppMutation({
    mutationFn: putBackSetAside,
    failure: 'data.putBackFailed',
    refresh: [keys.storage],
    onSuccess: (count) => {
      say.ok(t('data.putBackDone', { count }))
      again()
      refreshPictures(client)
    },
  })

  const unusable = (plugins.data ?? []).filter((plugin) => !plugin.usable)
  const clean =
    found !== null &&
    found.damage.length === 0 &&
    found.dangling === 0 &&
    found.lost.count === 0 &&
    found.ownerless.count === 0 &&
    found.stray.count === 0 &&
    unusable.length === 0 &&
    cli.data?.available !== false

  return (
    <FieldGroup label={t('data.examine')} help={t('data.examineHint')}>
      <Button className="self-start" disabled={examine.isPending} onClick={again}>
        {t('data.examineAction')}
      </Button>

      {found !== null && clean && <p className="text-sm text-good">{t('data.examineClean')}</p>}
      {found !== null && !clean && (
        <ul className="flex flex-col gap-2 text-sm text-text">
          {found.damage.length > 0 && (
            <Finding title={t('data.examined.damage')} names={found.damage} />
          )}
          {found.dangling > 0 && (
            <Finding title={t('data.examined.dangling', { count: found.dangling })} names={[]} />
          )}
          {found.lost.count > 0 && (
            <LostFiles
              lost={found.lost}
              putting={putBack.isPending}
              onPutBack={() => putBack.mutate()}
              onFound={again}
            />
          )}
          <Files title="data.examined.ownerless" found={found.ownerless} />
          {found.stray.count > 0 && (
            <Finding
              title={t('data.examined.stray', {
                count: found.stray.count,
                size: formatBytes(found.strayBytes),
              })}
              names={found.stray.names}
              more={found.stray.count - found.stray.names.length}
              action={
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={setAside.isPending}
                  onClick={() => setAside.mutate()}
                >
                  {t('data.examined.setAside')}
                </Button>
              }
            />
          )}
          {unusable.length > 0 && (
            <Finding
              title={t('data.examined.plugins', { count: unusable.length })}
              names={unusable.map((plugin) =>
                plugin.reason === null
                  ? plugin.executable
                  : `${plugin.executable}: ${sayReason(plugin.reason)}`,
              )}
            />
          )}
          {cli.data?.available === false && (
            <Finding
              title={t('data.examined.cli')}
              names={cli.data.reason === null ? [] : [cli.data.reason]}
            />
          )}
        </ul>
      )}
    </FieldGroup>
  )
}

/** A file is back on disk: every picture drawn from a record is read again. */
function refreshPictures(client: QueryClient) {
  void client.invalidateQueries()
}

/**
 * The files records name that are not on disk, each with where to look:
 * among the files set aside, put back all at once; a copy kilna kept, handed
 * back from a file the person points at; a file of a work's folder, in that
 * work's files, where a renamed one is found again (v0.189).
 */
function LostFiles({
  lost,
  putting,
  onPutBack,
  onFound,
}: {
  lost: Lost
  putting: boolean
  onPutBack: () => void
  onFound: () => void
}) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const navigate = useNavigate()

  const handBack = useAppMutation({
    mutationFn: ({ file, path }: { file: LostFile; path: string }) =>
      handBackFile(file.assetId, path),
    failure: 'data.handBackFailed',
    onSuccess: (_, { file }) => {
      say.ok(t('data.handedBack', { name: file.name }))
      onFound()
      refreshPictures(client)
    },
  })

  const find = async (file: LostFile) => {
    try {
      const path = await open({ title: t('data.examined.findTitle', { name: file.name }) })
      if (typeof path === 'string') handBack.mutate({ file, path })
    } catch (cause) {
      say.failed(cause)
    }
  }

  return (
    <li>
      <p className="text-warn">{t('data.examined.lost', { count: lost.count })}</p>
      {lost.aside > 0 && (
        <Button size="sm" className="mt-1" disabled={putting} onClick={onPutBack}>
          {t('data.examined.putBack', { count: lost.aside })}
        </Button>
      )}
      <ul className="mt-0.5 flex flex-col gap-0.5 pl-4 text-xs">
        {lost.files.map((file) => (
          <li key={file.assetId} className="flex items-center gap-2">
            <span className="min-w-0 flex-1 font-mono break-all text-dim">
              {file.workTitle === null ? file.name : `${file.name} · ${file.workTitle}`}
            </span>
            {file.aside ? (
              <span className="text-dim">{t('data.examined.foundAside')}</span>
            ) : file.held ? (
              <Button
                size="sm"
                variant="ghost"
                disabled={handBack.isPending}
                onClick={() => void find(file)}
              >
                {t('data.examined.find')}
              </Button>
            ) : (
              file.workId !== null && (
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => void navigate(`/works/${file.workId ?? ''}/files`)}
                >
                  {t('data.examined.openWork')}
                </Button>
              )
            )}
          </li>
        ))}
        {lost.count > lost.files.length && (
          <li className="text-dim">
            {t('data.examined.more', { count: lost.count - lost.files.length })}
          </li>
        )}
      </ul>
    </li>
  )
}

/** Files of one kind the examination found, when it found any. */
function Files({ title, found }: { title: string; found: Found }) {
  const { t } = useTranslation()
  if (found.count === 0) return null
  return (
    <Finding
      title={t(title, { count: found.count })}
      names={found.names}
      more={found.count - found.names.length}
    />
  )
}

/** One thing found: what it is, the names it has, and what to do about it. */
function Finding({
  title,
  names,
  more = 0,
  action,
}: {
  title: string
  names: string[]
  more?: number
  action?: React.ReactNode
}) {
  const { t } = useTranslation()
  return (
    <li>
      <p className="text-warn">{title}</p>
      {action !== undefined && <div className="mt-1">{action}</div>}
      {names.length > 0 && (
        <ul className="mt-0.5 flex flex-col gap-0.5 pl-4 font-mono text-xs break-all text-dim">
          {names.map((name) => (
            <li key={name}>{name}</li>
          ))}
          {more > 0 && <li>{t('data.examined.more', { count: more })}</li>}
        </ul>
      )}
    </li>
  )
}

/** The lengths the history can be kept for; `0` is for good. */
const HISTORY_DAYS = [7, 30, 90, 365, 0] as const

/** How long the read lines of the history are kept, and where they go. */
export function HistoryField() {
  const { t } = useTranslation()
  const keeping = useQuery(queries.historyKeeping())

  const set = useAppMutation({
    mutationFn: (days: number) => setHistoryDays(days),
    refresh: [keys.historyKeeping],
    failure: 'data.historyFailed',
  })

  const days = keeping.data?.days
  // A length written into the space's file by hand is still a length.
  const lengths: number[] =
    days === undefined || HISTORY_DAYS.some((known) => known === days)
      ? [...HISTORY_DAYS]
      : [...HISTORY_DAYS, days]

  return (
    <FieldGroup
      label={t('data.history')}
      help={t('data.historyHint', { path: keeping.data?.archive ?? '' })}
    >
      <Select
        aria-label={t('data.history')}
        className="self-start"
        disabled={days === undefined || set.isPending}
        value={String(days ?? 7)}
        onChange={(value) => set.mutate(Number(value))}
        options={lengths.map((length) => ({
          value: String(length),
          label: length === 0 ? t('data.historyForGood') : t('data.historyDays', { count: length }),
        }))}
      />
    </FieldGroup>
  )
}
