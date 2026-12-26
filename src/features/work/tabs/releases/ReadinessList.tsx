import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { Check, LoaderCircle, RotateCw, Square, TriangleAlert, X } from 'lucide-react'
import { setPluginEnabled } from '@/lib/api/plugins'
import type { CheckVerdict, Need, ScheduledRelease } from '@/lib/api/types'
import { answerTo, checkersOf, linesOf, type Checker } from '@/lib/checks'
import { sayReason } from '@/lib/errors'
import { openExternal } from '@/lib/link'
import { openOutside } from '@/lib/openFile'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { answeredOn, missing, needKey, sayNeed, type AnsweredOn } from '@/lib/readiness'
import { useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { QuietMenu } from '@/components/QuietMenu'
import { ReadyChecklist } from '@/components/ReadyChecklist'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Switch } from '@/components/ui/switch'
import { useWorkChecks } from '@/features/work/tabs/releases/useWorkChecks'

interface Props {
  release: ScheduledRelease
  /** Takes a person to where a gap is closed. */
  onOpen: (need: Need, tab: AnsweredOn) => void
}

/**
 * Whether a release could go out, line by line, with what the plugins found
 * among them (v1.40, ADR 0218): the sound's loudness and the title's size
 * stand beside the cover and the description, each with the name of who says
 * so. Red from a plugin is said and forbids nothing, unless the profile asks
 * for its check.
 *
 * Without a plugin that checks, the checklist stays the one line it is.
 */
export function ReadinessList({ release, onOpen }: Props) {
  const { i18n } = useTranslation()
  const plugins = useQuery(queries.plugins())
  const checkers = checkersOf(plugins.data ?? [], i18n.language)
  if (checkers.length > 0) {
    return <WithChecks release={release} checkers={checkers} onOpen={onOpen} />
  }
  return release.readiness.ready ? null : (
    <ReadyChecklist release={release} className="px-3 pb-2" onOpen={onOpen} />
  )
}

function WithChecks({ release, checkers, onOpen }: Props & { checkers: Checker[] }) {
  const { t } = useTranslation()
  const profile = useProfile()
  const { offers, answers, running, again, stop } = useWorkChecks(release.work_id)
  const folder = useQuery(queries.folder(release.work_id))
  const file = folder.data?.file.path
  const said = linesOf(offers, answers)
  const failures = offers.flatMap((offer) => {
    const why = answerTo(offer, answers)?.failed ?? null
    return why === null ? [] : [{ offer, why }]
  })
  const nameOf = (executable: string) =>
    checkers.find((one) => one.plugin.executable === executable)?.name ?? executable
  // What a plugin was asked for is said by its own lines, once it said any.
  const needs = release.readiness.checks.filter(
    ({ need }) =>
      need.kind !== 'check' ||
      !answers.some(
        (one) => one.plugin === need.key && (one.lines.length > 0 || one.failed !== null),
      ),
  )
  const done =
    needs.filter((check) => check.done).length +
    said.filter(({ line }) => line.verdict === 'ok').length

  return (
    <div className="flex flex-wrap gap-x-5 gap-y-3 px-3 pb-3">
      <section className="flex min-w-72 flex-1 flex-col gap-2">
        <div className="flex items-center gap-2">
          <h4 className="caption flex-1">
            {t('readiness.heading', { done, count: needs.length + said.length + failures.length })}
          </h4>
          <QuietMenu gaps={missing(release.readiness)} owner={release} />
          {running === null ? (
            <Button
              size="xs"
              variant="ghost"
              disabled={offers.length === 0}
              onClick={() => void again()}
            >
              <RotateCw aria-hidden />
              {t('readiness.again')}
            </Button>
          ) : (
            <Button size="xs" variant="ghost" onClick={stop}>
              <Square aria-hidden />
              {t('plugins.stop')}
            </Button>
          )}
        </div>
        <ul
          aria-label={t('readiness.checklist')}
          className="flex flex-col divide-y divide-line rounded-md border border-line"
        >
          {needs.map(({ need, done, quiet }) => (
            <Line
              key={needKey(need)}
              verdict={done ? 'ok' : quiet === true ? 'warn' : 'bad'}
              title={sayNeed(need, profile.config, release, t, 'name')}
              detail={
                done
                  ? null
                  : quiet === true
                    ? t('quiet.silenced')
                    : need.kind === 'check'
                      ? t('readiness.unchecked')
                      : t('readiness.asked')
              }
            >
              {!done && need.kind !== 'check' && (
                <Button
                  size="xs"
                  onClick={() => onOpen(need, answeredOn(need, profile.config, release.work_kind))}
                >
                  {t(need.kind === 'field' ? 'readiness.write' : 'readiness.open')}
                </Button>
              )}
            </Line>
          ))}
          {said.map(({ key, line, offer, old }) => (
            <Line
              key={key}
              verdict={line.verdict}
              title={line.title}
              detail={line.detail}
              by={nameOf(offer.plugin.executable)}
              old={old}
            >
              {line.url !== null ? (
                <Button size="xs" onClick={() => void openExternal(line.url!)}>
                  {t('readiness.more')}
                </Button>
              ) : (
                line.verdict !== 'ok' &&
                file !== undefined &&
                (offer.command.reads ?? ['file']).includes('file') && (
                  <Button size="xs" onClick={() => openOutside(file)}>
                    {t('readiness.openFile')}
                  </Button>
                )
              )}
            </Line>
          ))}
          {failures.map(({ offer, why }) => (
            <Line
              key={offer.id}
              verdict="warn"
              title={t('readiness.couldNot', { label: offer.label })}
              detail={sayReason(why)}
              by={nameOf(offer.plugin.executable)}
            />
          ))}
          {running !== null && (
            <li className="flex items-center gap-2.5 px-3 py-2 text-xs text-dim">
              <LoaderCircle aria-hidden className="size-3.5 shrink-0 motion-safe:animate-spin" />
              {running.message ?? t('readiness.checking')}
            </li>
          )}
        </ul>
      </section>
      <Checkers checkers={checkers} />
    </div>
  )
}

