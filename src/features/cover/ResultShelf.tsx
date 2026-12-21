import type { ReactNode } from 'react'
import type { Asset } from '@/lib/api/types'
import { shownAsset } from '@/lib/shown'
import { Badge } from '@/components/ui/badge'
import { Picture, Pictures } from '@/components/Pictures'

interface Props {
  /** What came back, in the order it is looked through. */
  pictures: readonly Asset[]
  /** The one shown large, by id. */
  shown: string | null
  onShow: (id: string) => void
  /** The mark over a thumbnail, beside the name and in the viewer: "final". */
  mark?: (asset: Asset) => string | null
  /** What can be done with the one shown large. */
  actions: (asset: Asset) => ReactNode
  /** What can be done with the one looked at at full size. */
  extra?: (asset: Asset) => ReactNode
}

/**
 * What came back from a generator (v0.234): one of them large, the rest a row
 * of thumbnails that choose which. A cover was a thumbnail of 75 px in a
 * strip, and whether it was any good was found out one full-size window at a
 * time. A loop plays where it stands, and in the viewer the large one opens.
 */
export function ResultShelf({ pictures, shown, onShow, mark, actions, extra }: Props) {
  const large = pictures.find((one) => one.id === shown) ?? pictures[0]
  if (large === undefined) return null
  const entries = pictures.map((asset) => ({ ...shownAsset(asset), asset }))
  const name = shownAsset(large).name
  const said = mark?.(large) ?? null
  return (
    <Pictures
      entries={entries}
      caption={({ asset }) => mark?.(asset) ?? null}
      extra={extra === undefined ? undefined : ({ asset }) => extra(asset)}
      loops
    >
      <div className="flex min-w-0 flex-col gap-1.5">
        {/* Judged, not glanced at: the picture itself. */}
        <Picture
          of={shownAsset(large)}
          across="original"
          fit="contain"
          plays
          className="w-full items-center"
          pictureClassName="max-h-[clamp(12rem,46vh,40rem)] max-w-full"
        />
        <div className="flex min-w-0 items-center gap-1.5">
          {said !== null && <Badge variant="accent">{said}</Badge>}
          <span className="min-w-0 flex-1 truncate text-2xs text-faint" title={name}>
            {name}
          </span>
          {actions(large)}
        </div>
        {entries.length > 1 && (
          <ul className="flex flex-wrap gap-1.5">
            {entries.map((entry) => (
              <li key={entry.key}>
                <Picture
                  across={80}
                  of={entry}
                  selected={entry.key === large.id}
                  press={{
                    label: entry.name,
                    run: () => onShow(entry.key),
                    pressed: entry.key === large.id,
                  }}
                  className="h-14 w-20"
                >
                  {(mark?.(entry.asset) ?? null) !== null && (
                    <span
                      aria-hidden
                      className="absolute bottom-1 left-1 size-2 rounded-full bg-accent"
                    />
                  )}
                </Picture>
              </li>
            ))}
          </ul>
        )}
      </div>
    </Pictures>
  )
}
