import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Eye } from 'lucide-react'
import { changeAvailability, checkAvailability } from '@/lib/api/publish'
import { setAvailability } from '@/lib/api/releases'
import type { AvailabilityRead, ReleaseAvailability, ScheduledRelease } from '@/lib/api/types'
import { CLOSED, CLOSED_LOOK, closingOf, sayClosing, type Standing } from '@/lib/availability'
import { humanError } from '@/lib/errors'
import { today } from '@/lib/month'
import { speakingForItself } from '@/lib/offerUndo'
import { publisherOf, publishersOf } from '@/lib/publishers'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { DatePicker } from '@/components/DatePicker'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Field } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Radio, RadioGroup } from '@/components/ui/radio-group'
import { RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'

const FORM = 'release-availability'
const STANDINGS: readonly Standing[] = ['open', ...CLOSED]

interface Props {
  release: ScheduledRelease
  onClose: () => void
}

/** What saving came to: what the plugin answered, when it was asked, and how
 *  the release stood before. */
interface Landed {
  read: AvailabilityRead | null
  was: ReleaseAvailability | null
}

/** What the form holds, as a release stands. */
const draftOf = (held: ReleaseAvailability | null) => ({
  standing: (held?.state ?? 'open') as Standing,
  since: held?.since ?? today(),
  reason: held?.reason ?? '',
})

/**
 * Who can still see a release that went out (v0.249, ADR 0144): everyone,
 * those who have its link, its owner alone, or no one.
 *
 * One form for two errands. A person says what is so - the video was closed
 * in the platform's own studio, or deleted - and kilna keeps it, with the day
 * and why. Or the release's plugin makes it so: ticked, the button opens or
 * closes the video there, and kilna keeps how it stands after. Nothing is
 * deleted from here: that is done where the video is, and said here.
 */
export function AvailabilityDialog({ release, onClose }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const { config } = useProfile()
  const plugins = useQuery(queries.plugins())
  const { running, follow, stop } = usePluginRun()
  const [failure, setFailure] = useState<unknown>(null)
  const [checked, setChecked] = useState<AvailabilityRead | null>(null)
  const [there, setThere] = useState(true)

  const held = closingOf(release)
  const [draft, setDraft] = useState(() => draftOf(held))
  // What the platform was found to say replaces what stood in the form: it
  // was drawn from what kilna knew before.
  const stands = JSON.stringify(held)
  const [drawnFrom, setDrawnFrom] = useState(stands)
  if (drawnFrom !== stands) {
    setDrawnFrom(stands)
    setDraft(draftOf(held))
  }

  const executable = publisherOf(config, release)
  const publisher =
    executable === null || plugins.data === undefined
      ? undefined
      : publishersOf(config, plugins.data).find((one) => one.executable === executable)
  const linked = release.url !== null && release.url.trim() !== ''
  const reads = linked && publisher?.offers.includes('availability') === true
  const changes = linked && publisher?.offers.includes('set_availability') === true
  const service = publisher?.service ?? ''

  const before: Standing = held?.state ?? 'open'
  const { standing } = draft
  const reason = draft.reason.trim()
  // The platform can be asked to make it so: what is gone is not brought
  // back, nothing is deleted from here, and what stands so already is there.
  const askable = changes && standing !== 'deleted' && before !== 'deleted' && standing !== before
  const asks = askable && there
  const same =
    standing === before &&
    (held === null || (draft.since === held.since && reason === (held.reason ?? '')))

  const refreshed = [
    ...refresh.release,
    keys.releasesForWork(release.work_id),
    keys.pluginQuotas,
  ] as const

  // What the plugin changed there is put back there: the platform keeps no
  // undo, so kilna offers how it stood (v1.9.2). The dialog is gone by then.
  const putBack = async (through: string, was: ReleaseAvailability | null) => {
    const line = say.pending(t('availability.puttingBack', { service }))
    try {
      const closed = was === null || was.state === 'deleted' ? null : was.state
      const read = await changeAvailability(
        through,
        release.id,
        closed,
        was?.reason ?? null,
        crypto.randomUUID(),
      )
      if (read.read === 0) throw new Error(read.left[0]?.why ?? t('availability.notPutBack'))
      // Since the day it stood so, not since today.
      await setAvailability(release.id, was)
      say.settle(line, { type: 'success', title: t('availability.isBack', { service }) })
    } catch (cause: unknown) {
      say.settle(line, {
        type: 'error',
        title: t('availability.notPutBack'),
        description: humanError(cause),
      })
    }
    await client.invalidateQueries()
  }

  const save = useAppMutation({
    mutationFn: async (): Promise<Landed> => {
      // How it stood is taken with the press: by the time the change lands,
      // the screen may have been told of it already.
      const was = held
      setFailure(null)
      setChecked(null)
      if (asks && publisher !== undefined) {
        const read = await follow((run) =>
          changeAvailability(
            publisher.executable,
            release.id,
            standing === 'open' ? null : standing,
            reason === '' ? null : reason,
            run,
          ),
        )
        return { read, was }
      }
      const closing: ReleaseAvailability | null =
        standing === 'open'
          ? null
          : {
              state: standing,
              since: draft.since === '' ? today() : draft.since,
              ...(reason === '' ? {} : { reason }),
            }
      await setAvailability(release.id, closing)
      return { read: null, was }
    },
    refresh: refreshed,
    onSuccess: ({ read, was }) => {
      // Asked, and the plugin had nothing to say of it: the dialog stays to
      // show why.
      if (read !== null && read.read === 0) {
        setChecked(read)
        return
      }
      if (read !== null && publisher !== undefined) {
        speakingForItself()
        say.undoable(t('availability.changedThere', { service }), t('undo.putBack'), () => {
          void putBack(publisher.executable, was)
        })
      } else {
        say.ok(t('availability.saved'))
      }
      onClose()
    },
    onError: setFailure,
  })

  const check = useAppMutation({
    mutationFn: (asked: string) => {
      setFailure(null)
      setChecked(null)
      return follow((run) => checkAvailability(asked, release.id, run))
    },
    refresh: refreshed,
    onSuccess: setChecked,
    onError: setFailure,
  })

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && running === null) onClose()
      }}
      title={t('availability.title')}
      description={release.work_title}
      dismiss={running !== null ? 'none' : 'cancel'}
      footer={
        <Button
          type="submit"
          form={FORM}
          variant="primary"
          disabled={same || save.isPending || check.isPending}
        >
          {asks ? t(`availability.do.${standing}`, { service }) : t('dialog.save')}
        </Button>
      }
    >
      <form
        id={FORM}
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault()
          save.mutate()
        }}
      >
        <div className="flex flex-wrap items-center gap-2 text-sm">
          <span
            className={cn('min-w-0', held === null ? 'text-good' : CLOSED_LOOK[held.state].ink)}
          >
            {held === null ? t('availability.nowOpen') : sayClosing(held, t)}
          </span>
          {reads && publisher !== undefined && (
            <Button
              size="sm"
              variant="ghost"
              className="ml-auto"
              disabled={running !== null}
              onClick={() => check.mutate(publisher.executable)}
            >
              <Eye aria-hidden />
              {t('availability.checkOne', { service })}
            </Button>
          )}
        </div>

        <RadioGroup
          aria-label={t('availability.title')}
          value={standing}
          onValueChange={(next) =>
            // The day and why belong to how it stood: another way of standing
            // begins today, and for a reason of its own.
            setDraft(
              next === before ? draftOf(held) : { ...draftOf(null), standing: next as Standing },
            )
          }
        >
          {STANDINGS.map((one) => (
            <Radio key={one} value={one}>
              <span className="flex min-w-0 flex-col">
                <span>{t(`availability.is.${one}`)}</span>
                <span className="text-xs text-dim">{t(`availability.hint.${one}`)}</span>
              </span>
            </Radio>
          ))}
        </RadioGroup>

        {askable && (
          <Checkbox checked={there} onCheckedChange={setThere}>
            {t('availability.there', { service })}
          </Checkbox>
        )}

        {standing !== 'open' && (
          <div className="flex flex-col gap-3">
            {/* Done now, it is so from today; said of what happened elsewhere,
                the day is the person's to name. */}
            {!asks && (
              <Field label={t('availability.sinceField')}>
                <DatePicker
                  className="w-full"
                  value={draft.since}
                  onChange={(since) => setDraft((now) => ({ ...now, since }))}
                />
              </Field>
            )}
            <Field label={t('availability.reason')}>
              <Input
                value={draft.reason}
                onChange={(event) => setDraft((now) => ({ ...now, reason: event.target.value }))}
                placeholder={t('availability.reasonPlaceholder')}
              />
            </Field>
          </div>
        )}

        {running !== null && (
          <div className="flex items-center gap-2">
            <RunBar
              running={running}
              label={t('availability.check.reading', { service })}
              onStop={stop}
            />
          </div>
        )}
        {failure !== null && <p className="text-sm text-warn">{humanError(failure)}</p>}
        {checked !== null && running === null && (
          <p role="status" className="text-sm text-dim">
            {checked.left[0]?.why ??
              (checked.changed.length === 0
                ? t('availability.sameThere', { service })
                : t('availability.foundThere', { service }))}
          </p>
        )}
      </form>
    </Dialog>
  )
}
