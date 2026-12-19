import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { open, save } from '@tauri-apps/plugin-dialog'
import { Download, ImagePlus, Star, Trash2 } from 'lucide-react'
import type { Asset, CoverView, Work } from '@/lib/api/types'
import { assetBytes, chooseCover, detachAsset, savePicture } from '@/lib/api/assets'
import { sayAlreadyThere } from '@/lib/bring'
import { composeWithMark } from '@/lib/compose'
import { CANDIDATE, COVER, isCoverPicture } from '@/lib/coverPictures'
import { picturesAmong } from '@/lib/drop'
import { PICTURES } from '@/lib/media'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Panel, SectionLabel } from '@/components/ui/panel'
import { useDesktopDrop } from '@/components/useDesktopDrop'
import { useBringing } from '@/components/useBringing'
import { ResultShelf } from '@/features/cover/ResultShelf'
import { PictureViewer } from '@/features/work/tabs/cover/PictureViewer'

interface Props {
  work: Work
  view: CoverView
}

/**
 * What came back from the generator: the candidates, and the one chosen -
 * the release's preview, the picture the catalogue, the calendar and the
 * card's header show. One of them is large - the cover, until another is
 * pressed or has just arrived (v0.234).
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
export function CoverResult({ work, view }: Props) {
  const { t } = useTranslation()
  const region = useRef<HTMLDivElement>(null)
  const assets = useQuery(queries.assets(work.id))
  // The catalogue with them: it says the day a cover changed (v0.235).
  const REFRESHED = [
    keys.assetsFor(work.id),
    keys.covers,
    keys.cardCounts(work.id),
    keys.catalogue,
  ] as const

  const pictures = (assets.data ?? []).filter(isCoverPicture)
  // The newest cover is the cover; an older one is a candidate in all but
  // its kind, from before a cover was chosen rather than attached.
  const final = [...pictures].reverse().find((asset) => asset.kind === COVER)
  const candidates = pictures.filter((asset) => asset !== final).reverse()
  // The one looked at full size (v0.173), by id.
  const [viewing, setViewing] = useState<string | null>(null)
  // The one shown large here.
  const [shown, setShown] = useState<string | null>(null)

  // A picture the space already has comes in no second time: said, or -
  // where the space asks (v0.191) - asked about.
  const candidate = { work_id: work.id, kind: CANDIDATE }
  const { bring, dialog: twinDialog } = useBringing({
    refresh: REFRESHED,
    onTold: (told, bringing) => {
      // What has just arrived is what there is to look at.
      const arrived = told.attached.at(-1)
      if (arrived !== undefined) setShown(arrived.id)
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
    refresh: [...REFRESHED, keys.calendar, keys.works],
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

  const busy = remove.isPending || choose.isPending

  // The variant laid over at export, when the mark goes on that way.
  const laidOver =
    view.mark_box === null
      ? null
      : (view.marks.find((option) => option.id === work.cover.mark.variant) ?? null)

  const pictured = final === undefined ? candidates : [final, ...candidates]
  return (
    <div ref={region} className="min-w-0">
      <Panel
        role="region"
        aria-label={t('cover.result.title')}
        className={cn(
          'flex min-w-0 flex-col gap-2 p-2.5',
          over && 'bg-accent-soft outline-2 outline-dashed outline-accent',
        )}
      >
        <header className="flex flex-wrap items-center gap-2">
          <SectionLabel>{t('cover.result.title')}</SectionLabel>
          {final !== undefined && (
            <ExportButton work={work} view={view} final={final} mark={laidOver} />
          )}
          <Button size="xs" className="ml-auto" onClick={pick} disabled={bring.isPending}>
            <ImagePlus />
            {t('cover.result.pick')}
          </Button>
        </header>
        <ResultShelf
          pictures={pictured}
          shown={shown}
          onShow={setShown}
          onOpen={setViewing}
          openLabel={(name) => t('cover.result.open', { name })}
          mark={(asset) => (asset === final ? t('cover.result.final') : null)}
          actions={(asset) => (
            <>
              {asset !== final && (
                <Button
                  size="xs"
                  variant="soft"
                  disabled={busy}
                  onClick={() => choose.mutate(asset.id)}
                >
                  <Star aria-hidden />
                  {t('cover.result.choose')}
                </Button>
              )}
              <Button
                variant="icon"
                size="icon-xs"
                disabled={busy}
                aria-label={t('cover.result.remove')}
                title={t('cover.result.remove')}
                onClick={() => remove.mutate(asset.id)}
              >
                <Trash2 />
              </Button>
            </>
          )}
        />
        <p
          className={cn(
            'text-center text-xs text-faint',
            pictured.length === 0 && 'rounded-md border border-dashed border-line-2 px-3 py-6',
          )}
        >
          {t('cover.result.drop')}
        </p>
        <PictureViewer
          pictures={pictured}
          current={viewing}
          finalId={final?.id ?? null}
          onChange={setViewing}
          onChoose={(id) => choose.mutate(id)}
          busy={choose.isPending}
        />
        {twinDialog}
      </Panel>
    </div>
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
      <Button size="xs" variant="soft" onClick={run} disabled={busy}>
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
