import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import {
  Aperture,
  Camera,
  Film,
  LayoutGrid,
  Layers,
  Mic,
  Music,
  Package,
  Palette,
  Sparkles,
  Sun,
  Type,
  Users,
  type LucideIcon,
} from 'lucide-react'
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
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { Input } from '@/components/ui/input'
import { Segment, SegmentedControl } from '@/components/ui/segmented-control'
import { Spinner } from '@/components/ui/spinner'
import { BrickDiff } from '@/features/styles/BrickDiff'
import { SchemeView } from '@/features/cover/SchemeView'

const HALVES = ['picture', 'motion', 'sound'] as const

/**
 * The glyph of a subcategory the shipped registry files its packs under. A
 * registry of somebody else's may name one of its own: it is drawn with the
 * pack's glyph and said by its key.
 */
const SUBCATEGORY_ICON: Record<string, LucideIcon> = {
  'photo-trends': Camera,
  'visual-genres': Palette,
  'angles-light': Sun,
  'people-places': Users,
  'optics-grading': Aperture,
  fonts: Type,
  'dressing-ground': Layers,
  composition: LayoutGrid,
  'frame-animation': Film,
  genres: Music,
  'artist-spirit': Sparkles,
  'voice-and-form': Mic,
}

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

/** The subcategories the packs of `half` are filed under, in the order the
 *  registries list them, each with how many packs it holds. */
function subcategoriesOf(
  packs: readonly ListedPack[],
  half: string,
): { key: string; count: number }[] {
  const counts = new Map<string, number>()
  for (const pack of packs) {
    if (pack.entry.half !== half) continue
    counts.set(pack.entry.category, (counts.get(pack.entry.category) ?? 0) + 1)
  }
  return [...counts].map(([key, count]) => ({ key, count }))
}

