import { Eye } from 'lucide-react'
import { createContext, useContext, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { copiesAsPicture, copyPicture } from '@/lib/copyPicture'
import { endsCarryOut, pressOut } from '@/lib/dragOut'
import type { Shown } from '@/lib/shown'
import { cn } from '@/lib/utils'
import { TileButton } from '@/components/ui/tile-button'
import { MediaPreview } from '@/components/MediaPreview'
import { RowContextMenu, type RowAction } from '@/components/RowMenu'
import { useFileMenu } from '@/components/useFileMenu'
import { Viewer, type ViewerOptions } from '@/components/Viewer'

/*
 * A picture, and the pictures beside it (v0.247).
 *
 * Until then a thumbnail was whatever its screen had made of it: one opened a
 * viewer, the next opened the folder, a third did nothing at all, and only a
 * file of a work could be taken out of the window. Here it is one thing: a
 * press opens it large with its neighbours a step of an arrow away, the right
 * button copies it, and the mouse takes the file out of the window.
 *
 * `Pictures` goes around what stands together - the references of a style,
 * the pictures of a card, the stills of one scene - because that is what the
 * arrows walk. `Picture` is one of them.
 */

const Around = createContext<(key: string) => void>(() => undefined)

interface PicturesProps<T extends Shown> extends ViewerOptions<T> {
  /** What stands here together, in the order it is drawn. */
  entries: readonly T[]
  children: ReactNode
}

export function Pictures<T extends Shown>({ entries, children, ...options }: PicturesProps<T>) {
  const [current, setCurrent] = useState<string | null>(null)
  return (
    <Around value={setCurrent}>
      {children}
      <Viewer entries={entries} current={current} onChange={setCurrent} {...options} />
    </Around>
  )
}

interface PictureProps {
  /** One of the `entries` of the `Pictures` around it. */
  of: Shown
  /** Drawn whole, or filling its tile. */
  fit?: 'cover' | 'contain'
  /** A clip plays where it stands, over and over, without its sound. */
  plays?: boolean
  /** The chosen one among them. */
  selected?: boolean
  /** What its press does instead of opening it large, with the words for it:
   *  a thumbnail that chooses which one is shown. */
  press?: { label: string; run: () => void; pressed?: boolean }
  /** What the right button offers here beside what it offers on any picture. */
  actions?: RowAction[]
  /** Under the pointer; its name unless the place has more to say. */
  title?: string
  /** The shorter side the picture is drawn at, at most, in CSS pixels -
   *  the size of the small copy it is drawn from (`MediaPreview`). */
  across: number | 'original'
  /** The tile. */
  className?: string
  /** The picture in it, where the tile does not have a size of its own. */
  pictureClassName?: string
  /** Drawn over it. */
  children?: ReactNode
}

export function Picture({
  of: entry,
  across,
  fit = 'cover',
  plays = false,
  selected = false,
  press,
  actions = [],
  title,
  className,
  pictureClassName = 'size-full',
  children,
}: PictureProps) {
  const { t } = useTranslation()
  const open = useContext(Around)
  const menuOf = useFileMenu()
  const look = t('picture.look', { name: entry.name })

  return (
    <RowContextMenu
      actions={[
        { key: 'look', icon: Eye, label: t('files.menu.view'), onSelect: () => open(entry.key) },
        ...menuOf(entry),
        ...actions,
      ]}
      render={
        <TileButton
          selected={selected}
          aria-label={press?.label ?? look}
          aria-pressed={press?.pressed}
          title={title ?? press?.label ?? entry.name}
          className={cn(press === undefined && 'cursor-zoom-in', className)}
          onPointerDown={(event) => pressOut(event, entry.path, entry.category === 'image')}
          onClick={(event) => {
            if (endsCarryOut(event)) return
            if (press === undefined) open(entry.key)
            else press.run()
          }}
          onKeyDown={(event) => {
            // By the key's place, so it copies under any layout of letters.
            if (event.code !== 'KeyC' || !(event.ctrlKey || event.metaKey)) return
            if (!copiesAsPicture(entry)) return
            event.preventDefault()
            void copyPicture(entry)
          }}
        />
      }
    >
      {/* Its name is the tile's: said once. */}
      <MediaPreview
        path={entry.path}
        alt=""
        across={across}
        plays={plays}
        className={cn(fit === 'cover' ? 'object-cover' : 'object-contain', pictureClassName)}
      />
      {children}
    </RowContextMenu>
  )
}
