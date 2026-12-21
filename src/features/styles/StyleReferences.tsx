import { useEffect, type RefObject } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { open as openFile } from '@tauri-apps/plugin-dialog'
import { ImagePlus, X } from 'lucide-react'
import { attachAsset, detachAsset } from '@/lib/api/assets'
import { pasteStyleReference } from '@/lib/api/styles'
import { picturesAmong } from '@/lib/drop'
import { PICTURES } from '@/lib/media'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { Skeleton } from '@/components/ui/skeleton'
import { Tile, TileAction } from '@/components/ui/tile-button'
import { Loaded } from '@/components/Loaded'
import { Picture, Pictures } from '@/components/Pictures'
import { shownAsset } from '@/lib/shown'
import { pictureIn, readPicture, type PastedPicture } from '@/lib/pastedPicture'
import { useDesktopDrop } from '@/components/useDesktopDrop'

interface Props {
  /** The style's id; '' while nobody has written it. */
  brickId: string
  /** The id to hang a picture on, the style made for it when there is none. */
  held: () => Promise<string>
  /**
   * What a drop lands on to become a reference: the whole open style, so a
   * picture let go anywhere on it arrives, not only over this strip - which
   * may be scrolled out of view under a long description.
   */
  zone: RefObject<HTMLElement | null>
}

/**
 * The pictures a style is described from, and the three ways they come in.
 *
 * The same three a scene's frames have, for the same reasons: a file on disk
 * through the picker, a file from a folder dropped on the style, and a
 * picture looked at in a generator's tab pasted with Ctrl+V. Until v0.79 only
 * the picker and the paste worked here, and the hint promised the drop.
 */
export function StyleReferences({ brickId, held, zone }: Props) {
  const { t } = useTranslation()
  const references = useQuery({ ...queries.styleReferences(brickId), enabled: brickId !== '' })

  const attach = useAppMutation({
    mutationFn: async (paths: string[]) => {
      const id = await held()
      for (const path of paths) await attachAsset(path, { style_brick_id: id })
    },
    failure: 'styles.referenceFailed',
    refresh: refresh.style,
  })

  const paste = useAppMutation({
    mutationFn: async ({ bytes, name }: PastedPicture) =>
      pasteStyleReference(await held(), bytes, name),
    failure: 'styles.referenceFailed',
    refresh: refresh.style,
  })
  const pasteMutate = paste.mutate

  const detach = useAppMutation({
    mutationFn: (assetId: string) => detachAsset(assetId),
    refresh: refresh.style,
  })

  const add = (paths: string[]) => {
    const { pictures, others } = picturesAmong(paths)
    if (others > 0) say.warn(t('styles.notPictures', { count: others }))
    if (pictures.length > 0) attach.mutate(pictures)
  }

  const over = useDesktopDrop(zone, add)

  // A picture pasted while the style is open is the style's: a paste has no
  // position, and the open style is where the person is working. The
  // listener lives as long as the style is open, so Ctrl+V elsewhere keeps
  // its usual meaning.
  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      const file = pictureIn(event)
      if (file === undefined) return
      event.preventDefault()
      readPicture(file).then(pasteMutate, (cause: unknown) => say.failed(cause))
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
  }, [pasteMutate])

  const choose = async () => {
    const picked = await openFile({
      multiple: true,
      filters: [{ name: t('styles.pictures'), extensions: PICTURES }],
    })
    if (picked === null) return
    add(Array.isArray(picked) ? picked : [picked])
  }

  return (
    // A group, named by its caption: a grid of pictures has no one control a
    // label could point at, and a label around it once forwarded a click on
    // the caption to the first picture's remove cross.
    <FieldGroup label={t('styles.referenceList')} help={t('styles.referenceHint')}>
      <div
        // Read by the open style around it, which draws its own outline
        // while a drag is over any part of it.
        data-dropping={over ? '' : undefined}
        className={cn(
          'flex flex-col gap-2 rounded-lg border border-dashed p-2 transition-colors',
          over ? 'border-accent bg-accent-soft forced-selected' : 'border-line',
        )}
      >
        {brickId !== '' && (
          <Loaded query={references} plain skeleton={<Skeleton className="size-24" />}>
            {(assets) =>
              assets.length === 0 ? null : (
                <Pictures entries={assets.map(shownAsset)}>
                  <ul className="flex flex-wrap gap-2">
                    {assets.map((asset) => (
                      <Tile key={asset.id} render={<li />}>
                        <Picture of={shownAsset(asset)} across={96} className="size-24" />
                        <TileAction
                          label={t('styles.removeReference')}
                          onClick={() => detach.mutate(asset.id)}
                        >
                          <X aria-hidden />
                        </TileAction>
                      </Tile>
                    ))}
                  </ul>
                </Pictures>
              )
            }
          </Loaded>
        )}
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void choose()}
            disabled={attach.isPending || paste.isPending}
          >
            <ImagePlus aria-hidden />
            {t('styles.addReference')}
          </Button>
          {over && <span className="text-xs text-accent">{t('styles.dropToAdd')}</span>}
        </div>
      </div>
    </FieldGroup>
  )
}