/**
 * Packs of styles from the registries this machine reads (v0.131, FR-06):
 * the snapshot shipped with kilna, and the folders and sites added in
 * Settings. Narrowed by half, by a subcategory of that half and by words; a
 * pack opens into its bricks, each with where it stands in the open space,
 * and is installed whole or one brick at a time. A brick its owner changed
 * keeps their words; one they deleted comes back only when it is installed
 * by hand - out of the trash, the very brick it was (v0.175).
 *
 * A subcategory belongs to one half (v0.266): the list of them was one
 * select of every category of every half, so "Genres" under Motion showed
 * nothing and nothing said why. They stand under the half now, drawn as its
 * branch, and choosing another half lets go of the one chosen.
 *
 * What narrows the list and what acts on an opened pack stay put while the
 * list scrolls (v0.266): both are the dialog's panel.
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
  const openedPack = useOpenedPack(opened)

  const packs = catalogue.data?.packs ?? []
  const subcategories = half === 'all' ? [] : subcategoriesOf(packs, half)
  // One chosen under a half is that half's: a registry read again without it
  // must not leave the list narrowed by a word nothing shows.
  const chosen = subcategories.some((one) => one.key === category) ? category : ''
  const needle = text.trim().toLowerCase()
  const shown = packs.filter(
    (pack) =>
      (half === 'all' || pack.entry.half === half) &&
      (chosen === '' || pack.entry.category === chosen) &&
      (needle === '' ||
        [sayLabel(pack.entry.title), sayLabel(pack.entry.description), pack.entry.id].some((word) =>
          word.toLowerCase().includes(needle),
        )),
  )
  const reads = (catalogue.data?.reads ?? []).flatMap((read) => {
    const said = readWords(read.state, t)
    return said === null ? [] : [{ read, said }]
  })
  const halfWord = half === 'all' ? '' : t(`packs.halves.${half}`, { defaultValue: half })
  const subcategoryWord = (key: string) => t(`packs.categories.${key}`, { defaultValue: key })
  const subcategoryNote = (key: string) => t(`packs.categoryNotes.${key}`, { defaultValue: '' })

  const filters = (
    <>
      <div className="flex flex-wrap items-center gap-2">
        <SegmentedControl
          aria-label={t('packs.half')}
          value={half}
          onValueChange={(next) => {
            setHalf(next)
            setCategory('')
          }}
        >
          <Segment value="all">{t('packs.halves.all')}</Segment>
          {HALVES.map((one) => (
            <Segment key={one} value={one}>
              {t(`packs.halves.${one}`)}
            </Segment>
          ))}
        </SegmentedControl>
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
      {/* The branch of the half above: a rule down its side, the half named
          in its caption, and nothing at all while every half is shown. */}
      {subcategories.length > 0 && (
        <div
          role="group"
          aria-label={t('packs.subcategoriesOf', { half: halfWord })}
          className="flex flex-col gap-1.5 border-l-2 border-line-2 pl-3"
        >
          <span className="caption">{t('packs.subcategoriesOf', { half: halfWord })}</span>
          <div className="flex flex-wrap gap-1.5">
            {subcategories.map((one) => {
              const Icon = SUBCATEGORY_ICON[one.key] ?? Package
              const note = subcategoryNote(one.key)
              return (
                <Chip
                  key={one.key}
                  pressed={chosen === one.key}
                  onPressedChange={(on) => setCategory(on ? one.key : '')}
                  count={one.count}
                  title={note === '' ? undefined : note}
                >
                  <Icon aria-hidden className="size-3.5 shrink-0" />
                  {subcategoryWord(one.key)}
                </Chip>
              )
            })}
          </div>
          <p className="min-h-4 text-xs text-dim" aria-live="polite">
            {chosen === ''
              ? t('packs.subcategoryHint')
              : subcategoryNote(chosen) || subcategoryWord(chosen)}
          </p>
        </div>
      )}
    </>
  )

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
      panel={
        opened === null ? filters : <OpenedHead pack={openedPack} onBack={() => setOpened(null)} />
      }
    >
      {opened !== null ? (
        <OpenedBricks pack={openedPack} />
      ) : (
        <>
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
        </>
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
            {t(`packs.categories.${pack.entry.category}`, { defaultValue: pack.entry.category })} ·{' '}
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

/**
 * The pack that is open, with what installs it and switches its sets on: read
 * once for the two parts it is drawn in - the row that stays and the styles
 * that scroll under it.
 */
function useOpenedPack(opened: { source: PackSource; pack: string } | null) {
  const { t } = useTranslation()
  const profile = useProfile()
  const read = useQuery({
    queryKey: [...keys.stylePacks, 'opened', opened?.source.kind, opened?.pack],
    queryFn: () => (opened === null ? null : stylePack(opened.source, opened.pack)),
    enabled: opened !== null,
  })
  const install = useAppMutation({
    mutationFn: (only: string[] | null) => {
      if (opened === null) throw new Error('no pack is open')
      return installStylePack(opened.source, opened.pack, only)
    },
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
  const shown = opened === null ? undefined : (read.data ?? undefined)
  return {
    shown,
    reading: opened !== null && read.isPending,
    fits: shown?.bricks.some(({ standing }) => standing !== 'unfit') ?? false,
    install,
    switchOn,
  }
}

type OpenedPackState = ReturnType<typeof useOpenedPack>

/** What stays of an opened pack while its styles scroll: the way back, its
 *  name, the button that installs all of it, and what is to be known first. */
function OpenedHead({ pack, onBack }: { pack: OpenedPackState; onBack: () => void }) {
  const { t } = useTranslation()
  const { shown, fits, install, switchOn } = pack
  return (
    <>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant="ghost" onClick={onBack}>
          {t('packs.back')}
        </Button>
        <h3 className="min-w-0 flex-1 truncate text-sm font-medium">
          {shown === undefined ? '' : sayLabel(shown.entry.title)}
        </h3>
        <Button
          size="sm"
          variant="primary"
          disabled={shown === undefined || !fits || install.isPending}
          onClick={() => install.mutate(null)}
        >
          {t('packs.installPack')}
        </Button>
      </div>
      {shown !== undefined && (
        <p className="text-xs text-dim">{sayLabel(shown.entry.description)}</p>
      )}
      {shown !== undefined && !fits && <p className="text-xs text-warn">{t('packs.unfitNote')}</p>}
      {shown?.off === true && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border border-line p-2">
          <p className="flex-1 text-xs text-warn">{t('packs.offNote')}</p>
          <Button size="sm" disabled={switchOn.isPending} onClick={() => switchOn.mutate(shown)}>
            {t('packs.switchOn')}
          </Button>
        </div>
      )}
    </>
  )
}

/** The styles of an opened pack: the part of it that scrolls. */
function OpenedBricks({ pack }: { pack: OpenedPackState }) {
  const { t } = useTranslation()
  const { shown, reading, install } = pack
  if (shown === undefined) {
    return reading ? <Spinner tone="dim" label={t('packs.reading')} /> : null
  }
  return (
    <ul className="flex flex-col gap-2">
      {shown.bricks.map((one) => (
        <BrickRow
          key={one.brick.key}
          one={one}
          busy={install.isPending}
          onInstall={() => install.mutate([one.brick.key])}
        />
      ))}
    </ul>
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
