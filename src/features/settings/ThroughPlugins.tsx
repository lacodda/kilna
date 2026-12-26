import { useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { open, save } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { FileInput, FolderInput, Library } from 'lucide-react'
import { readThroughPlugin, writeThroughPlugin } from '@/lib/api/finds'
import type { PluginPlace, PluginRead } from '@/lib/api/types'
import { offersAt, type Offer } from '@/lib/pluginCommands'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { say } from '@/lib/toast'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { TileButton } from '@/components/ui/tile-button'
import { FindsList } from '@/features/settings/FindsList'
import { RunBar, usePluginRun } from '@/features/work/tabs/build/usePluginRun'

/** The commands of the space's data that the plugins offer at `target`. */
function useOffers(target: 'import' | 'export'): Offer[] {
  const { i18n } = useTranslation()
  const plugins = useQuery(queries.plugins())
  return offersAt(plugins.data ?? [], target, i18n.language)
}

const filtersOf = (place: PluginPlace, name: string) =>
  place.type === 'file' && place.extensions !== undefined && place.extensions.length > 0
    ? [{ name, extensions: place.extensions }]
    : undefined

/** What stands on a tile: whether it asks for a file, a folder or nothing. */
function PlaceIcon({ place }: { place: PluginPlace | undefined }) {
  const Icon = place === undefined ? Library : place.type === 'file' ? FileInput : FolderInput
  return <Icon aria-hidden className="size-4 shrink-0 text-dim" />
}

/** What a plugin read, and where. */
interface Read extends PluginRead {
  offer: Offer
  /** Told apart from the reading before it: the same file read again starts
   *  with nothing said about its rows. */
  at: number
}

/**
 * Bringing in through a plugin (v1.40, ADR 0217): a table of numbers, a
 * service's library, a folder of texts. The plugin reads and says what it
 * found; the rows are shown with whose each is, and kilna writes the ones left
 * ticked. Nothing is drawn while no plugin offers it.
 */
export function ImportThroughPlugin() {
  const { t } = useTranslation()
  const client = useQueryClient()
  const offers = useOffers('import')
  const { running, follow, stop, failed } = usePluginRun()
  const [chosen, setChosen] = useState<string | null>(null)
  const [place, setPlace] = useState<string | null>(null)
  const [read, setRead] = useState<Read | null>(null)
  const section = useRef<HTMLElement>(null)
  if (offers.length === 0) return null

  const current = offers.find((offer) => offer.id === chosen)

  const readAt = async (offer: Offer, at: string | null) => {
    setChosen(offer.id)
    setPlace(at)
    setRead(null)
    try {
      const answer = await follow((run) =>
        readThroughPlugin(offer.plugin.executable, offer.command.key, at, run),
      )
      if (answer.message !== null && answer.message.trim() !== '') say.info(answer.message)
      setRead((before) => ({ ...answer, offer, at: (before?.at ?? 0) + 1 }))
    } catch (cause) {
      failed(cause, t('plugins.stopped'))
    } finally {
      // Its run may have spent of its service.
      void client.invalidateQueries({ queryKey: keys.pluginQuotas })
    }
  }

  // The list was a screen long and is gone: without this the window stays
  // where its foot was, below the section the person was in.
  const close = () => {
    flushSync(() => {
      setRead(null)
      setChosen(null)
      setPlace(null)
    })
    section.current?.scrollIntoView({ block: 'nearest' })
  }

  const start = async (offer: Offer) => {
    const asked = offer.command.place
    if (asked === undefined) return readAt(offer, null)
    try {
      const at = await open({
        title: offer.label,
        directory: asked.type === 'folder',
        filters: filtersOf(asked, offer.label),
      })
      if (typeof at === 'string') await readAt(offer, at)
    } catch (cause) {
      say.failed(cause)
    }
  }

  return (
    <section ref={section} className="flex max-w-3xl flex-col gap-3">
      <h3 className="caption">{t('finds.title')}</h3>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-2">
        {offers.map((offer) => (
          <TileButton
            key={offer.id}
            selected={offer.id === chosen}
            disabled={running !== null}
            className="flex items-center gap-2.5 px-3 py-2.5 text-left"
            onClick={() => void start(offer)}
          >
            <PlaceIcon place={offer.command.place} />
            <span className="min-w-0">
              <span className="block truncate text-sm font-semibold">{offer.label}</span>
              {offer.description !== undefined && (
                <span className="block text-xs text-dim">{offer.description}</span>
              )}
            </span>
          </TileButton>
        ))}
      </div>

      {current !== undefined && place !== null && (
        <div className="flex items-center gap-2.5">
          <code className="selectable min-w-0 flex-1 truncate font-mono text-xs" title={place}>
            {place}
          </code>
          <Button size="sm" disabled={running !== null} onClick={() => void start(current)}>
            {t(
              current.command.place?.type === 'folder'
                ? 'finds.anotherFolder'
                : 'finds.anotherFile',
            )}
          </Button>
        </div>
      )}

      {running !== null && current !== undefined && (
        <div className="flex items-center gap-2.5">
          <RunBar
            running={running}
            label={t('plugins.progress', { label: current.label })}
            onStop={stop}
          />
        </div>
      )}

      {read !== null && (
        <FindsList
          key={read.at}
          executable={read.offer.plugin.executable}
          found={read.found}
          left={read.left}
          onClose={close}
        />
      )}
    </section>
  )
}

/**
 * Taking the space's works out through a plugin (v1.40, ADR 0217): a button
 * for each command, beside kilna's own export.
 */
export function ExportThroughPlugin() {
  const { t } = useTranslation()
  const client = useQueryClient()
  const offers = useOffers('export')
  const { running, follow, stop, failed } = usePluginRun()
  const [label, setLabel] = useState('')
  if (offers.length === 0) return null

  const start = async (offer: Offer) => {
    const asked = offer.command.place
    try {
      const at =
        asked === undefined
          ? null
          : asked.type === 'folder'
            ? await open({ directory: true, title: offer.label })
            : await save({ title: offer.label, filters: filtersOf(asked, offer.label) })
      if (asked !== undefined && typeof at !== 'string') return
      setLabel(offer.label)
      const wrote = await follow((run) =>
        writeThroughPlugin(offer.plugin.executable, offer.command.key, at, run),
      )
      const said =
        wrote.message !== null && wrote.message.trim() !== ''
          ? wrote.message
          : t('finds.takenOut', { label: offer.label })
      const shows = wrote.files[0] ?? at
      if (shows === null) say.ok(said)
      else {
        say.withAction(said, t('data.show'), () => {
          revealItemInDir(shows).catch((cause: unknown) => say.failed(cause))
        })
      }
    } catch (cause) {
      failed(cause, t('plugins.stopped'))
    } finally {
      void client.invalidateQueries({ queryKey: keys.pluginQuotas })
    }
  }

  return (
    <FieldGroup label={t('finds.out')} help={t('finds.outHint')}>
      {running === null ? (
        <div className="flex flex-wrap gap-2">
          {offers.map((offer) => (
            <Button key={offer.id} title={offer.description} onClick={() => void start(offer)}>
              {offer.label}
            </Button>
          ))}
        </div>
      ) : (
        <div className="flex items-center gap-2.5">
          <RunBar running={running} label={t('plugins.progress', { label })} onStop={stop} />
        </div>
      )}
    </FieldGroup>
  )
}
