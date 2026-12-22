import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { NavLink } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { cn } from 'dowel-ui'
import { Clapperboard, Film, Square } from 'lucide-react'
import type { Missing, PluginReply, ShortView, Work } from '@/lib/api/types'
import { cancelPlugin, onPluginProgress, runPlugin } from '@/lib/api/plugins'
import { nameOf } from '@/lib/media'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { nameOfVariant, worn } from '@/lib/shorts/style'
import { formatSeconds } from '@/lib/timecode'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { Frame } from '@/components/ui/frame'
import { Progress } from '@/components/ui/progress'
import { Loaded } from '@/components/Loaded'
import { Scroll } from '@/components/Scroll'
import { ShortFrame } from '@/features/shorts/ShortFrame'
import { useShortLayers } from '@/features/shorts/useShortLayers'
import { BuiltShort } from '@/features/work/tabs/build/BuiltShort'
import { useBuilder } from '@/features/work/tabs/build/useBuild'
import { VariantCards } from '@/features/work/tabs/build/VariantCards'
import { useWorkEdit } from '@/features/work/tabs/overview/useWorkEdit'
import { PluginOff } from '@/components/PluginOff'

/** The key of a work's fields its variant is kept under when a person gave
 *  it one (`short::VARIANT_KEY`). */
const VARIANT_KEY = 'short_variant'

/** A frame's width: 300 px, or what lets it stand whole in the height the
 *  tab has, its heading and the line under it counted, and beside the other
 *  columns in its width - down to one it can still be made out at, past which
 *  the columns wrap and the tab scrolls. */
const FRAME_WIDTH = 'w-[clamp(10rem,min(calc((100cqh-6rem)*9/16),calc((100cqw-33rem)/2)),18.75rem)]'

/**
 * The Build tab of a short (v0.168): the variants of the space's style as
 * cards, the frame drawn live in the one chosen - the round's by the day it
 * goes out, or one given by hand - and beside it the short as it was built
 * (v0.267), each named with the variant it wears; then what it is built
 * from and lacks, and the build itself, by kilna-plugin-cut, with its
 * progress and a way to stop it.
 */
export function ShortBuildTab({ work }: { work: Work }) {
  const { t } = useTranslation()
  const short = useQuery(queries.short(work.id))
  return (
    <Frame>
      <Scroll label={t('shorts.region')} bound contentClassName="p-0.5">
        <Loaded query={short}>{(view) => <Body work={work} view={view} />}</Loaded>
      </Scroll>
    </Frame>
  )
}

