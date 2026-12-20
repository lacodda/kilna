import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { Plugin } from '@/lib/api/types'
import { Button } from '@/components/ui/button'
import { PluginAccount } from '@/features/settings/PluginAccount'
import { CheckAvailability } from '@/features/releases/CheckAvailability'
import { FindLinks } from '@/features/releases/FindLinks'
import { RefreshNumbers } from '@/features/releases/RefreshNumbers'
import { ReadComments } from '@/features/comments/ReadComments'
import { PostPins } from '@/features/releases/PostPins'

/** What a publishing plugin may be asked besides its account, as its manifest
 *  offers it, each opening a dialog of its own. */
const ERRANDS = [
  { key: 'links', label: 'publish.links.menu' },
  { key: 'numbers', label: 'publish.numbers.open' },
  { key: 'availability', label: 'availability.check.menu' },
  { key: 'comments', label: 'comments.platform.open' },
  { key: 'pins', label: 'publish.pins.menu' },
] as const

type Errand = (typeof ERRANDS)[number]['key']

/**
 * Where a publishing plugin puts releases out, and which account the open
 * space is signed in as there (v0.224, ADR 0124).
 *
 * A sign-in is the space's: another space signs in on its own, to its own
 * account, and the plugin keeps each apart.
 */
export function PublisherAccount({ plugin }: { plugin: Plugin }) {
  const { t } = useTranslation()
  const [errand, setErrand] = useState<Errand | null>(null)
  const publish = plugin.manifest?.publish ?? null
  if (publish === null) return null

  const { service } = publish
  const offers = publish.offers ?? []
  const publisher = { executable: plugin.executable, service, offers }
  const done = () => setErrand(null)

  return (
    <>
      <PluginAccount
        plugin={plugin}
        service={service}
        signsIn={offers.includes('sign_in')}
        checks={offers.includes('check')}
        words={{
          title: t('plugins.publish.title', { service }),
          how: t('plugins.publish.how', { service }),
          signedOut: t('plugins.publish.signedOut', { service }),
          signedInAs: (account) => t('plugins.publish.signedInAs', { account }),
        }}
      >
        {(free) =>
          ERRANDS.filter((one) => offers.includes(one.key)).map((one) => (
            <Button
              key={one.key}
              size="sm"
              variant="ghost"
              disabled={!free}
              onClick={() => setErrand(one.key)}
            >
              {t(one.label, { service })}
            </Button>
          ))
        }
      </PluginAccount>
      {errand === 'links' && <FindLinks publisher={publisher} onClose={done} />}
      {errand === 'numbers' && <RefreshNumbers publisher={publisher} onClose={done} />}
      {errand === 'availability' && <CheckAvailability publisher={publisher} onClose={done} />}
      {errand === 'comments' && <ReadComments publisher={publisher} onClose={done} />}
      {errand === 'pins' && <PostPins publisher={publisher} onClose={done} />}
    </>
  )
}

/** The account a plugin works under at a service that puts nothing out: a
 *  generator's (v0.240). */
export function ServiceAccount({ plugin }: { plugin: Plugin }) {
  const { t } = useTranslation()
  const service = plugin.manifest?.account?.service
  if (service === undefined) return null
  return (
    <PluginAccount
      plugin={plugin}
      service={service}
      signsIn
      checks
      words={{
        title: t('plugins.account.title', { service }),
        how: t('plugins.account.how', { service }),
        signedOut: t('plugins.account.signedOut', { service }),
        signedInAs: (account) => t('plugins.account.signedInAs', { account }),
      }}
    />
  )
}
