import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { open, save } from '@tauri-apps/plugin-dialog'
import { Download, ImagePlus, Star, Trash2 } from 'lucide-react'
import type { Asset, CoverView, Work } from '@/lib/api/types'
import { assetBytes, chooseCover, detachAsset, fileSrc, savePicture } from '@/lib/api/assets'
import { sayAlreadyThere } from '@/lib/bring'
import { composeWithMark } from '@/lib/compose'
import { picturesAmong } from '@/lib/drop'
import { PICTURES } from '@/lib/media'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Panel, SectionLabel } from '@/components/ui/panel'
import { PreviewCard, PreviewCardPopup, PreviewCardTrigger } from '@/components/ui/preview-card'
import { useDesktopDrop } from '@/components/useDesktopDrop'
import { useBringing } from '@/components/useBringing'
import { PictureViewer } from '@/features/work/tabs/cover/PictureViewer'

/** The kinds a picture of the Cover tab has: the final one, and the rest. */
const COVER = 'cover'
const CANDIDATE = 'candidate'

interface Props {
  work: Work
  view: CoverView
  /** A strip in the constructor's dock (v0.135): one row of pictures that
   *  scrolls sideways, rather than a grid. */
  strip?: boolean
}

/**
 * What came back from the generator: the candidates, and the one chosen -
 * the release's preview, the picture the catalogue, the calendar and the
 * card's header show.
 *
 * Three ways in, as a scene's frames have: a file picked, a file dropped
 * from a folder onto the panel, and a picture pasted with Ctrl+V straight
 * from the generator's page. Each arrives as a candidate; one of them is
 * made the cover, and the cover it replaces is a candidate again.
 *
 * The cover is exported with the channel's mark laid over it in the corner
 * the constructor shows, when the mark goes on that way - the one picture
 * that leaves for the platform.
 */
