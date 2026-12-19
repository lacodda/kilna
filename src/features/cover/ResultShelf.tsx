import type { ReactNode } from 'react'
import type { Asset } from '@/lib/api/types'
import { fileSrc } from '@/lib/api/assets'
import { mediaKindOf } from '@/lib/media'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { MediaPreview } from '@/components/MediaPreview'

interface Props {
  /** What came back, in the order it is looked through. */
  pictures: readonly Asset[]
  /** The one shown large, by id. */
  shown: string | null
  onShow: (id: string) => void
  /** Open the large one at full size. */
  onOpen: (id: string) => void
  /** What its press is called, for a reader. */
  openLabel: (name: string) => string
  /** The mark over a thumbnail, and beside the name: "final". */
  mark?: (asset: Asset) => string | null
  /** What can be done with the one shown large. */
  actions: (asset: Asset) => ReactNode
}

/** What a picture is called: its label, or the file it came from. */
const nameOf = (asset: Asset) => asset.label ?? asset.original_name ?? ''

/**
 * What came back from a generator (v0.234): one of them large, the rest a row
 * of thumbnails that choose which. A cover was a thumbnail of 75 px in a
 * strip, and whether it was any good was found out one full-size window at a
 * time. A loop plays where it stands.
 */
export function ResultShelf({ pictures, shown, onShow, onOpen, openLabel, mark, actions }: Props) {
  const large = pictures.find((one) => one.id === shown) ?? pictures[0]
  if (large === undefined) return null
  const name = nameOf(large)
  const said = mark?.(large) ?? null
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      <Button
        variant="icon"
        size={null}
        onClick={() => onOpen(large.id)}
        aria-label={openLabel(name)}
        title={openLabel(name)}
        className="flex w-full cursor-zoom-in items-center justify-center ring-in overflow-hidden rounded-md bg-soft p-0"
      >
        {mediaKindOf(large.path) === 'clip' ? (
          <video
            src={fileSrc(large.path)}
            aria-label={name}
            autoPlay
            loop
            muted
            playsInline
            className="max-h-[clamp(12rem,46vh,40rem)] max-w-full object-contain"
          />
        ) : (
          <img
            src={fileSrc(large.path)}
            alt={name}
            draggable={false}
            className="max-h-[clamp(12rem,46vh,40rem)] max-w-full object-contain"
          />
        )}
      </Button>
      <div className="flex min-w-0 items-center gap-1.5">
        {said !== null && (
          <span className="shrink-0 rounded-sm bg-accent px-1 text-2xs font-semibold text-on-accent">
            {said}
          </span>
        )}
        <span className="min-w-0 flex-1 truncate text-2xs text-faint" title={name}>
          {name}
        </span>
        {actions(large)}
      </div>
      {pictures.length > 1 && (
        <ul className="flex flex-wrap gap-1.5">
          {pictures.map((asset) => (
            <li key={asset.id}>
              <Button
                variant="icon"
                size={null}
                aria-pressed={asset.id === large.id}
                aria-label={nameOf(asset)}
                title={nameOf(asset)}
                onClick={() => onShow(asset.id)}
                className={cn(
                  'relative block h-14 w-20 overflow-hidden rounded-md bg-soft p-0',
                  asset.id === large.id && 'outline-2 outline-accent',
                )}
              >
                <MediaPreview path={asset.path} alt="" className="size-full object-cover" />
                {(mark?.(asset) ?? null) !== null && (
                  <span
                    aria-hidden
                    className="absolute bottom-1 left-1 size-2 rounded-full bg-accent"
                  />
                )}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
