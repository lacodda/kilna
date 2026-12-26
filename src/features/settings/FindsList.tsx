import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ChevronDown, FileText, Plus, Search } from 'lucide-react'
import { bringFinds } from '@/lib/api/finds'
import type { Find, PlatformLeft, PluginFound } from '@/lib/api/types'
import { sayReason } from '@/lib/errors'
import { asks, chosenOf, comes, isNew, UNANSWERED, type Answers } from '@/lib/finds'
import { formatDay, formatList } from '@/lib/format'
import { queries } from '@/lib/query/queries'
import { say } from '@/lib/toast'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { Select } from '@/components/AppSelect'
import { MenuAction } from '@/components/MenuAction'
import { PickWorkDialog } from '@/components/PickWorkDialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Chip, ChipGroup, chipVariants } from '@/components/ui/chip'
import { FieldGroup } from '@/components/ui/field'
import { Menu, MenuPopup, MenuSeparator, MenuTrigger } from '@/components/ui/menu'
import { Skeleton } from '@/components/ui/skeleton'
import { partsOf } from '@/features/releases/ReleaseNumbers'

interface Props {
  executable: string
  found: PluginFound[]
  left: PlatformLeft[]
  onClose: () => void
}

/** What a row says of what will happen to it, in the colour of its kind. */
const TONE = {
  numbers: 'info',
  release: 'info',
  choose: 'warn',
  new: 'good',
  here: 'soft',
  no_release: 'soft',
  deleted: 'soft',
} as const

/**
 * What a plugin found, before anything is written (v1.40, ADR 0217): each row
 * with whose it is, a tick on the ones that come, and a question on the ones
 * whose work is not certain. One press brings the ticked ones in, as one
 * gesture that one undo takes back.
 */
export function FindsList({ executable, found, left, onClose }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const profile = useProfile()
  const kinds = profile.config.work_kinds
  const [kind, setKind] = useState(kinds[0]?.key ?? '')
  const [answers, setAnswers] = useState<Answers>(UNANSWERED)
  const [asking, setAsking] = useState(false)
  // The row a work is looked for, while it is looked for by name.
  const [picking, setPicking] = useState<number | null>(null)

  const survey = useQuery(queries.surveyFinds(found, kind === '' ? null : kind))
  const finds = survey.data ?? []
  const waiting = finds.filter((find, at) => asks(find, at, answers)).length
  const rows = finds
    .map((find, at) => ({ find, at }))
    // The last question answered, there is nothing left to narrow to.
    .filter(({ find }) => !asking || waiting === 0 || find.standing === 'choose')
  const { shown, sentinel } = useGrowingWindow(rows.length, 'finds')
  const { chosen, numbers, made } = chosenOf(finds, answers)
  const nameless = finds.some(
    (find, at) => isNew(find, at, answers) && !kinds.some((entry) => entry.key === find.found.kind),
  )

  const bring = useAppMutation({
    mutationFn: () => bringFinds(executable, chosen, kind === '' ? null : kind),
    failure: 'finds.failed',
    onSuccess: (kept) => {
      // Works, texts, releases, numbers: everything read so far.
      void client.invalidateQueries()
      const said = [
        kept.numbers > 0 ? t('finds.broughtNumbers', { count: kept.numbers }) : null,
        kept.works.length > 0 ? t('finds.broughtNew', { count: kept.works.length }) : null,
        kept.passed > 0 ? t('finds.passed', { count: kept.passed }) : null,
      ].filter((part) => part !== null)
      if (kept.refused.length > 0) {
        say.warn(
          said.join(' '),
          kept.refused.map((one) => `${one.title}: ${sayReason(one.reason)}`).join('\n'),
        )
      } else {
        say.ok(said.join(' '))
      }
      onClose()
    },
  })

  const answer = (at: number, whose: { id: string; title: string } | null) =>
    setAnswers((before) => ({
      off: new Set([...before.off].filter((one) => one !== at)),
      whose: new Map(before.whose).set(at, whose),
    }))
  const toggle = (at: number) =>
    setAnswers((before) => {
      const off = new Set(before.off)
      if (!off.delete(at)) off.add(at)
      return { ...before, off }
    })

  if (survey.isError) {
    return <p className="text-sm text-bad">{t('finds.unread')}</p>
  }
  if (survey.data === undefined) return <Skeleton className="h-24 w-full" />

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-1.5">
        <h3 className="caption flex-1">{t('finds.found', { count: finds.length })}</h3>
        {waiting > 0 && (
          <ChipGroup
            aria-label={t('finds.show')}
            value={[asking ? 'asking' : 'all']}
            onValueChange={(next) => setAsking(next[0] === 'asking')}
          >
            <Chip value="all">{t('finds.all', { count: finds.length })}</Chip>
            <Chip value="asking">{t('finds.asking', { count: waiting })}</Chip>
          </ChipGroup>
        )}
      </div>

      {rows.length > 0 && (
        <ul className="flex max-h-96 flex-col overflow-y-auto rounded-md border border-line">
          {rows.slice(0, shown).map(({ find, at }) => (
            <FindRow
              // Two rows may share a title; the place tells them apart.
              key={at}
              find={find}
              whose={answers.whose.get(at)}
              brings={comes(find, at, answers)}
              ticked={comes(find, at, answers) && !answers.off.has(at)}
              onToggle={() => toggle(at)}
              onAnswer={(whose) => answer(at, whose)}
              onLook={() => setPicking(at)}
            />
          ))}
          {rows.length > shown && <li ref={sentinel} aria-hidden className="h-px" />}
        </ul>
      )}

      {left.length > 0 && (
        <details>
          <summary className="cursor-pointer text-sm text-dim">
            {t('finds.left', { count: left.length })}
          </summary>
          <ul className="mt-1.5 flex flex-col gap-0.5 text-xs text-dim">
            {left.map((one, at) => (
              <li key={at}>
                {one.title}: {one.why}
              </li>
            ))}
          </ul>
        </details>
      )}

      {nameless && kinds.length > 1 && (
        <FieldGroup label={t('finds.kind')} className="max-w-60">
          <Select
            aria-label={t('finds.kind')}
            value={kind}
            onChange={setKind}
            options={kinds.map((entry) => ({ value: entry.key, label: sayLabel(entry.label) }))}
          />
        </FieldGroup>
      )}

      <p className="text-xs text-dim">{t('finds.hint')}</p>

      <div className="flex flex-wrap items-center gap-2">
        <p className="min-w-0 flex-1 text-sm text-dim">
          {chosen.length === 0
            ? t('finds.noneChosen')
            : [
                t('finds.chosen', { count: chosen.length }),
                [
                  numbers > 0 ? t('finds.toNumbers', { count: numbers }) : null,
                  made > 0 ? t('finds.toNew', { count: made }) : null,
                ]
                  .filter((part) => part !== null)
                  .join(', '),
              ].join(' ')}
        </p>
        <Button variant="ghost" onClick={onClose}>
          {t('dialog.cancel')}
        </Button>
        <Button
          variant="primary"
          disabled={chosen.length === 0 || bring.isPending || survey.isFetching}
          onClick={() => bring.mutate()}
        >
          {t('finds.bring', { count: chosen.length })}
        </Button>
      </div>

      <PickWorkDialog
        open={picking !== null}
        onOpenChange={(open) => {
          if (!open) setPicking(null)
        }}
        title={t('finds.whose')}
        onPick={(work) => {
          if (picking !== null) answer(picking, { id: work.work_id, title: work.title })
        }}
      />
    </div>
  )
}

