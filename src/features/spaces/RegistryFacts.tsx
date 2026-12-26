import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Globe, TriangleAlert } from 'lucide-react'
import type {
  HeldProfile,
  ListedProfile,
  ProfileDifference,
  RegistryProfile,
} from '@/lib/api/types'
import { takeRegistryProfile } from '@/lib/api/profiles'
import { takeBackSpaceType } from '@/lib/api/spaces'
import { formatDay } from '@/lib/format'
import { offerOwn } from '@/lib/offerUndo'
import { calledIn, placeOf } from '@/lib/profileDifference'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say as sayLabel } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Loaded } from '@/components/Loaded'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { KeyValue, KeyValueRow } from '@/components/ui/key-value'

/**
 * A profile of the registry before it is taken (v1.40, ADR 0213): who made it
 * and when, what it adds to the profile kilna ships and what it takes out -
 * and the skills somebody else wrote, whose text goes to the assistant, to be
 * read first.
 */
export function RegistryFacts({ profile: picked }: { profile: ListedProfile }) {
  const { t } = useTranslation()
  // The list as it is now: a type renewed here is no longer behind.
  const listed = useQuery(queries.profileRegistry()).data?.profiles
  const profile = listed?.find((one) => one.entry.id === picked.entry.id) ?? picked
  const { entry, held } = profile
  const read = useQuery({
    ...queries.registryProfile(entry.id, entry.digest),
    enabled: profile.fits,
  })
  return (
    <div className="flex flex-col gap-3">
      <p className="text-xs text-dim">
        {t('spaces.registry.made', {
          version: entry.version,
          author: entry.author,
          day: formatDay(entry.updated_at),
        })}
      </p>
      {!profile.fits ? (
        <p className="rounded-md bg-warn-soft px-3 py-2 text-sm">
          {t('spaces.registry.needsNewer', { version: entry.kilna })}
        </p>
      ) : (
        <Loaded query={read}>{(shown) => <Contents shown={shown} />}</Loaded>
      )}
      {held !== null &&
        (held.newer ? (
          <Newer profile={profile} held={held} />
        ) : (
          <p className="text-xs text-dim">{t('spaces.registry.isTaken', { name: held.name })}</p>
        ))}
    </div>
  )
}

/** The registry is ahead of the type: brought up here, or by making a space. */
function Newer({ profile, held }: { profile: ListedProfile; held: HeldProfile }) {
  const { t, i18n } = useTranslation()
  const client = useQueryClient()
  const { entry, fits } = profile
  const renew = useAppMutation({
    mutationFn: () => takeRegistryProfile(entry.id, i18n.resolvedLanguage ?? 'en'),
    refresh: refresh.spaceTypes,
    failure: 'spaces.renew.failed',
    onSuccess: (renewed) =>
      offerOwn(client, t('spaces.renew.done', { name: renewed.name }), () =>
        takeBackSpaceType(renewed.id),
      ),
  })
  return (
    <div className="flex items-start gap-3">
      <p className="flex-1 text-xs text-dim">
        {t('spaces.registry.willRenew', {
          name: held.name,
          was: held.version,
          now: entry.version,
        })}
      </p>
      <Button size="sm" disabled={!fits || renew.isPending} onClick={() => renew.mutate()}>
        {t('spaces.registry.renewNow')}
      </Button>
    </div>
  )
}

/** What of a skill reaches the assistant: what it is asked, how it is to work
 *  and whether it may go to the web. */
const REACHES = ['template', 'method', 'web'] as const

/** A skill somebody else wrote. One of kilna's offered for other kinds of work
 *  says what it always did, and is nothing to be read first. */
const written = (one: ProfileDifference) =>
  one.collection === 'prompts' &&
  (one.how === 'added' ||
    (one.how === 'changed' && REACHES.some((field) => one.was?.[field] !== one.now?.[field])))

