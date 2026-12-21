import { useEffect, useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { CopyMinus, X } from 'lucide-react'
import { findDuplicates, mergeFiles, onDuplicatesProgress } from '@/lib/api/folders'
import type { Duplicate, DuplicateGroup, DuplicatesProgress, MergeSet } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import { categoryOf } from '@/lib/fileList'
import { formatBytes, formatMoment } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogClose,
  DialogDescription,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from '@/components/ui/dialog'
import { Progress } from '@/components/ui/progress'
import { Radio, RadioGroup } from '@/components/ui/radio-group'
import { ConfirmAction } from '@/components/ConfirmAction'
import { MediaPreview } from '@/components/MediaPreview'

/**
 * The files held twice (v0.190, ADR 0110): in one work, or across the space's
 * media folder and wherever the space records a file. Each content stands
 * once with every name it is held under; the one to keep is chosen - the
 * cover, else the one recorded most, else the oldest - and the rest go to the
 * system's recycle bin, every record that named them naming the one kept. A
 * hard link is one file under two names and frees nothing: it is no
 * duplicate, and goes with the name it is a link of.
 */
export function DuplicatesDialog({
  workId,
  open,
  onOpenChange,
}: {
  /** The work to look in; the whole space when left out. */
  workId?: string
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const { t } = useTranslation()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup size="xl">
        <DialogHeader
          action={
            <DialogClose
              render={<Button variant="icon" size="icon-sm" aria-label={t('dialog.close')} />}
            >
              <X aria-hidden />
            </DialogClose>
          }
        >
          <DialogTitle>{t('duplicates.title')}</DialogTitle>
          <DialogDescription>
            {workId === undefined ? t('duplicates.bodySpace') : t('duplicates.bodyWork')}
          </DialogDescription>
        </DialogHeader>
        {/* Mounted while open, so each opening reads the disk afresh. */}
        {open && <Reading workId={workId} />}
      </DialogPopup>
    </Dialog>
  )
}

function Reading({ workId }: { workId?: string }) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const [progress, setProgress] = useState<DuplicatesProgress | null>(null)
  // The name kept of each content, by its digest, where the person chose
  // another than the one offered.
  const [chosen, setChosen] = useState<Record<string, number>>({})
  // The contents cleaned up since the reading they were found in.
  const [cleaned, setCleaned] = useState<{ reading: number; digests: ReadonlySet<string> }>({
    reading: 0,
    digests: new Set(),
  })
  const [asking, setAsking] = useState(false)

  useEffect(() => {
    let stop: (() => void) | undefined
    let gone = false
    void onDuplicatesProgress(setProgress).then((unlisten) => {
      if (gone) unlisten()
      else stop = unlisten
    })
    return () => {
      gone = true
      stop?.()
    }
  }, [])

  const found = useQuery({
    queryKey: keys.duplicates(workId),
    queryFn: () => findDuplicates(workId),
    // A reading is the disk at one moment: kept while the dialog is open,
    // read again on the next opening, and after an undo.
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
  })
  const groups = (found.data?.groups ?? []).filter(
    (group) => cleaned.reading !== found.dataUpdatedAt || !cleaned.digests.has(group.sha256),
  )
  const keptOf = (group: DuplicateGroup) => chosen[group.sha256] ?? group.keep
  const setOf = (group: DuplicateGroup): MergeSet => {
    const keep = keptOf(group)
    return {
      keep: group.files[keep]?.path ?? '',
      // Every name of a file let go of: a hard link left behind would keep
      // its bytes on the disk.
      drop: group.files
        .filter((_, index) => index !== keep)
        .flatMap((file) => [file.path, ...file.also]),
    }
  }
  const freeable = groups.reduce((sum, group) => sum + group.size * (group.files.length - 1), 0)
  const extra = groups.reduce((sum, group) => sum + group.files.length - 1, 0)

  const merge = useAppMutation({
    mutationFn: (sets: DuplicateGroup[]) => mergeFiles(sets.map(setOf)),
    failure: 'duplicates.mergeFailed',
    refresh: [['assets'], keys.covers, keys.catalogue],
    onSuccess: (merged, sets) => {
      setAsking(false)
      if (merged.failed.length === 0) {
        setCleaned((now) => ({
          reading: found.dataUpdatedAt,
          digests: new Set([
            ...(now.reading === found.dataUpdatedAt ? now.digests : []),
            ...sets.map((group) => group.sha256),
          ]),
        }))
      } else {
        // Some are where they were: the next reading says which.
        void found.refetch()
        say.warn(
          t('duplicates.notBinned', { count: merged.failed.length }),
          merged.failed.map((one) => `${one.path}: ${one.cause}`).join('\n'),
        )
      }
      if (merged.binned > 0) {
        announceEdited({
          client,
          message: t('duplicates.merged', {
            count: merged.binned,
            size: formatBytes(merged.freed),
          }),
          refresh: [],
        })
      }
    },
  })

  if (found.isPending) {
    return (
      <DialogBody>
        <Progress
          label={t('duplicates.reading')}
          value={progress?.stage === 'reading' && progress.of > 0 ? progress.done : null}
          max={progress?.stage === 'reading' && progress.of > 0 ? progress.of : 100}
        >
          <span>
            {progress === null
              ? t('duplicates.reading')
              : progress.stage === 'listing'
                ? t('duplicates.listing', { count: progress.done })
                : t('duplicates.readingOf', { done: progress.done, of: progress.of })}
          </span>
        </Progress>
      </DialogBody>
    )
  }
  if (found.isError) {
    return (
      <DialogBody>
        <p className="text-sm text-bad">{t('duplicates.failed')}</p>
      </DialogBody>
    )
  }

  const { read, truncated } = found.data
  return (
    <>
      <DialogBody scroll="held" className="gap-3">
        <p className="text-sm text-dim">
          {groups.length === 0
            ? t('duplicates.none', { count: read })
            : t('duplicates.summary', {
                count: groups.length,
                files: extra,
                size: formatBytes(freeable),
              })}
        </p>
        {truncated && <p className="text-xs text-warn">{t('duplicates.truncated')}</p>}
        {groups.map((group) => (
          <Group
            key={group.sha256}
            group={group}
            keep={keptOf(group)}
            inWork={workId !== undefined}
            busy={merge.isPending}
            onKeep={(index) => setChosen((now) => ({ ...now, [group.sha256]: index }))}
            onMerge={() => merge.mutate([group])}
          />
        ))}
      </DialogBody>
      <DialogActions>
        <DialogClose render={<Button />}>{t('dialog.close')}</DialogClose>
        {groups.length > 1 && (
          <Button variant="danger" disabled={merge.isPending} onClick={() => setAsking(true)}>
            <CopyMinus aria-hidden />
            {t('duplicates.mergeAll', { count: extra })}
          </Button>
        )}
      </DialogActions>
      <ConfirmAction
        open={asking}
        onOpenChange={setAsking}
        title={t('duplicates.mergeAllTitle', { count: extra })}
        description={t('duplicates.mergeAllBody', { size: formatBytes(freeable) })}
        actionLabel={t('duplicates.mergeAllConfirm')}
        pending={merge.isPending}
        onConfirm={() => merge.mutate(groups)}
      />
    </>
  )
}

