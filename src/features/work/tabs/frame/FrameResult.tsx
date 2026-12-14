import { useEffect, useRef, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { open } from '@tauri-apps/plugin-dialog'
import { ImagePlus, Trash2 } from 'lucide-react'
import type { Asset, Work } from '@/lib/api/types'
import { detachAsset, fileSrc } from '@/lib/api/assets'
import { sayAlreadyThere } from '@/lib/bring'
import { CLIPS, PICTURES, mediaKindOf } from '@/lib/media'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Panel, SectionLabel } from '@/components/ui/panel'
import { PreviewCard, PreviewCardPopup, PreviewCardTrigger } from '@/components/ui/preview-card'
import { MediaPreview } from '@/components/MediaPreview'
import { useDesktopDrop } from '@/components/useDesktopDrop'
import { useBringing } from '@/components/useBringing'
import { PictureViewer } from '@/features/work/tabs/cover/PictureViewer'

/** The kind a frame's result is kept under among the work's files. */
const FRAME = 'frame'

/** Whether a stored file can be a frame's result: a still or a loop. */
function isResult(path: string): boolean {
  const kind = mediaKindOf(path)
  return kind === 'picture' || kind === 'clip'
}

/**
 * What came back for a frame (v0.136, FR-07 7.3): the still a generator
 * drew, or the loop it made - a picture or an mp4 - as a strip in the
 * frame's dock, kept among the work's files.
 *
 * Brought in the way a cover's candidates are (v0.174): picked from disk,
 * dropped from a folder onto the strip, or a picture pasted with Ctrl+V
 * anywhere in the tab. Hovering a thumbnail shows it large - a loop plays
 * there - and a press opens it full size, a loop with its controls.
 */
export function FrameResult({ work }: { work: Work }) {
  const { t } = useTranslation()
  const region = useRef<HTMLDivElement>(null)
  const assets = useQuery(queries.assets(work.id))
  const results = (assets.data ?? []).filter((asset) => asset.kind === FRAME).reverse()
  const [viewing, setViewing] = useState<string | null>(null)
  const refresh = [keys.assetsFor(work.id), keys.cardCounts(work.id)]
  // A file the space already has comes in no second time, or as the person
  // says where the space asks (v0.191).
  const result = { work_id: work.id, kind: FRAME }
  const { bring, dialog: twinDialog } = useBringing({
    refresh,
    onTold: (told, bringing) => {
      if (told.there.length > 0) sayAlreadyThere(told)
      else if (told.attached.length > 0)
        say.ok(
          'bytes' in bringing
            ? t('frame.result.pasted')
            : t('frame.result.added', { count: told.attached.length }),
        )
    },
  })
  const remove = useAppMutation({
    mutationFn: (id: string) => detachAsset(id),
    refresh,
  })
  const pick = async () => {
    const chosen = await open({
      multiple: true,
      filters: [{ name: t('frame.result.files'), extensions: [...PICTURES, ...CLIPS] }],
    })
    const sources = Array.isArray(chosen) ? chosen : chosen === null ? [] : [chosen]
    if (sources.length > 0) bring.mutate({ sources, asset: result })
  }

  // A file dropped from a folder: the strip's, when the pointer is over it.
  const over = useDesktopDrop(region, (paths) => {
    const taken = paths.filter(isResult)
    if (taken.length > 0) bring.mutate({ sources: taken, asset: result })
    const others = paths.length - taken.length
    if (others > 0) say.warn(t('frame.result.notMedia', { count: others }))
  })

  // A picture or a clip pasted from the generator's page. The tab is open,
  // so one pasted anywhere in it is a result - unless the focus is in a
  // field, where a paste is text.
  useEffect(() => {
    const onPaste = async (event: ClipboardEvent) => {
      const target = event.target as HTMLElement | null
      if (target?.closest('input, textarea, [contenteditable="true"]')) return
      const file = event.clipboardData?.files?.[0]
      if (file === undefined) return
      if (!file.type.startsWith('image/') && !file.type.startsWith('video/')) return
      event.preventDefault()
      try {
        const extension = file.type.split('/')[1] ?? 'png'
        const name = file.name || `pasted-${Date.now()}.${extension}`
        bring.mutate({ bytes: new Uint8Array(await file.arrayBuffer()), name, asset: result })
      } catch (error) {
        say.failed(error)
      }
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [work.id])

  return (
    <Panel role="region" aria-label={t('frame.result.title')} className="flex flex-col gap-2 p-2">
      <header className="flex flex-wrap items-center gap-2">
        <SectionLabel>{t('frame.result.title')}</SectionLabel>
        <Button
          size="xs"
          className="ml-auto"
          onClick={() => void pick()}
          disabled={bring.isPending}
        >
          <ImagePlus />
          {t('frame.result.pick')}
        </Button>
      </header>
      <div
        ref={region}
        className={cn(
          'grid auto-cols-[6rem] grid-flow-col gap-2 overflow-x-auto rounded-md p-1',
          over && 'bg-accent-soft outline-2 outline-dashed outline-accent',
        )}
      >
        {results.map((asset) => (
          <Result
            key={asset.id}
            asset={asset}
            busy={remove.isPending}
            onOpen={() => setViewing(asset.id)}
            onRemove={() => remove.mutate(asset.id)}
          />
        ))}
        <p className="flex w-44 items-center rounded-md border border-dashed border-line-2 px-2 py-1 text-center text-2xs text-faint">
          {results.length === 0 ? t('frame.result.none') : t('frame.result.drop')}
        </p>
      </div>
      <PictureViewer pictures={results} current={viewing} onChange={setViewing} />
      {twinDialog}
    </Panel>
  )
}

function Result({
  asset,
  busy,
  onOpen,
  onRemove,
}: {
  asset: Asset
  busy: boolean
  onOpen: () => void
  onRemove: () => void
}) {
  const { t } = useTranslation()
  const name = asset.label ?? asset.original_name ?? ''
  const clip = mediaKindOf(asset.path) === 'clip'
  // A button, so the result opens full size from the keyboard as well.
  const thumbnail = (
    <Button
      variant="icon"
      size={null}
      onClick={onOpen}
      aria-label={t('frame.result.open', { name })}
      className="relative block aspect-video w-full cursor-zoom-in overflow-hidden rounded-md bg-soft p-0"
    >
      <MediaPreview path={asset.path} alt={name} className="size-full object-cover" />
    </Button>
  )
  return (
    <figure className="flex min-w-0 flex-col gap-1">
      <PreviewCard>
        <PreviewCardTrigger delay={250} render={thumbnail} />
        {/* A shortcut only: the same result opens full size on a press. A
            loop plays here, without its controls, as it will on screen. */}
        <PreviewCardPopup size="lg" side="top" className="p-1.5">
          {clip ? (
            <video
              src={fileSrc(asset.path)}
              aria-label={name}
              autoPlay
              loop
              muted
              playsInline
              className="max-h-[60vh] w-full rounded-md object-contain"
            />
          ) : (
            <img
              src={fileSrc(asset.path)}
              alt=""
              draggable={false}
              className="max-h-[60vh] w-full rounded-md object-contain"
            />
          )}
        </PreviewCardPopup>
      </PreviewCard>
      <figcaption className="flex items-center gap-1">
        <span className="min-w-0 flex-1 truncate text-2xs text-faint" title={name}>
          {name}
        </span>
        <Button
          variant="icon"
          size="icon-xs"
          aria-label={t('frame.result.remove')}
          disabled={busy}
          onClick={onRemove}
        >
          <Trash2 aria-hidden />
        </Button>
      </figcaption>
    </figure>
  )
}
