import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import type {
  BrickStanding,
  Installed,
  ListedPack,
  OpenedBrick,
  OpenedPack,
  PackSource,
  PackStanding,
} from '@/lib/api/types'
import { installStylePack, stylePack } from '@/lib/api/packs'
import { restoreStyleBrick } from '@/lib/api/styles'
import { updateProfileConfig } from '@/lib/api/workspace'
import { wordsOfBrick, wordsOfPackBrick } from '@/lib/brickWords'
import { readWords } from '@/lib/packReads'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { withFamilyOff } from '@/lib/styleBrick'
import { say } from '@/lib/toast'
import { say as sayLabel, useProfile } from '@/lib/useProfile'
import { Dialog } from '@/components/AppDialog'
import { Select } from '@/components/AppSelect'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Spinner } from '@/components/ui/spinner'
import { BrickDiff } from '@/features/styles/BrickDiff'
import { SchemeView } from '@/features/cover/SchemeView'

const HALVES = ['picture', 'motion', 'sound'] as const

const PACK_BADGE: Record<PackStanding, 'soft' | 'good' | 'accent' | 'outline'> = {
  absent: 'outline',
  installed: 'good',
  update: 'accent',
  unfit: 'soft',
}

/** How a source is said: the snapshot by name, a folder or a site by itself. */
function sourceWord(source: PackSource, builtin: string): string {
  return source.kind === 'builtin' ? builtin : source.location
}

/** What an install did, in one line. */
function installedWords(done: Installed, t: TFunction): string {
  const said = [t('packs.installed', { added: done.added, renewed: done.renewed, kept: done.kept })]
  if ((done.restored ?? 0) > 0) said.push(t('packs.restored', { count: done.restored }))
  return said.join(' ')
}

/**
 * Packs of styles from the registries this machine reads (v0.131, FR-06):
 * the snapshot shipped with kilna, and the folders and sites added in
 * Settings. Narrowed by half, category and words; a pack opens into its
 * bricks, each with where it stands in the open space, and is installed
 * whole or one brick at a time. A brick its owner changed keeps their words;
 * one they deleted comes back only when it is installed by hand - out of the
 * trash, the very brick it was (v0.175).
 *
 * A site that cannot be reached is read from the copy kept the last time it
 * was, and said so with the moment the copy is from (v0.175); a pack whose
 * sets are switched off says that too, and switches them on again.
 */
export function PacksDialog({
  open,
  onOpenChange,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const { t } = useTranslation()
  const catalogue = useQuery({ ...queries.stylePacks(), enabled: open })
  const [half, setHalf] = useState<string>('all')
  const [category, setCategory] = useState('')
  const [text, setText] = useState('')
  const [opened, setOpened] = useState<{ source: PackSource; pack: string } | null>(null)

  const packs = catalogue.data?.packs ?? []
  const categories = [...new Set(packs.map((pack) => pack.entry.category))]
  const needle = text.trim().toLowerCase()
  const shown = packs.filter(
    (pack) =>
      (half === 'all' || pack.entry.half === half) &&
      (category === '' || pack.entry.category === category) &&
      (needle === '' ||
        [sayLabel(pack.entry.title), sayLabel(pack.entry.description), pack.entry.id].some((word) =>
          word.toLowerCase().includes(needle),
        )),
  )
  const reads = (catalogue.data?.reads ?? []).flatMap((read) => {
    const said = readWords(read.state, t)
    return said === null ? [] : [{ read, said }]
  })

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) setOpened(null)
        onOpenChange(next)
      }}
      title={t('packs.title')}
      description={t('packs.description')}
      size="lg"
    >
      {opened !== null ? (
        <Opened source={opened.source} pack={opened.pack} onBack={() => setOpened(null)} />
      ) : (
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <SegmentedControl aria-label={t('packs.half')} value={half} onValueChange={setHalf}>
              <Segment value="all">{t('packs.halves.all')}</Segment>
              {HALVES.map((one) => (
                <Segment key={one} value={one}>
                  {t(`packs.halves.${one}`)}
                </Segment>
              ))}
            </SegmentedControl>
            <Select
              className="w-48"
              aria-label={t('packs.category')}
              placeholder={t('packs.anyCategory')}
              value={category}
              onChange={setCategory}
              options={categories.map((one) => ({
                value: one,
                label: t(`packs.categories.${one}`, { defaultValue: one }),
              }))}
            />
            <Input
              className="w-56"
              type="search"
              value={text}
              placeholder={t('packs.search')}
              aria-label={t('packs.search')}
              onChange={(event) => setText(event.target.value)}
            />
            {catalogue.isFetching && (
              <span className="flex items-center gap-1.5 text-xs text-dim">
                <Spinner size="sm" tone="dim" />
                {t('packs.reading')}
              </span>
            )}
          </div>
          {catalogue.data?.offline === true && (
            <p className="text-xs text-dim">{t('packs.offlineNote')}</p>
          )}
          {reads.map(({ read, said }) => (
            <p
              key={sourceWord(read.source, 'builtin')}
              className={read.state.state === 'failed' ? 'text-xs text-warn' : 'text-xs text-dim'}
            >
              {sourceWord(read.source, t('packs.builtin'))}: {said}
            </p>
          ))}
          <ul className="flex flex-col gap-2">
            {shown.map((pack) => (
              <PackRow
                key={`${pack.source.kind}:${pack.entry.id}`}
                pack={pack}
                onOpen={() => setOpened({ source: pack.source, pack: pack.entry.id })}
              />
            ))}
          </ul>
          {catalogue.data !== undefined && shown.length === 0 && (
            <p className="text-sm text-dim">{t('packs.none')}</p>
          )}
        </div>
      )}
    </Dialog>
  )
}

