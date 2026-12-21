import { useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { ArrowRight } from 'lucide-react'
import { moveMediaFolder } from '@/lib/api/folders'
import type { MediaMovePlan, MediaMoveRequest, MediaShift } from '@/lib/api/types'
import { announceEdited } from '@/lib/edited'
import { humanError, isRefusal } from '@/lib/errors'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useDebounced } from '@/lib/useDebounced'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Skeleton } from '@/components/ui/skeleton'
import { Dialog } from '@/components/AppDialog'

/**
 * The media folder moved to another place (v0.192): the works' folders go
 * with it, each where its kind's template puts it there - templates that
 * can change in the same step, so a layout and its place change together.
 * The plan is read as the place and templates are typed, and moved exactly
 * as shown, all or nothing, with one undo. What lies in no work's folder
 * stays where it is, unless the person asks for it too (v0.264): then each
 * of it keeps its place under the new folder, and the old one, left empty,
 * goes.
 */
export function MediaMoveDialog({
  root,
  open,
  onOpenChange,
}: {
  root: string
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const { config } = useProfile()
  const named = config.work_kinds.filter((kind) => (kind.folder ?? null) !== null)
  const [to, setTo] = useState('')
  const [rest, setRest] = useState(false)
  const [folders, setFolders] = useState<Record<string, string>>(() =>
    Object.fromEntries(named.map((kind) => [kind.key, kind.folder ?? ''])),
  )

  const request: MediaMoveRequest = {
    to_root: to.trim(),
    templates: named
      .filter((kind) => (folders[kind.key] ?? '').trim() !== (kind.folder ?? ''))
      .map((kind) => ({ kind: kind.key, folder: (folders[kind.key] ?? '').trim() })),
    rest,
  }
  // Debounced by its text: a new object every render would never settle.
  const typed = JSON.stringify(request)
  const askedText = useDebounced(typed, 300)
  const asked = useMemo(() => JSON.parse(askedText) as MediaMoveRequest, [askedText])
  const plan = useQuery({
    ...queries.mediaMovePlan(asked),
    enabled: open && asked.to_root !== '',
    // The disk as it is now, not as it was a minute ago.
    staleTime: 0,
    gcTime: 0,
  })
  const ready = askedText === typed && plan.data !== undefined && !plan.isFetching
  const changes =
    plan.data !== undefined &&
    (plan.data.moves.length > 0 ||
      plan.data.rest.length > 0 ||
      plan.data.templates.length > 0 ||
      plan.data.to_root !== plan.data.from_root)

  const move = useAppMutation({
    mutationFn: (seen: MediaMovePlan) => moveMediaFolder(asked, [...seen.moves, ...seen.rest]),
    // Refused, the disk is as it was - or changed under the plan: either
    // way the plan is read again, so what is shown is what would move now.
    onError: (cause) => {
      say.failedTo(t('mediaMove.moveFailed'), cause)
      void plan.refetch()
    },
    onSuccess: (moved) => {
      onOpenChange(false)
      announceEdited({
        client,
        message: t('mediaMove.moved', { count: moved.folders }),
        refresh: [keys.mediaRoot, keys.folders, keys.workspace],
      })
    },
  })

  const choose = async () => {
    try {
      const chosen = await openDialog({
        directory: true,
        title: t('mediaMove.chooseTitle'),
        defaultPath: to.trim() === '' ? root : to,
      })
      if (typeof chosen === 'string') setTo(chosen)
    } catch (cause) {
      say.failed(cause)
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      size="lg"
      title={t('mediaMove.title')}
      description={t('mediaMove.body')}
      footer={
        <Button
          variant="primary"
          disabled={!ready || !changes || (plan.data?.held.length ?? 0) > 0 || move.isPending}
          onClick={() => {
            if (plan.data !== undefined) move.mutate(plan.data)
          }}
        >
          {t('mediaMove.confirm')}
        </Button>
      }
    >
      <>
        <div className="flex flex-col gap-1.5">
          <label htmlFor="media-move-to" className="text-xs text-dim">
            {t('mediaMove.to')}
          </label>
          <div className="flex gap-2">
            <Input
              id="media-move-to"
              className="font-mono"
              value={to}
              placeholder={root}
              onChange={(event) => setTo(event.target.value)}
            />
            <Button
              onClick={() => {
                void choose()
              }}
            >
              {t('mediaMove.choose')}
            </Button>
          </div>
        </div>

        {named.length > 0 && (
          <fieldset className="flex flex-col gap-1.5">
            <legend className="mb-1.5 text-xs text-dim">{t('mediaMove.templates')}</legend>
            {named.map((kind) => (
              <div
                key={kind.key}
                className="grid grid-cols-[minmax(0,9rem)_minmax(0,1fr)] items-center gap-3"
              >
                <label htmlFor={`media-move-kind-${kind.key}`} className="truncate text-sm">
                  {sayLabel(kind.label)}
                </label>
                <Input
                  id={`media-move-kind-${kind.key}`}
                  className="font-mono"
                  value={folders[kind.key] ?? ''}
                  onChange={(event) =>
                    setFolders((now) => ({ ...now, [kind.key]: event.target.value }))
                  }
                />
              </div>
            ))}
          </fieldset>
        )}

        {asked.to_root === '' ? null : plan.isPending ? (
          <div className="flex flex-col gap-2">
            <Skeleton className="h-4 w-full" />
            <Skeleton className="h-4 w-3/4" />
          </div>
        ) : plan.isError ? (
          <p className="text-sm text-bad">
            {isRefusal(plan.error) ? humanError(plan.error) : t('mediaMove.failed')}
          </p>
        ) : (
          <PlanView plan={plan.data} rest={rest} onRest={setRest} />
        )}
      </>
    </Dialog>
  )
}

/** A path shown under its root, the root itself left out. */
function under(root: string, path: string): string {
  const head = root.replace(/[\\/]+$/, '')
  return path.toLowerCase().startsWith(head.toLowerCase())
    ? path.slice(head.length).replace(/^[\\/]+/, '') || path
    : path
}

/** A folder or a file that moves: where it is, where it goes, and how many
 *  files it takes along. */
function ShiftRow({ plan, one }: { plan: MediaMovePlan; one: MediaShift }) {
  const { t } = useTranslation()
  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2">
      <span className="truncate font-mono text-xs text-dim" title={one.from}>
        {under(plan.from_root, one.from)}
      </span>
      <ArrowRight aria-label={t('mediaMove.becomes')} className="size-3.5 text-faint" />
      <span className="truncate font-mono text-xs text-text" title={one.to}>
        {under(plan.to_root, one.to)}
        <span className="ml-2 font-sans text-faint">
          {t('mediaMove.files', { count: one.files })}
        </span>
      </span>
    </li>
  )
}

function PlanView({
  plan,
  rest,
  onRest,
}: {
  plan: MediaMovePlan
  /** What lies in no work's folder goes too. */
  rest: boolean
  onRest: (rest: boolean) => void
}) {
  const { t } = useTranslation()
  const count = plan.moves.length
  const outside = plan.left.files > 0 || plan.rest.length > 0
  const restFiles = plan.rest.reduce((sum, one) => sum + one.files, 0)
  const restBytes = plan.rest.reduce((sum, one) => sum + one.bytes, 0)
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm text-dim">
        {count === 0
          ? t('mediaMove.nothing')
          : plan.same_volume
            ? t('mediaMove.sameVolume', { count, files: plan.files })
            : t('mediaMove.otherVolume', { count, size: formatBytes(plan.bytes) })}
      </p>
      {count > 0 && (
        <ul
          aria-label={t('mediaMove.list')}
          className="flex max-h-64 flex-col gap-1.5 overflow-y-auto"
        >
          {plan.moves.map((one) => (
            <ShiftRow key={one.from} plan={plan} one={one} />
          ))}
        </ul>
      )}
      {plan.held.length > 0 && (
        <div className="flex flex-col gap-1">
          <p className="text-sm text-bad">{t('mediaMove.heldTitle')}</p>
          <ul aria-label={t('mediaMove.heldList')} className="flex flex-col gap-1">
            {plan.held.map((one) => (
              <li key={one.from} className="text-xs">
                <span className="font-mono text-text" title={one.from}>
                  {under(plan.from_root, one.from)}
                </span>
                <span className="text-dim">
                  {' - '}
                  {one.works.length === 0 && one.reason !== 'split' && one.reason !== 'unfilled'
                    ? t(`mediaMove.heldRest.${one.reason}`)
                    : t(`mediaMove.held.${one.reason}`)}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
      {outside && (
        <div className="flex flex-col gap-1.5">
          <Checkbox checked={rest} onCheckedChange={onRest}>
            {t('mediaMove.rest')}
          </Checkbox>
          {rest ? (
            <>
              <p className="text-xs text-dim">
                {t('mediaMove.restGoes', {
                  count: restFiles,
                  size: formatBytes(restBytes),
                })}
              </p>
              {plan.rest.length > 0 && (
                <ul
                  aria-label={t('mediaMove.restList')}
                  className="flex max-h-40 flex-col gap-1.5 overflow-y-auto"
                >
                  {plan.rest.map((one) => (
                    <ShiftRow key={one.from} plan={plan} one={one} />
                  ))}
                </ul>
              )}
            </>
          ) : (
            <p className="text-xs text-dim">
              {t('mediaMove.left', {
                count: plan.left.files,
                size: formatBytes(plan.left.bytes),
                names: plan.left.names.join(', ') + (plan.left.more ? ', …' : ''),
              })}
            </p>
          )}
        </div>
      )}
    </div>
  )
}
