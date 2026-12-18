import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Square } from 'lucide-react'
import { cancelPlugin } from '@/lib/api/plugins'
import { checkPublisher, signInPublisher } from '@/lib/api/publish'
import type { Plugin, PublisherAccount as Account } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { FindLinks } from '@/features/releases/FindLinks'
import { RefreshNumbers } from '@/features/releases/RefreshNumbers'
import { ReadComments } from '@/features/comments/ReadComments'
import { PostPins } from '@/features/releases/PostPins'

/**
 * Where a publishing plugin puts releases out, and which account the open
 * space is signed in as there (v0.224, ADR 0124).
 *
 * A sign-in is the space's: another space signs in on its own, to its own
 * account, and the plugin keeps each apart. Nothing is asked of the platform
 * until a button is pressed - a check may spend of an allowance the platform
 * counts.
 */
export function PublisherAccount({ plugin }: { plugin: Plugin }) {
  const { t } = useTranslation()
  const [account, setAccount] = useState<Account | null>(null)
  const [signing, setSigning] = useState<string | null>(null)
  const [linking, setLinking] = useState(false)
  const [counting, setCounting] = useState(false)
  const [hearing, setHearing] = useState(false)
  const [pinning, setPinning] = useState(false)
  const publish = plugin.manifest?.publish ?? null

  const check = useAppMutation({
    mutationFn: () => checkPublisher(plugin.executable, crypto.randomUUID()),
    refresh: [keys.pluginQuotas],
    onSuccess: (reply) => setAccount(reply),
  })

  const signIn = useAppMutation({
    mutationFn: async (run: string) => {
      setSigning(run)
      try {
        return await signInPublisher(plugin.executable, run)
      } finally {
        setSigning(null)
      }
    },
    refresh: [keys.pluginQuotas],
    onSuccess: (reply) => {
      setAccount(reply)
      if (reply.account != null) say.ok(t('plugins.publish.signedInAs', { account: reply.account }))
    },
  })

  if (publish === null) return null
  const offers = publish.offers ?? []
  const runs = plugin.usable && plugin.enabled
  const busy = check.isPending || signIn.isPending

  return (
    <div className="flex flex-col gap-2 border-t border-line pt-3">
      <h3 className="caption">{t('plugins.publish.title', { service: publish.service })}</h3>
      <p className="text-sm text-dim">
        {account === null
          ? t('plugins.publish.how', { service: publish.service })
          : account.account == null
            ? t('plugins.publish.signedOut', { service: publish.service })
            : t('plugins.publish.signedInAs', { account: account.account })}
      </p>
      {account?.message != null && account.message.trim() !== '' && (
        <p className="text-sm text-dim">{account.message}</p>
      )}
      {['check', 'sign_in', 'links', 'numbers', 'comments', 'pins'].some((one) =>
        offers.includes(one),
      ) && (
        <div className="flex flex-wrap gap-2">
          {offers.includes('sign_in') && (
            <Button
              size="sm"
              disabled={!runs || busy}
              onClick={() => signIn.mutate(crypto.randomUUID())}
            >
              {t('plugins.publish.signIn', { service: publish.service })}
            </Button>
          )}
          {offers.includes('check') && (
            <Button
              size="sm"
              variant="ghost"
              disabled={!runs || busy}
              onClick={() => check.mutate()}
            >
              {t('plugins.publish.check')}
            </Button>
          )}
          {offers.includes('links') && (
            <Button
              size="sm"
              variant="ghost"
              disabled={!runs || busy}
              onClick={() => setLinking(true)}
            >
              {t('publish.links.menu', { service: publish.service })}
            </Button>
          )}
          {offers.includes('numbers') && (
            <Button
              size="sm"
              variant="ghost"
              disabled={!runs || busy}
              onClick={() => setCounting(true)}
            >
              {t('publish.numbers.open', { service: publish.service })}
            </Button>
          )}
          {offers.includes('comments') && (
            <Button
              size="sm"
              variant="ghost"
              disabled={!runs || busy}
              onClick={() => setHearing(true)}
            >
              {t('comments.platform.open', { service: publish.service })}
            </Button>
          )}
          {offers.includes('pins') && (
            <Button
              size="sm"
              variant="ghost"
              disabled={!runs || busy}
              onClick={() => setPinning(true)}
            >
              {t('publish.pins.menu', { service: publish.service })}
            </Button>
          )}
          {signing !== null && (
            <Button
              size="sm"
              variant="ghost"
              onClick={() => {
                cancelPlugin(signing).catch((cause: unknown) => say.failed(cause))
              }}
            >
              <Square aria-hidden />
              {t('plugins.stop')}
            </Button>
          )}
        </div>
      )}
      {linking && (
        <FindLinks
          publisher={{
            executable: plugin.executable,
            service: publish.service,
            offers,
          }}
          onClose={() => setLinking(false)}
        />
      )}
      {counting && (
        <RefreshNumbers
          publisher={{
            executable: plugin.executable,
            service: publish.service,
            offers,
          }}
          onClose={() => setCounting(false)}
        />
      )}
      {hearing && (
        <ReadComments
          publisher={{
            executable: plugin.executable,
            service: publish.service,
            offers,
          }}
          onClose={() => setHearing(false)}
        />
      )}
      {pinning && (
        <PostPins
          publisher={{
            executable: plugin.executable,
            service: publish.service,
            offers,
          }}
          onClose={() => setPinning(false)}
        />
      )}
      {signing !== null && (
        <p className="text-sm text-dim">
          {t('plugins.publish.waiting', { service: publish.service })}
        </p>
      )}
    </div>
  )
}
