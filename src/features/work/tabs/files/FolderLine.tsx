import type { ReactNode } from 'react'
import { useNavigate } from 'react-router'
import { useTranslation } from 'react-i18next'
import { CircleCheck, FolderOpen, RefreshCw, Undo2 } from 'lucide-react'
import { openWorkFolder } from '@/lib/api/folders'
import type { FinishedFile, Work, WorkFolder } from '@/lib/api/types'
import { updateWork } from '@/lib/api/works'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { InlineField, numberCodec } from '@/components/ui/inline-field'

/**
 * Where the work's folder is, at the head of its files (v0.189): the path,
 * the way to open it, and the work's number - what the folder's name reads -
 * on one line; under it which file the work is finished as, and why there
 * is no folder when there is none.
 *
 * It stood under the attached files as a section of its own until v0.189,
 * with the folder's files under it. The files are one list now, and the
 * folder is said once, above all of them.
 */
export function FolderLine({
  work,
  folder,
  fetching,
  onRefresh,
}: {
  work: Work
  folder: WorkFolder | undefined
  fetching: boolean
  onRefresh: () => void
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()

  // Opening the folder is what makes it (FR-04): there is no folder until
  // one is needed, and no "make the folder" to press first. The listing is
  // read again, since a folder that was not there now is.
  const open = useAppMutation({
    mutationFn: () => openWorkFolder(work.id),
    failure: 'folder.openFolderFailed',
    refresh: [keys.folderFor(work.id), keys.filesFor(work.id)],
  })

  const path = folder?.path
  // Somewhere to open: the folder is there, or would be.
  const openable = folder?.state === 'found' || folder?.state === 'absent'

  return (
    <div className="flex flex-col gap-1">
      <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
        <span className="caption">{t('folder.heading')}</span>
        {path !== undefined && (
          <span className="min-w-0 truncate font-mono text-xs text-faint" title={path}>
            {path}
          </span>
        )}
        {work.ordinal !== null && <Ordinal work={work} />}
        <span className="ml-auto flex items-center gap-1">
          {openable && (
            <Button
              size="xs"
              variant="ghost"
              disabled={open.isPending}
              onClick={() => open.mutate()}
            >
              <FolderOpen aria-hidden />
              {t('folder.openFolder')}
            </Button>
          )}
          <Button
            size="icon-xs"
            variant="icon"
            aria-label={t('folder.refresh')}
            title={t('folder.refresh')}
            disabled={fetching}
            onClick={onRefresh}
          >
            <RefreshCw aria-hidden className={cn(fetching && 'animate-spin')} />
          </Button>
        </span>
      </div>
      {folder?.state === 'found' && <FinishedLine work={work} file={folder.file} />}
      {folder !== undefined && (
        <FolderState
          folder={folder}
          onSettings={(section) => void navigate(`/settings/${section}`)}
        />
      )}
    </div>
  )
}

/** Why there is no folder to list, when there is none. */
function FolderState({
  folder,
  onSettings,
}: {
  folder: WorkFolder
  onSettings: (section: string) => void
}) {
  const { t } = useTranslation()
  switch (folder.state) {
    case 'noRoot':
      return (
        <Said>
          {t('folder.noRoot')}{' '}
          <Button variant="link" onClick={() => onSettings('files')}>
            {t('folder.chooseRoot')}
          </Button>
        </Said>
      )
    case 'rootMissing':
      return <Said>{t('folder.rootMissing', { path: folder.root ?? '' })}</Said>
    case 'noTemplate':
      return (
        <Said>
          {t('folder.noTemplate')}{' '}
          <Button variant="link" onClick={() => onSettings('profile')}>
            {t('folder.nameIt')}
          </Button>
        </Said>
      )
    case 'unfilled':
      return (
        <Said>
          {t('folder.unfilled', {
            template: folder.template ?? '',
            placeholder: folder.unfilled ?? '',
          })}
        </Said>
      )
    case 'absent':
      return <Said>{t('folder.absent')}</Said>
    case 'found':
      return null
  }
}

export function Said({ children }: { children: ReactNode }) {
  return <p className="text-sm text-dim">{children}</p>
}

/**
 * The work's number among the works of its kind made from the same origin -
 * the 2 of "Song (short 2)", which `{n}` reads in its folder (ADR 0070). Given
 * when the work was made; typed over when the folder on disk says otherwise.
 */
function Ordinal({ work }: { work: Work }) {
  const { t } = useTranslation()
  const renumber = useAppMutation({
    mutationFn: (ordinal: number) => updateWork(work.id, { ordinal }),
    refresh: refresh.finishedFile(work.id),
  })

  return (
    <span className="flex items-center gap-1 text-xs text-faint">
      {t('folder.number')}
      <InlineField
        className="w-12"
        label={t('folder.number')}
        labelHidden
        codec={numberCodec}
        value={work.ordinal}
        disabled={renumber.isPending}
        onCommit={(next) => {
          // A number is whole and above nought; anything else goes back to
          // the stored one, which is certainly true.
          if (next === null || !Number.isInteger(next) || next < 1 || next === work.ordinal) {
            return false
          }
          return renumber.mutateAsync(next).then(() => {})
        }}
      />
    </span>
  )
}

/**
 * Which file the work is finished as (ADR 0070): the newest the kind's rule
 * matches, or the one chosen by hand - and, for a choice, the way back to the
 * rule. What a cutter cuts a short from.
 */
function FinishedLine({ work, file }: { work: Work; file: FinishedFile }) {
  const { t } = useTranslation()
  const back = useAppMutation({
    mutationFn: () => updateWork(work.id, { file: null }),
    refresh: refresh.finishedFile(work.id),
  })
  const rule = file.rule ?? ''
  const said = finishedSaying(file, rule, t)
  if (said === null) return null

  return (
    <p
      className={cn(
        'flex flex-wrap items-center gap-x-2 text-sm',
        file.state === 'chosenMissing' ? 'text-warn' : 'text-dim',
      )}
    >
      <CircleCheck
        aria-hidden
        className={cn(
          'size-3.5 shrink-0',
          file.state === 'found' || file.state === 'chosen' ? 'text-good' : 'text-faint',
        )}
      />
      <span className="min-w-0">{said}</span>
      {(file.state === 'chosen' || file.state === 'chosenMissing') && (
        <Button size="xs" variant="ghost" disabled={back.isPending} onClick={() => back.mutate()}>
          <Undo2 aria-hidden />
          {t('folder.finished.backToRule')}
        </Button>
      )}
    </p>
  )
}

/** The line that says how the finished file was found, or why it was not. */
function finishedSaying(
  file: FinishedFile,
  rule: string,
  t: ReturnType<typeof useTranslation>['t'],
): string | null {
  switch (file.state) {
    case 'found':
      return t('folder.finished.found', { file: file.relative ?? '', rule })
    case 'chosen':
      return t('folder.finished.chosen', { file: file.relative ?? '' })
    case 'chosenMissing':
      return t('folder.finished.chosenMissing', { file: file.relative ?? '' })
    case 'notYet':
      return t('folder.finished.notYet', { rule })
    case 'noRule':
      return t('folder.finished.noRule')
    case 'noFolder':
      return null
  }
}
