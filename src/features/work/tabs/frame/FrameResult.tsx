import { useEffect, useRef, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { open } from '@tauri-apps/plugin-dialog'
import { ImagePlus, Trash2 } from 'lucide-react'
import type { Work } from '@/lib/api/types'
import { detachAsset } from '@/lib/api/assets'
import { sayAlreadyThere } from '@/lib/bring'
import { CLIPS, PICTURES, mediaKindOf } from '@/lib/media'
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

/** The kind a frame's result is kept under among the work's files. */
const FRAME = 'frame'

/** Whether a stored file can be a frame's result: a still or a loop. */
function isResult(path: string): boolean {
  const kind = mediaKindOf(path)
  return kind === 'picture' || kind === 'clip'
}

/**
 * What came back for a frame (v0.136, FR-07 7.3): the still a generator
 * drew, or the loop it made - a picture or an mp4 - kept among the work's
 * files. The newest is large, and a loop plays there (v0.234).
 *
 * Brought in the way a cover's candidates are (v0.174): picked from disk,
 * dropped from a folder onto the panel, or a picture pasted with Ctrl+V
 * anywhere in the tab. A press on the large one opens it full size, a loop
 * with its controls.
 */
export function FrameResult({ work }: { work: Work }) {
  const { t } = useTranslation()
  const region = useRef<HTMLDivElement>(null)
  const assets = useQuery(queries.assets(work.id))
  const results = (assets.data ?? []).filter((asset) => asset.kind === FRAME).reverse()
  const [viewing, setViewing] = useState<string | null>(null)
  const [shown, setShown] = useState<string | null>(null)
  const refresh = [keys.assetsFor(work.id), keys.cardCounts(work.id)]
  // A file the space already has comes in no second time, or as the person
  // says where the space asks (v0.191).
  const result = { work_id: work.id, kind: FRAME }
  const { bring, dialog: twinDialog } = useBringing({
    refresh,
    onTold: (told, bringing) => {
      const arrived = told.attached.at(-1)
      if (arrived !== undefined) setShown(arrived.id)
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

  // A file dropped from a folder: the panel's, when the pointer is over it.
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
    <div ref={region} className="min-w-0">
      <Panel
        role="region"
        aria-label={t('frame.result.title')}
        className={cn(
          'flex min-w-0 flex-col gap-2 p-2.5',
          over && 'bg-accent-soft outline-2 outline-dashed outline-accent',
        )}
      >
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
        <ResultShelf
          pictures={results}
          shown={shown}
          onShow={setShown}
          onOpen={setViewing}
          openLabel={(name) => t('frame.result.open', { name })}
          actions={(asset) => (
            <Button
              variant="icon"
              size="icon-xs"
              aria-label={t('frame.result.remove')}
              title={t('frame.result.remove')}
              disabled={remove.isPending}
              onClick={() => remove.mutate(asset.id)}
            >
              <Trash2 aria-hidden />
            </Button>
          )}
        />
        <p
          className={cn(
            'text-center text-xs text-faint',
            results.length === 0 && 'rounded-md border border-dashed border-line-2 px-3 py-6',
          )}
        >
          {results.length === 0 ? t('frame.result.none') : t('frame.result.drop')}
        </p>
        <PictureViewer pictures={results} current={viewing} onChange={setViewing} />
        {twinDialog}
      </Panel>
    </div>
  )
}
