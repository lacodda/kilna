import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Download } from 'lucide-react'
import type { MediaRole, ReceiverFound } from '@/lib/api/types'
import { disarmReceiver, onReceiverEnded, onReceiverFound, takeReceived } from '@/lib/api/receiver'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { formatSeconds } from '@/lib/timecode'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'

/** The role a further file of the same wait is taken as: the second take of
 *  a track is one to choose from, as the second picture is (v0.177). The
 *  backend's `MediaRole::further` says the same for what it moves in alone. */
export function furtherRole(role: MediaRole): MediaRole {
  if (role === 'final_audio') return 'candidate_audio'
  if (role === 'final_cover') return 'candidate_cover'
  return role
}

/** What is left of a wait of `minutes` that ends at `until`, as a clock:
 *  `14:32` - never more than the wait itself, though the clock it is read by
 *  last moved a second ago. */
export function leftOf(until: string, now: number, minutes: number): string {
  const left = Math.min(Math.max(0, Date.parse(until) - now), minutes * 60_000)
  return formatSeconds(Math.ceil(left / 1000))
}

/**
 * The armed receiver, from every screen (v0.156, FR-21 21.2): while a work
 * waits for the files a generator is about to save, the bar says for which
 * and what, how long is left of how long it waits, and puts it down on a
 * press. Each file that arrives is said on a line of its own and moved in on
 * a press - or said to be moved in, when the setting takes what arrives
 * without asking.
 *
 * A wait goes on after a file arrives (v0.177, wish 8226 p.2-p.5): a music
 * generator saves two takes of one prompt. The first file moved in is what
 * the work waited for, the ones after it are takes or covers to choose from;
 * **Not this one** lets a file be and the wait goes on.
 *
 * Above every screen, as the waiting banner is: the generator is in another
 * window, and the person comes back to whichever screen they left.
 */
export function ReceiverBanner() {
  const { t } = useTranslation()
  const client = useQueryClient()
  const armed = useQuery({ ...queries.armedReceiver(), staleTime: 0 })
  // The files said and not answered yet, oldest first.
  const [found, setFound] = useState<ReceiverFound[]>([])
  // How many files each wait has moved in: the next is a further one.
  const [takenIn, setTakenIn] = useState<ReadonlyMap<number, number>>(new Map())
  const [now, setNow] = useState(() => Date.now())

  const countTaken = (arming: number) =>
    setTakenIn((before) => new Map(before).set(arming, (before.get(arming) ?? 0) + 1))

  useEffect(() => {
    // A listener arrives after a promise: one that arrives once the bar has
    // gone - React mounts it twice in development - is let go at once, or
    // every file would be said twice.
    const stops: (() => void)[] = []
    let gone = false
    const keep = (stop: () => void) => {
      if (gone) stop()
      else stops.push(stop)
    }
    void onReceiverFound((arrived) => {
      if (arrived.taken !== null) {
        say.ok(t('receiver.taken', { name: arrived.name, title: arrived.title }))
        setTakenIn((before) =>
          new Map(before).set(arrived.arming, (before.get(arrived.arming) ?? 0) + 1),
        )
        for (const key of refresh.taken(arrived.work_id))
          void client.invalidateQueries({ queryKey: key })
        return
      }
      setFound((before) =>
        before.some((one) => one.path === arrived.path) ? before : [...before, arrived],
      )
    }).then(keep)
    void onReceiverEnded((ended) => {
      void client.invalidateQueries({ queryKey: keys.armedReceiver })
      say.info(
        ended.found === 0
          ? t('receiver.expired')
          : t('receiver.over', { title: ended.title, count: ended.found }),
      )
    }).then(keep)
    return () => {
      gone = true
      for (const stop of stops) stop()
    }
  }, [client, t])

  const waiting = armed.data ?? null

  // The countdown moves while something waits, and only then.
  useEffect(() => {
    if (waiting === null) return
    const tick = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(tick)
  }, [waiting])

  const cancel = useAppMutation({
    mutationFn: disarmReceiver,
    refresh: [keys.armedReceiver],
  })
  const take = useAppMutation({
    mutationFn: ({ arrived, role }: { arrived: ReceiverFound; role: MediaRole }) =>
      takeReceived(arrived.work_id, role, arrived.path),
    failure: 'receiver.takeFailed',
    onSuccess: (_, { arrived }) => {
      say.ok(t('receiver.taken', { name: arrived.name, title: arrived.title }))
      countTaken(arrived.arming)
      for (const key of refresh.taken(arrived.work_id))
        void client.invalidateQueries({ queryKey: key })
      setFound((before) => before.filter((one) => one.path !== arrived.path))
    },
  })

  const roleOf = (arming: number, role: MediaRole) =>
    (takenIn.get(arming) ?? 0) > 0 ? furtherRole(role) : role

  if (found.length === 0 && waiting === null) return null
  return (
    <div className="flex flex-col gap-1.5">
      {found.map((arrived) => {
        const role = roleOf(arrived.arming, arrived.role)
        return (
          <div
            key={arrived.path}
            role="status"
            className="flex items-center gap-3 rounded-md border border-accent bg-raise px-3 py-2 text-sm"
          >
            <Download size={16} className="shrink-0 text-accent" aria-hidden />
            <span className="min-w-0 truncate">
              {t('receiver.arrived', {
                name: arrived.name,
                title: arrived.title,
                what: t(`receiver.what.${role}`),
              })}
            </span>
            <span className="ml-auto flex shrink-0 gap-1.5">
              <Button
                variant="ghost"
                size="sm"
                title={t('receiver.notThisHint')}
                onClick={() =>
                  setFound((before) => before.filter((one) => one.path !== arrived.path))
                }
              >
                {t('receiver.notThis')}
              </Button>
              <Button
                variant="primary"
                size="sm"
                disabled={take.isPending}
                onClick={() => take.mutate({ arrived, role })}
              >
                {t('receiver.take')}
              </Button>
            </span>
          </div>
        )
      })}
      {waiting !== null && (
        <div
          role="status"
          className="flex items-center gap-3 rounded-md border border-line bg-raise px-3 py-2 text-sm"
        >
          <Download size={16} className="shrink-0 text-dim" aria-hidden />
          <span className="min-w-0 truncate">
            {t('receiver.waiting', {
              what: t(`receiver.role.${roleOf(waiting.arming, waiting.role)}`),
              title: waiting.title,
            })}
          </span>
          <span
            className="shrink-0 font-mono text-xs text-dim tabular-nums"
            aria-label={t('receiver.leftLabel', {
              left: leftOf(waiting.until, now, waiting.minutes),
              count: waiting.minutes,
            })}
          >
            {t('receiver.left', {
              left: leftOf(waiting.until, now, waiting.minutes),
              count: waiting.minutes,
            })}
          </span>
          <Button
            variant="ghost"
            size="sm"
            className="ml-auto shrink-0"
            disabled={cancel.isPending}
            onClick={() => cancel.mutate()}
          >
            {(takenIn.get(waiting.arming) ?? 0) > 0 ? t('receiver.done') : t('receiver.cancel')}
          </Button>
        </div>
      )}
    </div>
  )
}
