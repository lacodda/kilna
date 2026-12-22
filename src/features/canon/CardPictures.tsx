import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { open as openFile } from '@tauri-apps/plugin-dialog'
import { ImagePlus } from 'lucide-react'
import { attachAsset, detachAsset } from '@/lib/api/assets'
import { pasteCardPicture, setPictureRole } from '@/lib/api/canon'
import type { CardView } from '@/lib/api/types'
import { picturesAmong } from '@/lib/drop'
import { PICTURES } from '@/lib/media'
import { pictureIn, readPicture, type PastedPicture } from '@/lib/pastedPicture'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { shownAsset } from '@/lib/shown'
import { say } from '@/lib/toast'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Pictures } from '@/components/Pictures'
import { useDesktopDrop } from '@/components/useDesktopDrop'
import { CardPicture } from '@/features/canon/CardPicture'

/** The order of a reference sheet: the face, what else a generator is handed,
 *  and what only sets the mood. */
const SHEET = ['portrait', 'reference', 'outfit', 'mood', 'still', 'mark', 'brand']

/**
 * The pictures of a card, each with its role - the ones a generator is handed
 * beside the description - and the ways to add one: chosen, dropped, pasted.
 *
 * Beside the card they are a strip of three; as a character's **reference
 * sheet** (`sheet`, v1.21) they stand in the card itself, large, the portraits
 * first.
 */
export function CardPictures({ view, sheet = false }: { view: CardView; sheet?: boolean }) {
  const { t } = useTranslation()
  const zone = useRef<HTMLElement>(null)
  const card = view.card
  const own = view.pictures.filter((picture) => picture.canon_fact_id === null)
  const place = (kind: string) => (SHEET.includes(kind) ? SHEET.indexOf(kind) : SHEET.length)
  const shown = sheet ? own.toSorted((a, b) => place(a.kind) - place(b.kind)) : own

  const attach = useAppMutation({
    mutationFn: async (paths: string[]) => {
      for (const path of paths) await attachAsset(path, { note_id: card.id, kind: 'reference' })
    },
    failure: 'canon.pictureFailed',
    refresh: refresh.canon,
  })
  const paste = useAppMutation({
    mutationFn: ({ bytes, name }: PastedPicture) =>
      pasteCardPicture({ note_id: card.id, kind: 'reference' }, bytes, name),
    failure: 'canon.pictureFailed',
    refresh: refresh.canon,
  })
  const pasteMutate = paste.mutate
  const role = useAppMutation({
    mutationFn: ({ id, next }: { id: string; next: string }) => setPictureRole(id, next),
    failure: 'canon.pictureFailed',
    refresh: refresh.canon,
  })
  const detach = useAppMutation({
    mutationFn: (id: string) => detachAsset(id),
    refresh: refresh.canon,
  })

  const add = (paths: string[]) => {
    const { pictures, others } = picturesAmong(paths)
    if (others > 0) say.warn(t('styles.notPictures', { count: others }))
    if (pictures.length > 0) attach.mutate(pictures)
  }
  const over = useDesktopDrop(zone, add)

  // A picture pasted while a card is open is the card's, as a pasted
  // reference is the open style's. Not inside a field: text pasted there is
  // the field's business.
  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      const file = pictureIn(event)
      if (file === undefined) return
      event.preventDefault()
      readPicture(file).then(
        (pasted) => pasteMutate(pasted),
        (cause: unknown) => say.failed(cause),
      )
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
  }, [pasteMutate])

  const choose = async () => {
    const chosen = await openFile({
      multiple: true,
      title: t('canon.addPicture'),
      filters: [{ name: t('styles.pictures'), extensions: [...PICTURES] }],
    })
    const paths = chosen === null ? [] : Array.isArray(chosen) ? chosen : [chosen]
    if (paths.length > 0) add(paths.filter((path) => typeof path === 'string'))
  }

  const title = t(sheet ? 'characters.sheet' : 'canon.pictures')
  return (
    <section
      ref={zone}
      aria-label={title}
      className="flex flex-col gap-1.5 rounded-lg"
      data-dropping={over ? '' : undefined}
    >
      <header className="flex items-center gap-2">
        <b className="text-sm font-semibold">{title}</b>
        <span className="text-2xs text-faint">{t('canon.picturesHint')}</span>
      </header>
      {shown.length > 0 && (
        <Pictures entries={shown.map(shownAsset)}>
          <div
            className={cn(
              'grid gap-1.5',
              sheet ? 'grid-cols-[repeat(auto-fill,minmax(7.5rem,1fr))]' : 'grid-cols-3',
            )}
          >
            {shown.map((picture) => (
              <CardPicture
                key={picture.id}
                picture={picture}
                onRole={(next) => role.mutate({ id: picture.id, next })}
                onRemove={() => detach.mutate(picture.id)}
              />
            ))}
          </div>
        </Pictures>
      )}
      {/* A strip under the gallery rather than a tile in it: a tile a third
          of the panel wide has no room for its words. */}
      <Button
        variant="ghost"
        size="sm"
        onClick={() => void choose()}
        className="justify-start border border-dashed border-line-2 text-faint"
      >
        <ImagePlus aria-hidden />
        {t('canon.addPictureHint')}
      </Button>
    </section>
  )
}
