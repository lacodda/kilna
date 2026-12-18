import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ExternalLink, Pin } from 'lucide-react'
import { lookPins, putPins } from '@/lib/api/publish'
import type { PinnedComment, PinsRun } from '@/lib/api/types'
import { humanError } from '@/lib/errors'
import { openExternal } from '@/lib/link'
import type { Publisher } from '@/lib/publishers'
import { keys } from '@/lib/query/keys'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Dialog } from '@/components/AppDialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'

interface Props {
  publisher: Publisher
  onClose: () => void
}

/**
 * Each release's pinned comment, put up under it through the plugin it goes
 * out through (v0.229, ADR 0128). The plugin looks once, when the dialog
 * opens, and writes nothing: one to post, one whose words changed here to
 * change in place, one up already. The person keeps ticked what goes; what
 * went up is kept on the releases as one gesture. A platform that lets no
 * program pin a comment leaves a new one to be pinned by hand: each opens
 * where it stands.
 */
export function PostPins({ publisher, onClose }: Props) {
  const { t } = useTranslation()
  const { service, executable } = publisher
  const { running, follow, stop } = usePluginRun()
  const [opened] = useState(() => crypto.randomUUID())
  const [unticked, setUnticked] = useState<ReadonlySet<string>>(new Set())
  const [put, setPut] = useState<PinsRun | null>(null)

  const looked = useQuery({
    queryKey: ['publish', 'pins', executable, opened],
    queryFn: () => follow((run) => lookPins(executable, run)),
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    refetchOnWindowFocus: false,
  })

  const todo = (looked.data?.pins ?? []).filter((one) => one.how !== 'found')
  const found = (looked.data?.pins ?? []).filter((one) => one.how === 'found').length
  const chosen = todo.filter((one) => !unticked.has(one.release))

  const go = useAppMutation({
    mutationFn: () =>
      follow((run) =>
        putPins(
          executable,
          chosen.map(({ release, how, comment }) => ({ release, how, comment })),
          run,
        ),
      ),
    refresh: [...refresh.release, keys.pluginQuotas],
    onSuccess: setPut,
  })

  const toggle = (release: string, on: boolean) =>
    setUnticked((before) => {
      const after = new Set(before)
      if (on) after.delete(release)
      else after.add(release)
      return after
    })

  const posted = put?.pins.filter((one) => one.how === 'posted') ?? []
  const changed = put?.pins.filter((one) => one.how === 'changed').length ?? 0
  const left = put?.left ?? looked.data?.left ?? []
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && running === null) onClose()
      }}
      title={t('publish.pins.title', { service })}
      description={t('publish.pins.body', { service })}
      size="lg"
      dismiss={running !== null ? 'none' : put !== null ? 'close' : 'cancel'}
      footer={
        looked.data !== undefined &&
        todo.length > 0 &&
        put === null && (
          <Button
            variant="primary"
            disabled={chosen.length === 0 || go.isPending}
            onClick={() => go.mutate()}
          >
            <Pin aria-hidden />
            {t('publish.pins.go', { count: chosen.length })}
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        {running !== null && (
          <div className="flex items-center gap-2">
            <RunBar
              running={running}
              label={t(go.isPending ? 'publish.pins.putting' : 'publish.pins.looking', {
                service,
              })}
              onStop={stop}
            />
          </div>
        )}
        {looked.isError && <p className="text-warn">{humanError(looked.error)}</p>}
        {go.isError && <p className="text-warn">{humanError(go.error)}</p>}
        {looked.data !== undefined && put === null && (
          <>
            <p>
              {todo.length === 0
                ? t('publish.pins.none', { service })
                : t('publish.pins.choose', { count: todo.length })}
              {found > 0 && ` ${t('publish.pins.found', { count: found })}`}
            </p>
            {looked.data.message != null && looked.data.message.trim() !== '' && (
              <p className="text-dim">{looked.data.message}</p>
            )}
            {todo.length > 0 && (
              <ul className="flex max-h-[45vh] flex-col gap-1 overflow-y-auto">
                {todo.map((one) => (
                  <PinRow
                    key={one.release}
                    pin={one}
                    ticked={!unticked.has(one.release)}
                    onTick={(on) => toggle(one.release, on)}
                  />
                ))}
              </ul>
            )}
          </>
        )}
        {put !== null && (
          <>
            <p>
              {[
                posted.length > 0 && t('publish.pins.posted', { count: posted.length }),
                changed > 0 && t('publish.pins.changed', { count: changed }),
              ]
                .filter(Boolean)
                .join(' ') || t('publish.pins.nonePut')}
            </p>
            {posted.length > 0 && (
              <ul className="flex max-h-[45vh] flex-col gap-1 overflow-y-auto">
                {posted.map((one) => (
                  <li
                    key={one.release}
                    className="flex items-center gap-2 rounded-md border border-line px-3 py-2"
                  >
                    <span className="min-w-0 flex-1 truncate font-medium">{one.title}</span>
                    {one.url != null && (
                      <Button size="sm" onClick={() => void openExternal(one.url ?? '')}>
                        <ExternalLink aria-hidden />
                        {t('publish.pins.open')}
                      </Button>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
        {left.length > 0 && (
          <details className="flex flex-col gap-1">
            <summary className="cursor-pointer text-dim">
              {t('publish.pins.left', { count: left.length })}
            </summary>
            <ul className="mt-1 flex max-h-[30vh] flex-col gap-1 overflow-y-auto">
              {left.map((one, index) => (
                <li key={`${one.release ?? one.url ?? ''}-${index}`} className="text-xs">
                  <b className="font-semibold">{one.title}</b>
                  <span className="text-dim">{` · ${one.why}`}</span>
                </li>
              ))}
            </ul>
          </details>
        )}
      </div>
    </Dialog>
  )
}

/** One pinned comment to put up: the release, whether it is new or changes
 *  the channel's comment there, its words, and what that comment says now. */
function PinRow({
  pin,
  ticked,
  onTick,
}: {
  pin: PinnedComment
  ticked: boolean
  onTick: (on: boolean) => void
}) {
  const { t } = useTranslation()
  return (
    <li className="rounded-md border border-line px-3 py-2">
      <Checkbox checked={ticked} onCheckedChange={onTick}>
        <span className="flex min-w-0 flex-col gap-0.5">
          <span className="flex items-center gap-2">
            <span className="font-medium">{pin.title}</span>
            <Badge variant={pin.how === 'post' ? 'accent' : 'warn'}>
              {pin.how === 'post' ? t('publish.pins.new') : t('publish.pins.change')}
            </Badge>
          </span>
          <span className="line-clamp-3 text-xs whitespace-pre-line">{pin.text}</span>
          {pin.was != null && (
            <span className="line-clamp-2 text-xs text-dim">
              {t('publish.pins.was', { text: pin.was })}
            </span>
          )}
        </span>
      </Checkbox>
    </li>
  )
}
