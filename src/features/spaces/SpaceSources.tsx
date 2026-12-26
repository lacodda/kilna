import { type ReactNode, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { RefreshCw } from 'lucide-react'
import type { ListedProfile, SpaceType } from '@/lib/api/types'
import { setProfileRegistry } from '@/lib/api/profiles'
import { readWords } from '@/lib/packReads'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say as sayLabel } from '@/lib/useProfile'
import { cn } from '@/lib/utils'
import { PromptDialog } from '@/components/AppDialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Spinner } from '@/components/ui/spinner'
import { TileButton } from '@/components/ui/tile-button'
import { SPACE_KINDS, SpaceGlyph } from '@/features/spaces/look'

/** What a space is made of: a profile kilna ships, a type of this machine, or
 *  a profile of the registry. */
export type MadeOf =
  | { from: 'kilna'; kind: string }
  | { from: 'mine'; type: SpaceType }
  | { from: 'registry'; profile: ListedProfile }

type From = MadeOf['from']

/** More types than this are searched rather than looked through. */
const MANY = 8

/**
 * What a space can be made of, in three lists (v1.40): the profiles kilna
 * ships, the person's own types, and the ones other people put into a
 * registry. The registry is a site, and it is asked when its list is opened
 * and not before.
 */
export function SpaceSources({
  picked,
  onPick,
}: {
  picked: MadeOf
  onPick: (next: MadeOf) => void
}) {
  const { t } = useTranslation()
  const [from, setFrom] = useState<From>(picked.from)
  const [text, setText] = useState('')
  const types = useQuery(queries.spaceTypes()).data ?? []
  const registry = useQuery({ ...queries.profileRegistry(), enabled: from === 'registry' })
  const profiles = registry.data?.profiles ?? []

  // A list seen whole needs no search, and the dialog then opens on the name.
  const searched = from === 'registry' || (from === 'mine' && types.length > MANY)
  const needle = searched ? text.trim().toLowerCase() : ''
  const found = (...words: (string | null)[]) =>
    needle === '' || words.some((word) => word?.toLowerCase().includes(needle))
  const mine = types.filter((type) => found(type.name, type.description))
  const theirs = profiles.filter(({ entry }) =>
    found(sayLabel(entry.name), sayLabel(entry.description), entry.author),
  )
  const shown = { kilna: SPACE_KINDS.length, mine: mine.length, registry: theirs.length }[from]
  const reading = from === 'registry' && registry.isFetching

  return (
    <section className="flex min-w-0 flex-col gap-3" aria-label={t('spaces.madeOf')}>
      <SegmentedControl
        aria-label={t('spaces.sources.which')}
        value={from}
        onValueChange={(next) => setFrom(next as From)}
      >
        <Segment value="kilna">{t('spaces.sources.kilna', { count: SPACE_KINDS.length })}</Segment>
        <Segment value="mine">{t('spaces.sources.mine', { count: types.length })}</Segment>
        <Segment value="registry">
          {registry.data === undefined || registry.data.state.state === 'failed'
            ? t('spaces.sources.registry')
            : t('spaces.sources.registryOf', { count: profiles.length })}
        </Segment>
      </SegmentedControl>
      {searched && (
        <div className="flex items-center gap-2">
          <Input
            className="flex-1"
            type="search"
            value={text}
            placeholder={t('spaces.sources.search')}
            aria-label={t('spaces.sources.search')}
            onChange={(event) => setText(event.target.value)}
          />
          {from === 'registry' && (
            <Button
              variant="ghost"
              disabled={reading}
              onClick={() => {
                void registry.refetch()
              }}
            >
              {reading ? <Spinner size="sm" tone="dim" /> : <RefreshCw aria-hidden />}
              {t('spaces.registry.refresh')}
            </Button>
          )}
        </div>
      )}
      <ul className="flex flex-col gap-1.5">
        {from === 'kilna' &&
          SPACE_KINDS.map((kind) => (
            <Source
              key={kind}
              kind={kind}
              name={t(`spaces.kinds.${kind}`)}
              hint={t(`spaces.kindHint.${kind}`)}
              chosen={picked.from === 'kilna' && picked.kind === kind}
              onPick={() => onPick({ from: 'kilna', kind })}
            />
          ))}
        {from === 'mine' &&
          mine.map((type) => (
            <Source
              key={type.id}
              kind={type.kind}
              name={type.name}
              hint={type.description ?? t('spaces.over', { kind: t(`spaces.kinds.${type.kind}`) })}
              chosen={picked.from === 'mine' && picked.type.id === type.id}
              onPick={() => onPick({ from: 'mine', type })}
            />
          ))}
        {from === 'registry' &&
          theirs.map((profile) => (
            <Source
              key={profile.entry.id}
              kind={profile.entry.extends}
              name={sayLabel(profile.entry.name)}
              hint={sayLabel(profile.entry.description)}
              aside={
                profile.held !== null && (
                  <Badge variant={profile.held.newer ? 'accent' : 'soft'}>
                    {t(profile.held.newer ? 'spaces.registry.newer' : 'spaces.registry.taken')}
                  </Badge>
                )
              }
              chosen={picked.from === 'registry' && picked.profile.entry.id === profile.entry.id}
              onPick={() => onPick({ from: 'registry', profile })}
            />
          ))}
      </ul>
      {shown === 0 && !reading && (
        <p className="text-sm text-dim">
          {needle !== ''
            ? t('spaces.sources.notFound')
            : from === 'mine'
              ? t('spaces.sources.noTypes')
              : registry.data?.state.state !== 'failed' && t('spaces.registry.empty')}
        </p>
      )}
      {from === 'registry' && registry.data !== undefined && (
        <Address
          address={registry.data.address}
          said={readWords(registry.data.state, t)}
          failed={registry.data.state.state === 'failed'}
        />
      )}
    </section>
  )
}

