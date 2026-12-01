import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { ChevronLeft, ChevronRight, Star, X } from 'lucide-react'
import type { Asset } from '@/lib/api/types'
import { fileSrc } from '@/lib/api/assets'
import { Button } from '@/components/ui/button'
import { Dialog, DialogPopup } from '@/components/ui/dialog'

interface Props {
  /** What came back, the cover first, in the order the strip shows them. */
  pictures: readonly Asset[]
  /** The one open, by id; null when the viewer is shut. */
  current: string | null
  /** The cover among them, which cannot be made the cover again. */
  finalId: string | null
  onChange: (id: string | null) => void
  onChoose: (id: string) => void
  busy: boolean
}

/**
 * What came back from the generator at full size (v0.173): the strip in the
 * constructor's dock is one row of thumbnails, and a cover is judged by
 * looking at it, not at a square of it. The arrows walk the strip, Escape
 * shuts the viewer, and a candidate is made the cover from here.
 */
export function PictureViewer({ pictures, current, finalId, onChange, onChoose, busy }: Props) {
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
          <span className="text-sm font-medium">
            {picture.id === finalId ? t('cover.result.final') : t('cover.result.candidate')}
          </span>
          <span className="min-w-0 flex-1 truncate text-xs text-dim" title={name}>
            {name}
          </span>
          <span className="font-mono text-xs text-faint">
            {at + 1} / {pictures.length}
          </span>
          {picture.id !== finalId && (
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
          <img
            src={fileSrc(picture.path)}
            alt={name}
            draggable={false}
            className="min-h-0 min-w-0 max-h-full flex-1 object-contain"
          />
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