function PackRow({ pack, onOpen }: { pack: ListedPack; onOpen: () => void }) {
  const { t } = useTranslation()
  return (
    <li className="flex items-start gap-3 rounded-md border border-line p-3">
      <div className="min-w-0 flex-1">
        <h3 className="flex flex-wrap items-baseline gap-x-2 text-sm font-medium">
          {sayLabel(pack.entry.title)}
          <span className="text-xs font-normal text-faint">
            {t(`packs.halves.${pack.entry.half}`, { defaultValue: pack.entry.half })} ·{' '}
            {t('packs.bricks', { count: pack.entry.brick_count })}
          </span>
        </h3>
        <p className="text-xs text-dim">{sayLabel(pack.entry.description)}</p>
      </div>
      {pack.off && (
        <Badge variant="warn" title={t('packs.offNote')}>
          {t('packs.off')}
        </Badge>
      )}
      <Badge variant={PACK_BADGE[pack.standing]}>{t(`packs.standing.${pack.standing}`)}</Badge>
      <Button size="sm" onClick={onOpen}>
        {t('packs.open')}
      </Button>
    </li>
  )
}

const BRICK_BADGE: Record<BrickStanding, 'soft' | 'good' | 'accent' | 'outline' | 'warn'> = {
  absent: 'outline',
  installed: 'good',
  update: 'accent',
  changed: 'soft',
  deleted: 'warn',
  unfit: 'soft',
}