const MARK = {
  ok: { icon: Check, ink: 'text-good', word: 'readiness.done' },
  warn: { icon: TriangleAlert, ink: 'text-warn', word: 'readiness.doubtful' },
  bad: { icon: X, ink: 'text-bad', word: 'readiness.missing' },
} as const satisfies Record<CheckVerdict, unknown>

/** One line: how it stands, what it is, why, who says so and what to do. */
function Line({
  verdict,
  title,
  detail,
  by,
  old = false,
  children,
}: {
  verdict: CheckVerdict
  title: string
  detail: string | null
  /** The plugin that says it; none for kilna's own. */
  by?: string
  /** Said of the file before this one. */
  old?: boolean
  children?: ReactNode
}) {
  const { t } = useTranslation()
  const { icon: Icon, ink, word } = MARK[verdict]
  return (
    <li
      className={cn('flex items-center gap-2.5 px-3 py-2', old && 'text-dim')}
      title={old ? t('readiness.before') : undefined}
    >
      <Icon aria-hidden className={cn('size-3.5 shrink-0', old ? 'text-faint' : ink)} />
      <span className="min-w-0 flex-1">
        <span className="block text-xs font-medium">
          {title}
          <span className="sr-only">{`, ${t(word)}`}</span>
        </span>
        {detail !== null && <span className="block text-xs text-dim">{detail}</span>}
      </span>
      {by !== undefined && <Chip variant="soft">{by}</Chip>}
      {children}
    </li>
  )
}

/** Who checks, each with the switch that lets it. */
function Checkers({ checkers }: { checkers: Checker[] }) {
  const { t } = useTranslation()
  const toggle = useAppMutation({
    mutationFn: ({ executable, on }: { executable: string; on: boolean }) =>
      setPluginEnabled(executable, on),
    failure: 'plugins.saveFailed',
    refresh: [keys.plugins],
  })
  return (
    <aside className="flex w-60 flex-col gap-2">
      <h4 className="caption">{t('readiness.who')}</h4>
      {checkers.map(({ plugin, name, about }) => (
        <div key={plugin.executable} className="flex items-center gap-2.5">
          <span className="min-w-0 flex-1">
            <span className="block truncate text-xs font-semibold">{name}</span>
            {about !== '' && (
              <span className="block truncate text-xs text-dim" title={about}>
                {about}
              </span>
            )}
          </span>
          <Switch
            aria-label={name}
            checked={plugin.enabled}
            disabled={toggle.isPending}
            onCheckedChange={(on) => toggle.mutate({ executable: plugin.executable, on })}
          />
        </div>
      ))}
    </aside>
  )
}