function Source({
  kind,
  name,
  hint,
  aside,
  chosen,
  onPick,
}: {
  kind: string
  name: string
  hint: string
  aside?: ReactNode
  chosen: boolean
  onPick: () => void
}) {
  return (
    <li>
      <TileButton
        aria-pressed={chosen}
        aria-label={name}
        selected={chosen}
        className={cn('w-full flex-row items-center gap-3 p-2.5', !chosen && 'bg-transparent')}
        onClick={onPick}
      >
        <SpaceGlyph space={{ kind, colour: null, mark: null }} size="md" />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="text-sm font-medium">{name}</span>
          <span className="text-xs text-dim">{hint}</span>
        </span>
        {aside}
      </TileButton>
    </li>
  )
}

/** Where the registry is read from, how it was read, and another in its place. */
function Address({
  address,
  said,
  failed,
}: {
  address: string
  said: string | null
  failed: boolean
}) {
  const { t } = useTranslation()
  const [asking, setAsking] = useState(false)
  const change = useAppMutation({
    mutationFn: setProfileRegistry,
    refresh: [keys.profileRegistry],
    failure: 'spaces.registry.changeFailed',
  })
  return (
    <div className="flex flex-col gap-1 text-xs text-dim">
      {said !== null && <p className={failed ? 'text-warn' : undefined}>{said}</p>}
      <p>
        {t('spaces.registry.address')}{' '}
        <code className="font-mono break-all text-text">{address.replace(/^https:\/\//, '')}</code>.{' '}
        <Button variant="link" className="text-xs" onClick={() => setAsking(true)}>
          {t('spaces.registry.change')}
        </Button>
      </p>
      <PromptDialog
        open={asking}
        onOpenChange={setAsking}
        title={t('spaces.registry.changeTitle')}
        description={t('spaces.registry.changeHint')}
        label={t('spaces.registry.addressLabel')}
        initialValue={address}
        confirmLabel={t('spaces.registry.changeConfirm')}
        allowEmpty
        onSubmit={(next) => change.mutateAsync(next)}
      />
    </div>
  )
}