function Opened({
  source,
  pack,
  onBack,
}: {
  source: PackSource
  pack: string
  onBack: () => void
}) {
  const { t } = useTranslation()
  const profile = useProfile()
  const opened = useQuery({
    queryKey: [...keys.stylePacks, 'opened', source.kind, pack],
    queryFn: () => stylePack(source, pack),
  })
  const install = useAppMutation({
    mutationFn: (only: string[] | null) => installStylePack(source, pack, only),
    refresh: [keys.styles, keys.workspace],
    onSuccess: (done) => say.ok(installedWords(done, t)),
    failure: 'packs.installFailed',
  })
  // The pack's sets back in the pickers: every family its bricks are filed
  // under, on again - one change to the profile, as the sets panel makes.
  const switchOn = useAppMutation({
    mutationFn: (shown: OpenedPack) =>
      updateProfileConfig(
        profile.id,
        shown.bricks.reduce(
          (config, { brick }) => withFamilyOff(config, brick.type, brick.family, false),
          profile.config,
        ),
      ),
    refresh: [...refresh.profile, keys.stylePacks],
    failure: 'toast.profileSaveFailed',
  })

  if (opened.data === undefined) {
    return opened.isPending ? <Spinner tone="dim" label={t('packs.reading')} /> : null
  }
  const shown = opened.data
  const { entry, bricks } = shown
  const fits = bricks.some(({ standing }) => standing !== 'unfit')

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant="ghost" onClick={onBack}>
          {t('packs.back')}
        </Button>
        <h3 className="flex-1 text-sm font-medium">{sayLabel(entry.title)}</h3>
        <Button
          size="sm"
          variant="primary"
          disabled={!fits || install.isPending}
          onClick={() => install.mutate(null)}
        >
          {t('packs.installPack')}
        </Button>
      </div>
      <p className="text-xs text-dim">{sayLabel(entry.description)}</p>
      {!fits && <p className="text-xs text-warn">{t('packs.unfitNote')}</p>}
      {shown.off && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-line p-2">
          <p className="flex-1 text-xs text-warn">{t('packs.offNote')}</p>
          <Button size="sm" disabled={switchOn.isPending} onClick={() => switchOn.mutate(shown)}>
            {t('packs.switchOn')}
          </Button>
        </div>
      )}
      <ul className="flex flex-col gap-2">
        {bricks.map((one) => (
          <BrickRow
            key={one.brick.key}
            one={one}
            busy={install.isPending}
            onInstall={() => install.mutate([one.brick.key])}
          />
        ))}
      </ul>
    </div>
  )
}

/**
 * One brick of an opened pack. One its owner changed can be read beside the
 * pack's words, and given the pack's words back (v0.175).
 */
function BrickRow({
  one: { brick, standing, mine, scheme },
  busy,
  onInstall,
}: {
  one: OpenedBrick
  busy: boolean
  onInstall: () => void
}) {
  const { t } = useTranslation()
  const [comparing, setComparing] = useState(false)
  const restore = useAppMutation({
    mutationFn: (id: string) => restoreStyleBrick(id),
    refresh: [keys.styles],
    onSuccess: () => {
      setComparing(false)
      say.ok(t('packs.tookTheirs'))
    },
    failure: 'styles.restoreFailed',
  })
  const changed = standing === 'changed' && mine !== null

  return (
    <li className="flex flex-col gap-2 rounded-md border border-line p-2.5">
      <div className="flex items-start gap-3">
        {/* A frame is shown as the constructor draws a layout (v0.214). */}
        {scheme !== null && (
          <SchemeView scheme={scheme} label={sayLabel(brick.label)} className="w-16 shrink-0" />
        )}
        <div className="min-w-0 flex-1">
          <p className="text-sm">{sayLabel(brick.label)}</p>
          <p className="font-mono text-xs text-dim">{brick.description}</p>
          {brick.when != null && <p className="text-xs text-faint">{brick.when}</p>}
        </div>
        <Badge variant={BRICK_BADGE[standing]}>{t(`packs.brickStanding.${standing}`)}</Badge>
        {changed && (
          <Button
            size="sm"
            variant="ghost"
            aria-expanded={comparing}
            onClick={() => setComparing(!comparing)}
          >
            {t('packs.compare')}
          </Button>
        )}
        <Button
          size="sm"
          disabled={
            busy || standing === 'installed' || standing === 'unfit' || standing === 'changed'
          }
          onClick={onInstall}
        >
          {standing === 'update'
            ? t('packs.takeNewer')
            : standing === 'deleted'
              ? t('packs.bringBack')
              : t('packs.installOne')}
        </Button>
      </div>
      {changed && comparing && (
        <div className="flex flex-col gap-2 rounded-md bg-soft p-2">
          <BrickDiff
            mine={wordsOfBrick(mine, sayLabel)}
            theirs={wordsOfPackBrick(brick, sayLabel)}
          />
          <div className="flex justify-end">
            <Button
              size="sm"
              variant="primary"
              disabled={restore.isPending}
              onClick={() => restore.mutate(mine.id)}
            >
              {t('packs.takeTheirs')}
            </Button>
          </div>
        </div>
      )}
    </li>
  )
}
