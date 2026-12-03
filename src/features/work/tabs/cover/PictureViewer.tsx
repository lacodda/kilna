import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronLeft, ChevronRight, Star, X } from 'lucide-react'
import type { Asset } from '@/lib/api/types'
import { fileSrc } from '@/lib/api/assets'
import { mediaKindOf } from '@/lib/media'
import { Button } from '@/components/ui/button'
import { Dialog, DialogPopup } from '@/components/ui/dialog'

interface Props {
  /** What came back, the cover first, in the order the strip shows them. */
  pictures: readonly Asset[]
  /** The one open, by id; null when the viewer is shut. */
  current: string | null
  /** The cover among them, which cannot be made the cover again; absent
   *  where nothing is chosen among them, as in a frame's results. */
  finalId?: string | null
  onChange: (id: string | null) => void
  /** Make one the cover; absent, nothing is chosen here. */
  onChoose?: (id: string) => void
  busy?: boolean
}

/**
 * What came back from the generator at full size (v0.173): the strip in the
 * constructor's dock is one row of thumbnails, and a cover is judged by
 * looking at it, not at a square of it. The arrows walk the strip, Escape
 * shuts the viewer, and a candidate is made the cover from here.
 *
 * A frame's results open here too (v0.174), and a loop among them plays at
 * full size, with its controls, over and over - a clip was judged from a
 * thumbnail a few centimetres wide.
 */
export function PictureViewer({
  pictures,
  current,
  finalId,
  onChange,
  onChoose,
  busy = false,
}: Props) {
  const { t } = useTranslation()
  const at = pictures.findIndex((picture) => picture.id === current)
  const picture = at < 0 ? undefined : pictures[at]
  // The first focus is the close button's, as in the file viewer (v0.172):
  // a ring on an arrow is the first thing seen of a picture opened to be
  // looked at.
  const close = useRef<HTMLButtonElement>(null)
  const step = (by: -1 | 1) => {
    const next = pictures[at + by]
    if (next !== undefined) onChange(next.id)
  }

  useEffect(() => {
    if (picture === undefined) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'ArrowLeft') {
        event.preventDefault()
        step(-1)
      } else if (event.key === 'ArrowRight') {
        event.preventDefault()
        step(1)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  if (picture === undefined) return null
  const name = picture.label ?? picture.original_name ?? ''

  return (
    <Dialog open onOpenChange={(open) => !open && onChange(null)}>
      <DialogPopup
        size="full"
        className="gap-2 p-3"
        aria-label={t('cover.result.viewer')}
        initialFocus={close}
      >
        <div className="flex items-center gap-2">
          {finalId !== undefined && (
            <span className="text-sm font-medium">
              {picture.id === finalId ? t('cover.result.final') : t('cover.result.candidate')}
            </span>
          )}
          <span className="min-w-0 flex-1 truncate text-xs text-dim" title={name}>
            {name}
          </span>
          <span className="font-mono text-xs text-faint">
            {at + 1} / {pictures.length}
          </span>
          {onChoose !== undefined && picture.id !== finalId && (
            <Button size="sm" variant="soft" disabled={busy} onClick={() => onChoose(picture.id)}>
              <Star aria-hidden />
              {t('cover.result.choose')}
            </Button>
          )}
          <Button
            ref={close}
            variant="icon"
            size="icon-sm"
            onClick={() => onChange(null)}
            aria-label={t('cover.result.closeViewer')}
            title={t('cover.result.closeViewer')}
          >
            <X aria-hidden />
          </Button>
        </div>
        <div className="flex min-h-0 flex-1 items-center gap-2">
          <Button
            variant="icon"
            size="icon-md"
            onClick={() => step(-1)}
            disabled={at <= 0}
            aria-label={t('cover.result.previous')}
            title={t('cover.result.previous')}
          >
            <ChevronLeft className="size-6" aria-hidden />
          </Button>
          {mediaKindOf(picture.path) === 'clip' ? (
            // `key`: the next clip starts from its beginning, not from where
            // the last one was.
            <video
              key={picture.id}
              src={fileSrc(picture.path)}
              aria-label={name}
              controls
              autoPlay
              loop
              playsInline
              className="min-h-0 min-w-0 max-h-full flex-1 object-contain"
            />
          ) : (
            <img
              src={fileSrc(picture.path)}
              alt={name}
              draggable={false}
              className="min-h-0 min-w-0 max-h-full flex-1 object-contain"
            />
          )}
          <Button
            variant="icon"
            size="icon-md"
            onClick={() => step(1)}
            disabled={at >= pictures.length - 1}
            aria-label={t('cover.result.next')}
            title={t('cover.result.next')}
          >
            <ChevronRight className="size-6" aria-hidden />
          </Button>
        </div>
      </DialogPopup>
    </Dialog>
  )
}
