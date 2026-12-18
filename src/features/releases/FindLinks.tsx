import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Link2 } from 'lucide-react'
import { findLinks, keepLinks } from '@/lib/api/publish'
import type { FoundLink, KeptLinks } from '@/lib/api/types'
import { humanError, sayReason } from '@/lib/errors'
import { formatWeekday } from '@/lib/format'
import { today } from '@/lib/month'
import type { Publisher } from '@/lib/publishers'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { say as sayLabel } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'

interface Props {
  publisher: Publisher
  onClose: () => void
}

/**
 * The space's releases found on a plugin's platform (v0.226): what went
 * there from elsewhere - put out by hand, from another tool, before kilna -
 * linked back to its release. The plugin reads the platform once, when the
 * dialog opens; what it found is ticked, and the person keeps what they
 * leave ticked, as one gesture one undo takes back. What it could not tell
 * apart, or found with no release, is said and left alone.
 */
export function FindLinks({ publisher, onClose }: Props) {
  const { t } = useTranslation()
  const { service, executable } = publisher
  const { running, follow, stop } = usePluginRun()
  const [opened] = useState(() => crypto.randomUUID())
  const [unticked, setUnticked] = useState<ReadonlySet<string>>(new Set())
  const [kept, setKept] = useState<KeptLinks | null>(null)

  const found = useQuery({
    queryKey: ['publish', 'links', executable, opened],
    queryFn: () => follow((run) => findLinks(executable, today(), run)),
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    refetchOnWindowFocus: false,
  })

  const links = found.data?.links ?? []
  const chosen = links.filter((one) => !unticked.has(one.release))

  const keep = useAppMutation({
    mutationFn: () =>
      keepLinks(
        executable,
        chosen.map(({ release, url, out_on }) => ({ release, url, out_on })),
      ),
    refresh: [...refresh.release, keys.pluginQuotas],
    onSuccess: (reply) => {
      say.ok(t('publish.links.kept', { count: reply.out + reply.linked }))
      if (reply.refused.length === 0) onClose()
      else setKept(reply)
    },
  })

  const toggle = (release: string, on: boolean) =>
    setUnticked((before) => {
      const after = new Set(before)
      if (on) after.delete(release)
      else after.add(release)
      return after
    })

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && running === null) onClose()
      }}
      title={t('publish.links.title', { service })}
      description={t('publish.links.body', { service })}
      size="lg"
      dismiss={running !== null ? 'none' : kept !== null ? 'close' : 'cancel'}
      footer={
        found.data !== undefined &&
        links.length > 0 &&
        kept === null && (
          <Button
            variant="primary"
            disabled={chosen.length === 0 || keep.isPending}
            onClick={() => keep.mutate()}
          >
            <Link2 aria-hidden />
            {t('publish.links.keep', { count: chosen.length })}
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        {running !== null && (
          <div className="flex items-center gap-2">
            <RunBar
              running={running}
              label={t('publish.links.looking', { service })}
              onStop={stop}
            />
          </div>
        )}
        {found.isError && <p className="text-warn">{humanError(found.error)}</p>}
        {kept !== null && (
          <ul className="flex flex-col gap-1 text-warn">
            {kept.refused.map((reason, index) => (
              <li key={index}>{sayReason(reason)}</li>
            ))}
          </ul>
        )}
        {found.data !== undefined && kept === null && (
          <>
            <p>
              {found.data.releases === 0
                ? t('publish.links.noReleases', { service })
                : links.length === 0
                  ? t('publish.links.none', { service, count: found.data.releases })
                  : t('publish.links.found', { service, count: links.length })}
            </p>
            {found.data.message != null && found.data.message.trim() !== '' && (
              <p className="text-dim">{found.data.message}</p>
            )}
            {links.length > 0 && (
              <ul className="flex max-h-[45vh] flex-col gap-1 overflow-y-auto">
                {links.map((one) => (
                  <LinkRow
                    key={one.release}
                    link={one}
                    ticked={!unticked.has(one.release)}
                    onTick={(on) => toggle(one.release, on)}
                  />
                ))}
              </ul>
            )}
            {found.data.left.length > 0 && (
              <details className="flex flex-col gap-1">
                <summary className="cursor-pointer text-dim">
                  {t('publish.links.left', { count: found.data.left.length })}
                </summary>
                <ul className="mt-1 flex max-h-[30vh] flex-col gap-1 overflow-y-auto">
                  {found.data.left.map((one, index) => (
                    <li key={`${one.release ?? one.url ?? ''}-${index}`} className="text-xs">
                      <b className="font-semibold">{one.title}</b>
                      <span className="text-dim">{` · ${one.why}`}</span>
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </>
        )}
      </div>
    </Dialog>
  )
}

/** One release found there: what it is here, what it is called there, and
 *  whether it is out or booked. */
function LinkRow({
  link,
  ticked,
  onTick,
}: {
  link: FoundLink
  ticked: boolean
  onTick: (on: boolean) => void
}) {
  const { t } = useTranslation()
  const when = link.date == null ? t('studio.noDate') : formatWeekday(link.date)
  return (
    <li className="rounded-md border border-line px-3 py-2">
      <Checkbox checked={ticked} onCheckedChange={onTick}>
        <span className="flex flex-col gap-0.5">
          <span>
            <span className="text-xs text-dim tabular-nums">{when}</span>{' '}
            <span className="font-medium">{link.work_title}</span>{' '}
            <span className="text-xs text-dim">{sayLabel(link.door)}</span>
          </span>
          {link.title != null && link.title !== link.work_title && (
            <span className="text-xs text-dim">{link.title}</span>
          )}
          <span className="text-xs text-dim">
            {link.out_on == null
              ? t('publish.links.booked')
              : t('publish.links.outOn', { day: formatWeekday(link.out_on) })}
            {link.note != null && ` · ${link.note}`}
          </span>
        </span>
      </Checkbox>
    </li>
  )
}