function Body({ work, view }: { work: Work; view: ShortView }) {
  const { t } = useTranslation()
  const builder = useBuilder()
  const stage = useShortLayers(work.id)
  const { patch, setField } = useWorkEdit(work)

  const [running, setRunning] = useState<{
    run: string
    share: number | null
    message: string | null
  } | null>(null)
  const stopped = useRef(false)
  useEffect(() => {
    let stop: (() => void) | undefined
    let gone = false
    void onPluginProgress((step) => {
      setRunning((now) =>
        now?.run === step.run
          ? { ...now, share: step.progress ?? now.share, message: step.message ?? now.message }
          : now,
      )
    }).then((unlisten) => {
      if (gone) unlisten()
      else stop = unlisten
    })
    return () => {
      gone = true
      stop?.()
    }
  }, [])

  const build = useAppMutation({
    mutationFn: async () => {
      if (builder === undefined) throw new Error(t('shorts.noBuilder'))
      const id = crypto.randomUUID()
      stopped.current = false
      setRunning({ run: id, share: null, message: t('shorts.drawing') })
      try {
        await stage()
        return await runPlugin(builder.executable, 'cut', 'cuts', work.id, id)
      } finally {
        setRunning(null)
      }
    },
    refresh: [...refresh.work, ...refresh.finishedFile(work.id), keys.shortFor(work.id)],
    onError: (cause) => {
      if (stopped.current) say.info(t('plugins.stopped'))
      else say.failed(cause)
    },
    onSuccess: (reply: PluginReply) => {
      if (reply.message !== null && reply.message.trim() !== '') say.info(reply.message)
      if (reply.finished !== null)
        say.ok(t('plugins.madeFinished', { name: nameOf(reply.finished) }))
    },
  })

  const stops = view.missing.filter((lack) => lack.what !== 'cover')
  // Read off the work, which a pick changes at once, rather than off the
  // view, which answers after the write: the frame follows the hand.
  const kept = work.meta[VARIANT_KEY]
  const byHand = view.style.variants.find((variant) => variant.key === kept)
  const wears = byHand ?? view.style.variants.find((variant) => variant.key === view.round?.key)
  const look = worn(view.style, wears)
  const stale = view.built_in !== null && wears !== undefined && view.built_in.key !== wears.key

  return (
    <div className="flex flex-wrap items-start gap-6">
      <Column
        label={t('shorts.variant')}
        // No taller than the tab: the list inside scrolls against this.
        className="max-h-[max(20rem,100cqh)] w-60 shrink-0"
      >
        {view.style.variants.length === 0 ? (
          <p className="text-xs text-dim">{t('shorts.styleHasNoVariants')}</p>
        ) : (
          // A long list scrolls by itself: the sample stays in sight while
          // the last of its variants is chosen.
          <Scroll label={t('shorts.variants')} fit className="max-h-[max(16rem,calc(100cqh-4rem))]">
            <VariantCards
              view={view}
              given={byHand?.key ?? null}
              onPick={(key) => setField(VARIANT_KEY, key)}
            />
          </Scroll>
        )}
        <NavLink className="text-xs text-accent hover:underline" to="/settings/shorts">
          {t('shorts.openStyle')}
        </NavLink>
      </Column>

      <Column
        label={t('shorts.sample')}
        said={wears && t('shorts.inVariant', { name: nameOfVariant(wears) })}
        className={cn('shrink-0', FRAME_WIDTH)}
      >
        <ShortFrame look={look} title={view.title} cover={view.cover} />
        <p className="text-xs text-dim">{t('shorts.sampleHint')}</p>
      </Column>

      <Column
        label={t('shorts.built')}
        said={view.built_in && t('shorts.inVariant', { name: view.built_in.label })}
        warns={stale}
        className={cn('shrink-0', FRAME_WIDTH)}
      >
        {view.file === null ? (
          <div className="flex aspect-[9/16] w-full flex-col items-center justify-center gap-2 rounded-lg border border-dashed border-line-2 p-4 text-center text-xs text-dim">
            <Film aria-hidden className="size-6 text-faint" />
            {t('shorts.notBuilt')}
          </div>
        ) : (
          <>
            {/* The file changes under one name's sibling, never under one
                  name: a new build is a new address, and a new player. */}
            <BuiltShort key={view.file} file={view.file} />
            <span className="truncate font-mono text-2xs text-faint" title={nameOf(view.file)}>
              {nameOf(view.file)}
            </span>
          </>
        )}
      </Column>

      <div className="flex min-w-52 flex-1 flex-col gap-4">
        <Column label={t('shorts.madeOf')}>
          <ul className="flex flex-col gap-1 text-xs text-dim">
            <li>{t('shorts.stretches', { seconds: formatSeconds(view.seconds) })}</li>
            <li>{sayWords(t, view)}</li>
            {view.missing.map((lack, at) => (
              <li key={at} className={lack.what === 'cover' ? 'text-warn' : 'text-bad'}>
                {sayMissing(t, lack)}
              </li>
            ))}
          </ul>
        </Column>

        {stale && view.built_in !== null && (
          <p
            role="status"
            className="rounded-md border border-warn bg-warn-soft px-3 py-2 text-sm text-warn"
          >
            {t('shorts.parted', { built: view.built_in.label, wears: nameOfVariant(wears) })}
          </p>
        )}

        <div className="flex flex-wrap items-center gap-2">
          {running !== null ? (
            <>
              <Progress
                size="sm"
                className="min-w-40 flex-1"
                label={t('shorts.building')}
                value={running.share === null ? null : running.share * 100}
              />
              {running.message !== null && (
                <span className="max-w-64 truncate text-xs text-dim">{running.message}</span>
              )}
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  stopped.current = true
                  cancelPlugin(running.run).catch((cause: unknown) => say.failed(cause))
                }}
              >
                <Square aria-hidden />
                {t('plugins.stop')}
              </Button>
            </>
          ) : (
            <Button
              variant="primary"
              // While a pick is being written the build would still be
              // handed the variant before it.
              disabled={
                build.isPending || patch.isPending || builder === undefined || stops.length > 0
              }
              onClick={() => build.mutate()}
            >
              <Clapperboard aria-hidden />
              {stale
                ? t('shorts.rebuildIn', { name: nameOfVariant(wears) })
                : view.file === null
                  ? t('shorts.build')
                  : t('shorts.rebuild')}
            </Button>
          )}
          {builder === undefined && <PluginOff said={t('shorts.noBuilder')} className="text-xs" />}
        </div>
      </div>
    </div>
  )
}

/** A part of the tab under its heading, with the variant it wears said
 *  beside the name. */
function Column({
  label,
  said,
  warns = false,
  className,
  children,
}: {
  label: string
  said?: string | null
  /** What is said is worth noticing: the build and the choice have parted. */
  warns?: boolean
  className?: string
  children: ReactNode
}) {
  return (
    <section aria-label={label} className={cn('flex flex-col gap-1.5', className)}>
      <div className="flex min-w-0 items-baseline gap-2">
        <b className="shrink-0 text-sm font-semibold">{label}</b>
        {said != null && (
          <span
            className={cn('min-w-0 truncate text-xs', warns ? 'text-warn' : 'text-dim')}
            title={said}
          >
            {said}
          </span>
        )}
      </div>
      {children}
    </section>
  )
}

type Say = ReturnType<typeof useTranslation>['t']

/** What a short lacks, in the person's words. */
function sayMissing(t: Say, lack: Missing): string {
  switch (lack.what) {
    case 'cuts':
      return t('shorts.missing.cuts')
    case 'source':
      return t('shorts.missing.source', { title: lack.title })
    case 'folder':
      return t('shorts.missing.folder')
    case 'cover':
      return t('shorts.missing.cover')
  }
}

/** Where the words of a short come from, or why it has none. */
function sayWords(t: Say, view: ShortView): string {
  switch (view.words.state) {
    case 'off':
      return t('shorts.words.off')
    case 'noTimings':
      return t('shorts.words.noTimings')
    case 'noText':
      return t('shorts.words.noText')
    case 'unreadable':
      return t('shorts.words.unreadable', { file: nameOf(view.words.file) })
    case 'found':
      return t('shorts.words.found', { count: view.words.lines, file: nameOf(view.words.file) })
  }
}