function Contents({ shown }: { shown: RegistryProfile }) {
  const { t } = useTranslation()
  const [reading, setReading] = useState(false)
  const { entry, changes, config, styles } = shown
  const skills = changes.filter(written)
  const own = changes.filter((one) => one.how === 'added' || one.how === 'changed')
  const gone = changes.filter((one) => one.how === 'removed')
  const bricks = styles.reduce((sum, one) => sum + one.count, 0)
  const told = (some: readonly ProfileDifference[]) => {
    const said = byList(some, shown, (list) =>
      t(`settings.shipped.list.${list}`, { defaultValue: list }),
    )
    return said.length === 0 ? '—' : said.join(' · ')
  }
  return (
    <div className="flex flex-col gap-3">
      <KeyValue>
        <KeyValueRow label={t('spaces.registry.base')}>
          {t('spaces.registry.baseHolds', {
            name: t(`spaces.kinds.${entry.extends}`),
            kinds: t('spaces.typeKinds', { count: shown.work_kinds }),
            skills: t('spaces.registry.skills', { count: shown.skills }),
          })}
        </KeyValueRow>
        <KeyValueRow label={t('spaces.registry.own')}>{told(own)}</KeyValueRow>
        {gone.length > 0 && (
          <KeyValueRow label={t('spaces.registry.gone')}>{told(gone)}</KeyValueRow>
        )}
        {bricks > 0 && (
          <KeyValueRow label={t('spaces.registry.styles')}>
            {t('spaces.typeStyles', { count: bricks })}:{' '}
            {styles.map((one) => sayLabel(one.label)).join(', ')}
          </KeyValueRow>
        )}
        <KeyValueRow label={t('spaces.registry.needs')}>
          {t('spaces.registry.andNewer', { version: entry.kilna })}
        </KeyValueRow>
      </KeyValue>
      {skills.length > 0 && (
        <div className="flex items-start gap-3 rounded-lg border border-line bg-warn-soft p-3">
          <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warn" />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <p className="text-sm font-medium">
              {t('spaces.registry.notKilnas', { count: skills.length })}
            </p>
            <p className="text-xs text-dim">{t('spaces.registry.notKilnasHint')}</p>
          </div>
          <Button size="sm" onClick={() => setReading(true)}>
            {t('spaces.registry.read')}
          </Button>
        </div>
      )}
      {reading && (
        <Dialog
          open
          onOpenChange={setReading}
          title={t('spaces.registry.readTitle', { name: sayLabel(entry.name) })}
          description={t('spaces.registry.readHint')}
          size="xl"
          dismiss="close"
        >
          <ul className="flex flex-col gap-3">
            {skills.map((one) => (
              <Skill
                key={one.id}
                name={calledIn(one)}
                was={one.how === 'changed'}
                prompt={config.prompts.find((prompt) => prompt.key === one.key)}
              />
            ))}
          </ul>
        </Dialog>
      )}
    </div>
  )
}

/** The things of each list by name, the first three of them: `Axis: Flow,
 *  Delivery`. */
function byList(
  some: readonly ProfileDifference[],
  shown: RegistryProfile,
  word: (list: string) => string,
): string[] {
  const lists = new Map<string, Set<string>>()
  for (const one of some) {
    const { list } = placeOf(one.collection, [shown.config])
    const key = list || one.key
    const names = lists.get(key) ?? new Set<string>()
    if (list !== '') names.add(calledIn(one))
    lists.set(key, names)
  }
  return [...lists].map(([list, names]) => {
    if (names.size === 0) return word(list)
    const all = [...names]
    const more = all.length > 4 ? ` +${all.length - 3}` : ''
    return `${word(list)}: ${all.slice(0, more === '' ? 4 : 3).join(', ')}${more}`
  })
}

function Skill({
  name,
  was,
  prompt,
}: {
  name: string
  /** One kilna ships, in somebody else's words. */
  was: boolean
  prompt: RegistryProfile['config']['prompts'][number] | undefined
}) {
  const { t } = useTranslation()
  if (prompt === undefined) return null
  return (
    <li className="flex flex-col gap-2 border-line not-first:border-t not-first:pt-3">
      <h3 className="flex flex-wrap items-center gap-2 text-sm font-semibold">
        {name}
        {was && <Badge>{t('spaces.registry.reworded')}</Badge>}
        {prompt.web === true && (
          <Badge variant="warn">
            <Globe aria-hidden className="size-3" />
            {t('spaces.registry.web')}
          </Badge>
        )}
      </h3>
      {prompt.description != null && (
        <p className="text-sm text-dim">{sayLabel(prompt.description)}</p>
      )}
      {[prompt.template, prompt.method].map(
        (text, index) =>
          text != null &&
          text !== '' && (
            <pre
              key={index}
              className="selectable max-h-80 overflow-y-auto rounded-md border border-line bg-bg p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap"
            >
              {text}
            </pre>
          ),
      )}
    </li>
  )
}
