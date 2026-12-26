import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { runCheck } from '@/lib/api/checks'
import type { CheckAnswer } from '@/lib/api/types'
import { answerTo, askedOf, nextToAsk, triedKey } from '@/lib/checks'
import { offersAt, type Offer } from '@/lib/pluginCommands'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { usePluginRun } from '@/features/work/tabs/build/usePluginRun'

const NONE: CheckAnswer[] = []

/**
 * What the plugins say of a work, asked for again when it no longer holds
 * (v1.40, ADR 0218): one command at a time, and never twice of the same file -
 * the answer is kept, a failure among them. A check the person stopped is not
 * started again by itself.
 */
export function useWorkChecks(workId: string) {
  const { t, i18n } = useTranslation()
  const client = useQueryClient()
  const plugins = useQuery(queries.plugins())
  const offers = offersAt(plugins.data ?? [], 'check', i18n.language)
  const query = queries.workChecks(
    workId,
    offers.map((offer) => askedOf(offer, i18n.language)),
  )
  const answers = useQuery({ ...query, enabled: offers.length > 0 }).data ?? NONE
  const { running, follow, stop, failed } = usePluginRun()
  const tried = useRef(new Set<string>())

  const ask = async (offer: Offer) => {
    const before = answerTo(offer, answers)
    if (before !== undefined) tried.current.add(triedKey(offer, before))
    try {
      const said = await follow((run) => runCheck(workId, askedOf(offer, i18n.language), run))
      client.setQueryData<CheckAnswer[]>(query.queryKey, (now) =>
        now?.map((one) =>
          one.plugin === said.plugin && one.command === said.command ? said : one,
        ),
      )
      // A place may ask for the check, and its mark on the calendar reads it.
      void client.invalidateQueries({ queryKey: keys.releasesForWork(workId) })
      void client.invalidateQueries({ queryKey: keys.calendar })
      void client.invalidateQueries({ queryKey: keys.pluginQuotas })
      return true
    } catch (cause) {
      failed(cause, t('plugins.stopped'))
      return false
    }
  }

  // The next question, once the one before it is answered.
  useEffect(() => {
    if (running !== null) return
    const next = nextToAsk(offers, answers, tried.current)
    if (next !== undefined) void ask(next)
    // eslint-disable-next-line react-hooks/exhaustive-deps -- a run starts over a new answer or a free hand, not over a function made anew
  }, [answers, running])

  /** Ask every one again, what still holds too; stopped, it asks no more. */
  const again = async () => {
    for (const offer of offers) {
      if (answerTo(offer, answers)?.standing === 'nothing') continue
      if (!(await ask(offer))) return
    }
  }

  return { offers, answers, running, again, stop }
}