/** One row: what it is called, what is known of it, what will happen to it. */
function FindRow({
  find,
  whose,
  brings,
  ticked,
  onToggle,
  onAnswer,
  onLook,
}: {
  find: Find
  /** The person's answer: a work, `null` for a new one, nothing said yet. */
  whose: { id: string; title: string } | null | undefined
  brings: boolean
  ticked: boolean
  onToggle: () => void
  onAnswer: (whose: { id: string; title: string } | null) => void
  onLook: () => void
}) {
  const { t } = useTranslation()
  const { title } = find.found
  const about = useAbout(find, whose)

  return (
    <li className="flex items-center gap-2.5 border-b border-line px-3 py-2 last:border-b-0">
      <Checkbox checked={ticked} disabled={!brings} onCheckedChange={onToggle} aria-label={title} />
      <span className="w-48 shrink-0 truncate text-sm font-medium" title={title}>
        {title}
      </span>
      <span className="min-w-0 flex-1 truncate text-xs text-dim" title={about}>
        {about}
      </span>
      {find.standing === 'choose' ? (
        <Menu>
          <MenuTrigger
            aria-label={t('finds.whoseIs', { title })}
            className={cn(
              chipVariants({
                variant: whose === undefined ? 'warn' : whose === null ? 'good' : 'info',
              }),
              'target-min cursor-pointer',
            )}
          >
            <span className="max-w-40 truncate">
              {whose === undefined
                ? t('finds.standing.choose')
                : whose === null
                  ? t('finds.standing.new')
                  : whose.title}
            </span>
            <ChevronDown aria-hidden className="size-3" />
          </MenuTrigger>
          <MenuPopup align="end">
            {find.offered.map((work) => (
              <MenuAction key={work.id} icon={FileText} onClick={() => onAnswer(work)}>
                {work.title}
              </MenuAction>
            ))}
            <MenuAction icon={Search} onClick={onLook}>
              {t('finds.another')}
            </MenuAction>
            <MenuSeparator />
            <MenuAction icon={Plus} onClick={() => onAnswer(null)}>
              {t('finds.asNew')}
            </MenuAction>
          </MenuPopup>
        </Menu>
      ) : (
        <Chip variant={TONE[find.standing]}>{t(`finds.standing.${find.standing}`)}</Chip>
      )}
    </li>
  )
}

/** The line under a row's eye: its numbers, or why it is what it is. */
function useAbout(find: Find, whose: { title: string } | null | undefined): string {
  const { t } = useTranslation()
  const counted = partsOf(find.found.numbers, t).join(', ')
  // The work it is of, when it goes by another name there.
  const of = (work: { title: string } | null) =>
    work === null || work.title === find.found.title ? null : t('finds.of', { title: work.title })
  const line = (...parts: (string | null | undefined)[]) =>
    parts.filter((part) => part !== null && part !== undefined && part !== '').join(' · ')

  switch (find.standing) {
    case 'numbers':
    case 'release':
      return line(of(find.work), counted)
    case 'choose':
      if (whose !== undefined) return line(of(whose), counted)
      return t('finds.like', {
        titles: formatList(find.offered.map((work) => t('finds.quoted', { title: work.title }))),
      })
    case 'new':
      return line(
        find.found.note ?? t('finds.noSuchWork'),
        find.placeless ? t('finds.placeless') : null,
      )
    case 'here':
      return find.since === null
        ? t('finds.standsHere')
        : t('finds.sameSince', { day: formatDay(find.since) })
    case 'no_release':
      return line(of(find.work), t('finds.goesNowhere'))
    case 'deleted':
      return t('finds.thrownAway')
  }
}
