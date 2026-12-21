import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { picturesSetWebp } from '@/lib/api/pictures'
import type { PictureEstimate } from '@/lib/api/types'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import { Skeleton } from '@/components/ui/skeleton'
import { Switch } from '@/components/ui/switch'
import { Section } from '@/features/cover/Section'

/**
 * How the space keeps its pictures (v0.260, ADR 0155): a switch that writes
 * the pictures of works out a while as WebP, how far it has got, and what
 * the trash holds of their originals.
 *
 * Not part of the profile's draft: turning it on writes files, so it is
 * asked once, in its own dialog, with what it would free in front of the
 * person - and kept the moment they say yes. The draft reads it back as it
 * reads anything stored.
 */
export function PicturesSection() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const state = useQuery(queries.webp()).data
  const [asking, setAsking] = useState(false)

  const set = useAppMutation({
    mutationFn: picturesSetWebp,
    failure: 'picturesSettings.setFailed',
    refresh: [keys.workspace, keys.webp],
    onSuccess: () => setAsking(false),
  })

  const sweep = state?.sweep
  const held = state?.held
  return (
    <Section
      id="files.pictures"
      title={t('picturesSettings.title')}
      hint={t('picturesSettings.hint')}
    >
      <Switch
        checked={state?.on ?? false}
        disabled={state === undefined || set.isPending}
        onCheckedChange={(on) => {
          if (on) setAsking(true)
          else set.mutate(false)
        }}
      >
        {t('picturesSettings.webp')}
      </Switch>
      <p className="text-xs text-dim">{t('picturesSettings.webpHint')}</p>

      {state?.on === true && sweep !== undefined && sweep.running && (
        <div className="flex flex-col gap-1.5" role="status">
          <Progress
            value={sweep.done}
            max={Math.max(sweep.total, 1)}
            size="sm"
            label={t('picturesSettings.running', { done: sweep.done, total: sweep.total })}
          />
          <p className="text-xs text-dim tabular-nums">
            {t('picturesSettings.running', { done: sweep.done, total: sweep.total })}
            {sweep.freed > 0 &&
              ` · ${t('picturesSettings.freedSoFar', { size: formatBytes(sweep.freed) })}`}
          </p>
        </div>
      )}
      {state?.on === true && sweep !== undefined && !sweep.running && (
        <p className="text-xs text-dim" role="status">
          {t('picturesSettings.idle')}
        </p>
      )}

      {held !== undefined && held.pictures > 0 && (
        <div className="flex flex-wrap items-center gap-2">
          <p className="text-xs text-dim tabular-nums">
            {t('picturesSettings.held', {
              count: held.pictures,
              size: formatBytes(held.bytes),
            })}
          </p>
          <Button size="xs" variant="link" onClick={() => void navigate('/trash')}>
            {t('picturesSettings.openTrash')}
          </Button>
        </div>
      )}

      <PicturesDialog
        open={asking}
        pending={set.isPending}
        onOpenChange={setAsking}
        onConfirm={() => set.mutate(true)}
      />
    </Section>
  )
}

/**
 * What turning the switch on would do, before it does: how many pictures
 * it would write now and what it would free, which wait for their works,
 * what it never touches, and where the originals go.
 */
function PicturesDialog({
  open,
  pending,
  onOpenChange,
  onConfirm,
}: {
  open: boolean
  pending: boolean
  onOpenChange: (open: boolean) => void
  onConfirm: () => void
}) {
  const { t } = useTranslation()
  const estimate = useQuery({ ...queries.webpEstimate(), enabled: open })

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('picturesSettings.askTitle')}
      description={t('picturesSettings.askBody')}
      footer={
        <Button
          variant="primary"
          disabled={estimate.data === undefined || pending}
          onClick={onConfirm}
        >
          {t('picturesSettings.confirm')}
        </Button>
      }
    >
      {estimate.isPending ? (
        <div
          className="flex flex-col gap-2"
          role="status"
          aria-label={t('picturesSettings.reading')}
        >
          <p className="text-sm text-dim">{t('picturesSettings.reading')}</p>
          <Skeleton className="h-4 w-full" />
          <Skeleton className="h-4 w-2/3" />
        </div>
      ) : estimate.isError ? (
        <p className="text-sm text-bad">{t('picturesSettings.readFailed')}</p>
      ) : (
        <EstimateView estimate={estimate.data} />
      )}
    </Dialog>
  )
}

function EstimateView({ estimate }: { estimate: PictureEstimate }) {
  const { t } = useTranslation()
  return (
    <div className="flex flex-col gap-3 text-sm">
      {estimate.ready.pictures === 0 ? (
        <p>{t('picturesSettings.noneNow')}</p>
      ) : (
        <p>
          {t('picturesSettings.now', {
            count: estimate.ready.pictures,
            size: formatBytes(estimate.ready.bytes),
          })}{' '}
          <strong className="font-semibold">
            {t('picturesSettings.frees', { size: formatBytes(estimate.freed) })}
          </strong>
        </p>
      )}
      {estimate.sampled > 0 && (
        <p className="text-xs text-dim">
          {t('picturesSettings.sampled', { count: estimate.sampled })}
        </p>
      )}
      {estimate.waiting.pictures > 0 && (
        <p className="text-dim">
          {t('picturesSettings.waiting', {
            count: estimate.waiting.pictures,
            size: formatBytes(estimate.waiting.bytes),
          })}
        </p>
      )}
      <ul className="list-disc space-y-1 pl-5 text-dim">
        <li>{t('picturesSettings.untouched')}</li>
        <li>{t('picturesSettings.platform')}</li>
        <li>{t('picturesSettings.trash')}</li>
        <li>{t('picturesSettings.cloud')}</li>
      </ul>
    </div>
  )
}