export function CoverResult({ work, view, strip = false }: Props) {
  const { t } = useTranslation()
  const region = useRef<HTMLDivElement>(null)
  const assets = useQuery(queries.assets(work.id))
  const REFRESHED = [keys.assetsFor(work.id), keys.covers, keys.cardCounts(work.id)] as const

  const pictures = (assets.data ?? []).filter(
    (asset) => asset.kind === COVER || asset.kind === CANDIDATE,
  )
  // The newest cover is the cover; an older one is a candidate in all but
  // its kind, from before a cover was chosen rather than attached.
  const final = [...pictures].reverse().find((asset) => asset.kind === COVER)
  const candidates = pictures.filter((asset) => asset !== final).reverse()
  // The one looked at full size (v0.173), by id.
  const [viewing, setViewing] = useState<string | null>(null)

  // A picture the space already has comes in no second time: said, or -
  // where the space asks (v0.191) - asked about.
  const candidate = { work_id: work.id, kind: CANDIDATE }
  const { bring, dialog: twinDialog } = useBringing({
    refresh: REFRESHED,
    onTold: (told, bringing) => {
      if (told.there.length > 0) sayAlreadyThere(told)
      else if (told.attached.length > 0)
        say.ok(
          'bytes' in bringing
            ? t('cover.result.pasted')
            : t('cover.result.added', { count: told.attached.length }),
        )
    },
  })
  const choose = useAppMutation({
    mutationFn: (id: string) => chooseCover(id),
    refresh: [...REFRESHED, keys.calendar, keys.catalogue, keys.works],
    onSuccess: () => say.ok(t('cover.result.chosen')),
  })
  const remove = useAppMutation({
    mutationFn: (id: string) => detachAsset(id),
    refresh: REFRESHED,
  })

  const pick = async () => {
    const chosen = await open({
      multiple: true,
      filters: [{ name: t('cover.result.pictures'), extensions: PICTURES }],
    })
    // One bringing for the lot: one question, if the space asks, and one
    // toast.
    const sources = Array.isArray(chosen) ? chosen : chosen === null ? [] : [chosen]
    if (sources.length > 0) bring.mutate({ sources, asset: candidate })
  }

  // A file dropped from a folder: the panel's, when the pointer is over it.
  const over = useDesktopDrop(region, (paths) => {
    const { pictures: dropped, others } = picturesAmong(paths)
    if (dropped.length > 0) bring.mutate({ sources: dropped, asset: candidate })
    if (others > 0) say.warn(t('cover.result.notPictures', { count: others }))
  })

  // A picture pasted from the generator's page. The tab is open, so a
  // picture on the clipboard pasted anywhere in it is a candidate - unless
  // the focus is in a field, where a paste is text.
  useEffect(() => {
    const onPaste = async (event: ClipboardEvent) => {
      const target = event.target as HTMLElement | null
      if (target?.closest('input, textarea, [contenteditable="true"]')) return
      const file = event.clipboardData?.files?.[0]
      if (file === undefined || !file.type.startsWith('image/')) return
      event.preventDefault()
      try {
        const extension = file.type.split('/')[1] ?? 'png'
        const name = file.name || `pasted-${Date.now()}.${extension}`
        bring.mutate({ bytes: new Uint8Array(await file.arrayBuffer()), name, asset: candidate })
      } catch (error) {
        say.failed(error)
      }
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [work.id])

  // The variant laid over at export, when the mark goes on that way.
  const laidOver =
    view.mark_box === null
      ? null
      : (view.marks.find((option) => option.id === work.cover.mark.variant) ?? null)

  return (
    <Panel
      role="region"
      aria-label={t('cover.result.title')}
      className={cn('flex flex-col gap-2', strip ? 'p-2' : 'p-3')}
    >
      <header className="flex flex-wrap items-center gap-2">
        <SectionLabel>{t('cover.result.title')}</SectionLabel>
        {!strip && <span className="text-2xs text-faint">{t('cover.result.hint')}</span>}
        {/* In the dock the export stands in the head: the strip is one row. */}
        {strip && final !== undefined && (
          <ExportButton work={work} view={view} final={final} mark={laidOver} />
        )}
        <Button size="xs" className="ml-auto" onClick={pick} disabled={bring.isPending}>
          <ImagePlus />
          {t('cover.result.pick')}
        </Button>
      </header>
      <div
        ref={region}
        className={cn(
          strip
            ? 'grid auto-cols-[4.5rem] grid-flow-col gap-2 overflow-x-auto rounded-md p-1'
            : 'grid grid-cols-[repeat(auto-fill,minmax(7rem,1fr))] gap-2 rounded-md p-1',
          over && 'bg-accent-soft outline-2 outline-dashed outline-accent',
        )}
      >
        {final !== undefined && (
          <Picture
            asset={final}
            final
            strip={strip}
            onOpen={() => setViewing(final.id)}
            onRemove={() => remove.mutate(final.id)}
            busy={remove.isPending || choose.isPending}
          />
        )}
        {candidates.map((asset) => (
          <Picture
            key={asset.id}
            asset={asset}
            final={false}
            strip={strip}
            onOpen={() => setViewing(asset.id)}
            onChoose={() => choose.mutate(asset.id)}
            onRemove={() => remove.mutate(asset.id)}
            busy={remove.isPending || choose.isPending}
          />
        ))}
        <p
          className={cn(
            'rounded-md border border-dashed border-line-2 text-center text-xs text-faint',
            strip ? 'flex w-44 items-center px-2 py-1 text-2xs' : 'col-span-full px-3 py-4',
          )}
        >
          {t('cover.result.drop')}
        </p>
      </div>
      {!strip && final !== undefined && (
        <ExportButton work={work} view={view} final={final} mark={laidOver} />
      )}
      <PictureViewer
        pictures={final === undefined ? candidates : [final, ...candidates]}
        current={viewing}
        finalId={final?.id ?? null}
        onChange={setViewing}
        onChoose={(id) => choose.mutate(id)}
        busy={choose.isPending}
      />
      {twinDialog}
    </Panel>
  )
}

function Picture({
  asset,
  final,
  strip,
  busy,
  onOpen,
  onChoose,
  onRemove,
}: {
  asset: Asset
  final: boolean
  /** In the dock's strip the thumbnail is small: hovering it shows it large
   *  (v0.173). */
  strip: boolean
  busy: boolean
  /** Look at it full size. */
  onOpen: () => void
  onChoose?: () => void
  onRemove: () => void
}) {
  const { t } = useTranslation()
  const name = asset.original_name ?? ''
  // A button, so the picture opens full size from the keyboard as well.
  const thumbnail = (
    <Button
      variant="icon"
      size={null}
      onClick={onOpen}
      aria-label={t('cover.result.open', { name: asset.label ?? name })}
      className={cn(
        'relative block aspect-square w-full cursor-zoom-in overflow-hidden rounded-md bg-soft p-0',
        final && 'outline-2 outline-accent',
      )}
    >
      <img
        src={fileSrc(asset.path)}
        alt={name}
        className="size-full object-cover"
        draggable={false}
      />
      {final && (
        <span className="absolute bottom-1 left-1 rounded-sm bg-accent px-1 text-2xs font-semibold text-on-accent">
          {t('cover.result.final')}
        </span>
      )}
    </Button>
  )
  return (
    <figure className="flex min-w-0 flex-col gap-1">
      {strip ? (
        <PreviewCard>
          <PreviewCardTrigger delay={250} render={thumbnail} />
          {/* A shortcut only: the same picture opens full size on a press. */}
          <PreviewCardPopup size="lg" side="top" className="p-1.5">
            <img
              src={fileSrc(asset.path)}
              alt=""
              draggable={false}
              className="max-h-[60vh] w-full rounded-md object-contain"
            />
          </PreviewCardPopup>
        </PreviewCard>
      ) : (
        thumbnail
      )}
      <figcaption className="flex items-center gap-1">
        <span
          className="min-w-0 flex-1 truncate text-2xs text-faint"
          title={asset.original_name ?? ''}
        >
          {asset.label ?? asset.original_name ?? ''}
        </span>
        {onChoose !== undefined && (
          <Button
            variant="icon"
            size="icon-xs"
            disabled={busy}
            aria-label={t('cover.result.choose')}
            title={t('cover.result.choose')}
            onClick={onChoose}
          >
            <Star />
          </Button>
        )}
        <Button
          variant="icon"
          size="icon-xs"
          disabled={busy}
          aria-label={t('cover.result.remove')}
          title={t('cover.result.remove')}
          onClick={onRemove}
        >
          <Trash2 />
        </Button>
      </figcaption>
    </figure>
  )
}

/**
 * Save the cover for the platform: with the channel's mark laid over it when
 * the mark goes on that way, as it is otherwise.
 */
function ExportButton({
  work,
  view,
  final,
  mark,
}: {
  work: Work
  view: CoverView
  final: Asset
  mark: CoverView['marks'][number] | null
}) {
  const { t } = useTranslation()
  const [busy, setBusy] = useState(false)
  const file = mark?.file ?? null
  const box = view.mark_box

  const run = async () => {
    const stem = `${view.title || work.title} ${view.format.replace(':', 'x')}`.trim()
    const path = await save({
      defaultPath: `${stem}.png`,
      filters: [{ name: 'PNG', extensions: ['png'] }],
    })
    if (path === null) return
    setBusy(true)
    try {
      const picture = await assetBytes(final.id)
      let bytes: Uint8Array
      if (file !== null && box !== null) {
        const sign = await assetBytes(file.id)
        bytes = await composeWithMark(
          { bytes: picture, name: final.path },
          { bytes: sign, name: file.path },
          box,
        )
      } else {
        bytes = new Uint8Array(picture)
      }
      await savePicture(path, bytes)
      say.ok(t('cover.result.exported'))
    } catch (error) {
      say.failed(error)
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="sm" variant="primary" onClick={run} disabled={busy}>
        <Download />
        {file !== null && box !== null
          ? t('cover.result.exportWithMark')
          : t('cover.result.export')}
      </Button>
      {box !== null && file === null && (
        <span className="text-2xs text-warn">{t('cover.result.markHasNoFile')}</span>
      )}
    </div>
  )
}
