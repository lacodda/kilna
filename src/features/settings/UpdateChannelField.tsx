import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from 'react-router'
import { setUpdateChannel } from '@/lib/api/diagnostics'
import type { Channel } from '@/lib/api/types'
import { openExternal } from '@/lib/link'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Dialog } from '@/components/AppDialog'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'

/** The newest stable release: GitHub never calls a pre-release the latest. */
const NEWEST_STABLE = 'https://github.com/lacodda/kilna/releases/latest'

/**
 * Which line of kilna's this machine is given updates from (v1.38, ADR 0192):
 * the stable releases, or the early builds of the next major version too.
 *
 * Going over to the alpha is asked about, once and before anything is brought
 * down: a space an alpha has opened is one the stable kilna cannot read. The
 * way back is said where it is looked for - a stable channel chosen on an
 * alpha changes nothing at once, and this says why.
 */
export function UpdateChannelField({
  version,
  onFollow,
}: {
  version: string | undefined
  /** Another channel was chosen: it is asked what is new on it. */
  onFollow: () => void
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const on = useQuery(queries.updateChannel()).data
  const [asking, setAsking] = useState(false)

  const follow = useAppMutation({
    mutationFn: setUpdateChannel,
    refresh: [keys.updateChannel, keys.updates, keys.newKilna],
    failure: 'about.channelFailed',
    onSuccess: () => {
      setAsking(false)
      onFollow()
    },
  })

  if (on === undefined) return null
  const { early, next, stable } = on
  const choose = (channel: Channel) => {
    if (channel === on.channel) return
    // An early build has opened the spaces already: there is nothing left to
    // warn of.
    if (channel === 'alpha' && !early) setAsking(true)
    else follow.mutate(channel)
  }

  const said =
    on.channel === 'alpha'
      ? early
        ? 'about.channelEarly'
        : 'about.channelAwaits'
      : early
        ? 'about.channelLeft'
        : 'about.channelHint'

  return (
    <FieldGroup label={t('about.channel')}>
      <SegmentedControl
        aria-label={t('about.channel')}
        value={on.channel}
        disabled={follow.isPending}
        onValueChange={(channel) => choose(channel as Channel)}
      >
        <Segment value="stable">{t('about.channelName.stable')}</Segment>
        <Segment value="alpha">{t('about.channelName.alpha')}</Segment>
      </SegmentedControl>
      <p className="text-sm text-dim">{t(said, { next })}</p>

      {early && on.channel === 'stable' && (
        <div className="flex flex-col gap-2 rounded-md bg-warn-soft px-3 py-2.5 text-sm">
          <b className="font-semibold text-warn">{t('about.stays', { version, next })}</b>
          <p>{stable === null ? t('about.wayBack') : t('about.wayBackFrom', { stable })}</p>
          <div className="flex flex-wrap gap-2">
            <Button size="sm" onClick={() => void navigate('/settings/data')}>
              {t('about.copiesBefore')}
            </Button>
            <Button size="sm" onClick={() => void openExternal(NEWEST_STABLE)}>
              {stable === null
                ? t('about.downloadStable')
                : t('about.download', { version: stable })}
            </Button>
          </div>
        </div>
      )}

      <Dialog
        open={asking}
        onOpenChange={setAsking}
        title={t('about.goAlpha.title')}
        footer={
          <Button
            variant="primary"
            disabled={follow.isPending}
            onClick={() => follow.mutate('alpha')}
          >
            {t('about.goAlpha.confirm')}
          </Button>
        }
      >
        <ul className="flex list-disc flex-col gap-2 pl-5">
          <li>{t('about.goAlpha.early', { next })}</li>
          <li>{t('about.goAlpha.copied')}</li>
          <li>
            <b className="font-semibold">{t('about.goAlpha.oneWay')}</b> {t('about.goAlpha.back')}
          </li>
        </ul>
      </Dialog>
    </FieldGroup>
  )
}
