import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { ProposalCheck } from '@/lib/api/types'
import { formatNumber } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { cn } from '@/lib/utils'

interface Props {
  messageId: string
  /**
   * The proposal is of one work: no line says whose breach it is, and with
   * nothing to say - no rules to ask, nothing taken, no word spent - the list
   * is not drawn at all. A month says "no rules" aloud: there the list is
   * what the pass is made for.
   */
  single?: boolean
}

/**
 * What the space's rules find in a proposal as it would stand, read before
 * anything is written and drawn over the button that applies it (v0.153,
 * FR-20 20.4; a work's package too since v0.179): the quotas it breaks, the
 * bank's items it takes while they are not free - or two of its works take
 * at once - and the spent words it says. A work's package is read against its
 * month too (v0.180), and only for what it does to it.
 *
 * It advises. The button stays in use: a breach is the person's to allow.
 */
export function ProposalChecklist({ messageId, single = false }: Props) {
  const { t } = useTranslation()
  const check = useQuery(queries.proposalCheck(messageId))
  if (single && (check.data === undefined || quiet(check.data))) return null

  return (
    <section aria-label={t('proposalCheck.title')} className="flex flex-col gap-1 text-xs">
      <b className="font-semibold">{t('proposalCheck.title')}</b>
      {check.isPending ? (
        <span className="text-faint">{t('proposalCheck.checking')}</span>
      ) : check.data === undefined ? null : (
        <Found found={check.data} single={single} />
      )}
    </section>
  )
}

/** Nothing was asked and nothing found. */
function quiet({ quotas, bank, register }: ProposalCheck): boolean {
  return quotas.rules === 0 && bank.length === 0 && register.length === 0
}

function Found({ found, single }: { found: ProposalCheck; single: boolean }) {
  const { t } = useTranslation()
  const { findings, rules } = found.quotas
  return (
    <>
      {rules === 0 ? (
        !single && <span className="text-faint">{t('quota.noRules')}</span>
      ) : findings.length === 0 ? (
        <span className="text-good">{t('proposalCheck.allHold', { rules })}</span>
      ) : (
        <>
          <span
            className={findings.some((one) => one.severity === 'error') ? 'text-bad' : 'text-warn'}
          >
            {t('proposalCheck.breaches', { count: findings.length })}
          </span>
          <ul className="flex flex-col gap-0.5">
            {findings.map((one, index) => (
              <li
                key={`${one.rule_id}:${one.work_id ?? ''}:${String(index)}`}
                className="flex flex-wrap items-baseline gap-1.5"
              >
                <span
                  aria-hidden
                  className={cn(
                    'size-1.5 rounded-full forced-datum',
                    one.severity === 'error' ? 'bg-bad' : 'bg-warn',
                  )}
                />
                <span>{one.label}</span>
                {/* Of one work only the rules of many say whose they are:
                    the month it stands in, or the whole space (v0.180). */}
                {(!single || one.scope !== 'item') && (
                  <span className="text-dim">{one.title ?? t(`quota.together.${one.scope}`)}</span>
                )}
                {one.value !== null && (
                  <span className="rounded-sm bg-soft px-1 font-mono text-2xs">{one.value}</span>
                )}
                {one.metric !== 'forbidden_terms' && (
                  <span className="font-mono text-2xs text-faint">
                    {t('quota.measured', {
                      measured: formatNumber(one.measured, one.metric === 'share' ? 1 : 0),
                      expected: one.expected,
                    })}
                  </span>
                )}
              </li>
            ))}
          </ul>
        </>
      )}
      {found.bank.length > 0 && (
        <>
          <b className="mt-1 font-semibold text-warn">{t('proposalCheck.bankTaken')}</b>
          <ul className="flex flex-col gap-0.5">
            {found.bank.map((one) => (
              <li key={`${one.work_id}:${one.item}`} className="flex flex-wrap gap-1.5">
                <span>{one.item}</span>
                {!single && <span className="text-dim">{one.title}</span>}
                <span className="text-2xs text-faint">
                  {[
                    one.state === 'locked' ? t('bank.locked') : null,
                    one.state === 'cooldown'
                      ? t('bank.restingUntil', { month: one.until ?? '' })
                      : null,
                    one.also === null ? null : t('proposalCheck.bankAlso', { title: one.also }),
                  ]
                    .filter((part) => part !== null)
                    .join(' · ')}
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
      {found.register.length > 0 && (
        <>
          <b className="mt-1 font-semibold text-warn">{t('proposalCheck.registerSaid')}</b>
          <ul className="flex flex-col gap-0.5">
            {found.register.map((one) => (
              <li
                key={`${one.work_id}:${one.word}:${one.scope}`}
                className="flex flex-wrap gap-1.5"
              >
                <span className="rounded-sm bg-soft px-1 font-mono text-2xs">{one.word}</span>
                {!single && <span className="text-dim">{one.title}</span>}
                <span className="text-2xs text-faint">{t(`register.scopes.${one.scope}`)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  )
}