/** One content and every name it is held under, the one to keep chosen. */
function Group({
  group,
  keep,
  inWork,
  busy,
  onKeep,
  onMerge,
}: {
  group: DuplicateGroup
  keep: number
  /** Read in one work: its records need no title of the work beside them. */
  inWork: boolean
  busy: boolean
  onKeep: (index: number) => void
  onMerge: () => void
}) {
  const { t } = useTranslation()
  const [first] = group.files
  const picture = first !== undefined && categoryOf(first.path) === 'image'
  return (
    <section
      aria-label={t('duplicates.group', {
        count: group.files.length,
        size: formatBytes(group.size),
      })}
      className="flex gap-3 rounded-md border border-line p-2"
    >
      {picture && (
        <MediaPreview
          across={64}
          path={first.path}
          alt=""
          className="size-16 shrink-0 rounded-sm object-cover"
        />
      )}
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <div className="flex items-center gap-2">
          <span className="text-sm font-medium">
            {t('duplicates.group', { count: group.files.length, size: formatBytes(group.size) })}
          </span>
          <Button size="sm" className="ml-auto" disabled={busy} onClick={onMerge}>
            {t('duplicates.keepChosen')}
          </Button>
        </div>
        <RadioGroup
          value={String(keep)}
          onValueChange={(value) => onKeep(Number(value))}
          aria-label={t('duplicates.whichToKeep')}
        >
          {group.files.map((file, index) => (
            <Radio key={file.path} value={String(index)} className="min-w-0">
              <Name file={file} inWork={inWork} kept={index === keep} />
            </Radio>
          ))}
        </RadioGroup>
      </div>
    </section>
  )
}

const ROLE_OF_KIND: Record<string, string> = {
  cover: 'files.role.cover',
  candidate: 'files.role.candidate',
  frame: 'files.role.frame',
  video: 'files.role.clip',
}

function Name({ file, inWork, kept }: { file: Duplicate; inWork: boolean; kept: boolean }) {
  const { t } = useTranslation()
  const details = [
    file.modified === undefined ? undefined : formatMoment(file.modified),
    file.also.length > 0 ? t('duplicates.alsoNamed', { count: file.also.length }) : undefined,
    kept ? undefined : t('duplicates.toBin'),
  ].filter((one) => one !== undefined)
  return (
    <span className="flex min-w-0 flex-col">
      <span className="truncate font-mono text-sm" title={file.path}>
        {file.relative ?? file.path}
      </span>
      <span className="flex flex-wrap items-center gap-1 text-xs text-faint">
        {details.join(' · ')}
        {file.records.map((record) => {
          const role = ROLE_OF_KIND[record.kind]
          const said = [
            inWork ? undefined : record.title,
            role === undefined ? t('duplicates.recorded') : t(role),
          ]
            .filter((one) => one !== undefined)
            .join(' · ')
          return (
            <Badge key={record.asset_id} variant="soft">
              {said}
            </Badge>
          )
        })}
      </span>
    </span>
  )
}
