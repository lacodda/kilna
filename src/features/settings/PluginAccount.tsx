import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Square } from 'lucide-react'
import { cancelPlugin } from '@/lib/api/plugins'
import { checkPublisher, signInPublisher } from '@/lib/api/publish'
import type { Plugin, PublisherAccount as Account } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'

/** What the block says, in the words of what the plugin does there. */
export interface AccountWords {
  title: string
  how: string
  signedOut: string
  signedInAs: (account: string) => string
}

/**
 * The account a plugin works under at its service, with the buttons that sign
 * in to it and ask who it is.
 *
 * Nothing is asked of the service until a button is pressed - a check may
 * spend of an allowance it counts.
 */
export function PluginAccount({
  plugin,
  service,
  signsIn,
  checks,
  words,
  children,
}: {
  plugin: Plugin
  service: string
  signsIn: boolean
  checks: boolean
  words: AccountWords
  /** What else can be asked of the service; handed whether it can be now. */
  children?: (free: boolean) => ReactNode
}) {
  const { t } = useTranslation()
  const [account, setAccount] = useState<Account | null>(null)
  const [signing, setSigning] = useState<string | null>(null)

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
      if (reply.account != null) say.ok(words.signedInAs(reply.account))
    },
  })

  const free = plugin.usable && plugin.enabled && !check.isPending && !signIn.isPending
  const more = children?.(free)

  return (
    <div className="flex flex-col gap-2 border-t border-line pt-3">
      <h3 className="caption">{words.title}</h3>
      <p className="text-sm text-dim">
        {account === null
          ? words.how
          : account.account == null
            ? words.signedOut
            : words.signedInAs(account.account)}
      </p>
      {account?.message != null && account.message.trim() !== '' && (
        <p className="text-sm text-dim">{account.message}</p>
      )}
      <div className="flex flex-wrap gap-2 empty:hidden">
        {signsIn && (
          <Button size="sm" disabled={!free} onClick={() => signIn.mutate(crypto.randomUUID())}>
            {t('plugins.publish.signIn', { service })}
          </Button>
        )}
        {checks && (
          <Button size="sm" variant="ghost" disabled={!free} onClick={() => check.mutate()}>
            {t('plugins.publish.check')}
          </Button>
        )}
        {more}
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
      {signing !== null && (
        <p className="text-sm text-dim">{t('plugins.publish.waiting', { service })}</p>
      )}
    </div>
  )
}
