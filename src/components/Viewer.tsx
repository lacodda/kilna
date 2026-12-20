import { useEffect, useRef, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import {
  ChevronLeft,
  ChevronRight,
  CloudDownload,
  Copy,
  ExternalLink,
  FolderOpen,
  X,
} from 'lucide-react'
import { ghostKeyOf, isGhost, isPending, mayHavePicture } from '@/lib/cloud'
import { copiesAsPicture, copyPicture } from '@/lib/copyPicture'
import { lookedAt, neighbour, opensInSystem } from '@/lib/fileList'
import { openOutside, reveal } from '@/lib/openFile'
import { queries } from '@/lib/query/queries'
import type { Shown } from '@/lib/shown'
import type { Frame } from '@/lib/videoFrame'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogClose,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from '@/components/ui/dialog'
import { useFileMenu } from '@/components/useFileMenu'
import { Sight } from '@/components/ViewerSights'

/** What a place that shows files may say and do of the one looked at. */
export interface ViewerOptions<T extends Shown = Shown> {
  /** A word before the name: which of them is the final one, whose scene. */
  caption?: (entry: T) => string | null
  /** What else can be done with the file looked at: made the cover. */
  extra?: (entry: T) => ReactNode
  /** Make the frame a clip is stopped at the work's cover (v0.202); left
   *  out where the work wears none. */
  onFrame?: (entry: T, frame: Frame) => void
  /** Bring a file only the cloud holds back to its place (v0.221). */
  onFetch?: (entry: T) => void
  /** Clips play as they open, over and over. */
  loops?: boolean
}

interface Props<T extends Shown> extends ViewerOptions<T> {
  /** The files being looked through, in the order the place shows them. */
  entries: readonly T[]
  /** The one that is open, by its key; null when the viewer is shut. */
  current: string | null
  onChange: (key: string | null) => void
}

/**
 * A file, looked at inside kilna (FR-14): a picture at its size and larger,
 * a clip with its sound, a text to read and copy, a document - and, for what
 * the window cannot draw, what is known of it and the way out to the program
 * that can.
 *
 * Until v0.122 a click on a file opened it in another program, which is the
 * right place to work on a file and the wrong one to look at forty takes in
 * a row: the arrows page through the files as the place shows them, without
 * the window being left. A sound is not here at all - it plays in the card's
 * player, where it keeps playing while the tab is looked through.
 *
 * A file only the cloud holds is looked at here too (v0.221, ADR 0122), by
 * the large picture its cloud keeps, with *Download* beside it: a click on
 * it no longer brings a clip of a gigabyte down to see what it is.
 *
 * The one viewer of the app since v0.247. There were three - the files', the
 * cover's results, the board's frames - and a picture in a fourth place, a
 * card of the canon or a reference of a style, opened in none. What differed
 * between them is `ViewerOptions`.
 */
export function Viewer<T extends Shown>({
  entries,
  current,
  onChange,
  caption,
  extra,
  onFrame,
  onFetch,
  loops,
}: Props<T>) {
  const { t, i18n } = useTranslation()
  const client = useQueryClient()
  const menuOf = useFileMenu()
  // A file brought back while it is looked at is the same file, now a file
  // of the folder under a key of its own: the viewer stays on it.
  const entry =
    entries.find((one) => one.key === current) ??
    (current?.startsWith('cloud:') === true
      ? entries.find((one) => ghostKeyOf(one.path) === current)
      : undefined)
  const before = entry === undefined ? undefined : neighbour(entries, entry.key, -1)
  const after = entry === undefined ? undefined : neighbour(entries, entry.key, 1)
  const seen = lookedAt(entries)
  const at = seen.findIndex((one) => one.key === entry?.key)
  // The next file only the cloud holds is asked for while this one is
  // looked at: the arrows page through an archive without waiting.
  useEffect(() => {
    if (after === undefined || !isGhost(after) || !mayHavePicture(after)) return
    void client.prefetchQuery(queries.cloudPicture(after.path, i18n.language))
  }, [after, client, i18n.language])
  // The first focus is the close button's (v0.172): the dialog's own rule
  // puts it on the first control of the body, which for a picture is
  // "smaller" - a ring on a zoom button is the first thing seen of a file
  // opened to be looked at, and Enter then shrinks the picture.
  const close = useRef<HTMLButtonElement>(null)
  const said = entry === undefined ? null : (caption?.(entry) ?? null)

  return (
    <Dialog
      open={entry !== undefined}
      onOpenChange={(open) => {
        if (!open) onChange(null)
      }}
    >
      <DialogPopup
        size="full"
        initialFocus={close}
        // The arrows page through the files; inside a control that uses them
        // - the speed of a clip, a text being selected - they are its own.
        onKeyDown={(event) => {
          const inControl = (event.target as HTMLElement).closest('select, input, video, pre')
          if (inControl !== null || entry === undefined) return
          if (event.key === 'ArrowLeft' && before !== undefined) onChange(before.key)
          if (event.key === 'ArrowRight' && after !== undefined) onChange(after.key)
          // By the key's place, so it copies under any layout of letters.
          if (event.code === 'KeyC' && (event.ctrlKey || event.metaKey) && copiesAsPicture(entry)) {
            event.preventDefault()
            void copyPicture(entry)
          }
        }}
      >
        {entry !== undefined && (
          <>
            <DialogHeader
              action={
                <DialogClose
                  ref={close}
                  render={<Button variant="icon" size="icon-sm" aria-label={t('dialog.close')} />}
                >
                  <X aria-hidden />
                </DialogClose>
              }
            >
              <div className="flex min-w-0 items-center gap-2.5">
                {said !== null && <Badge variant="soft">{said}</Badge>}
                <DialogTitle className="truncate">{entry.name}</DialogTitle>
                {seen.length > 1 && (
                  <span className="ml-auto shrink-0 font-mono text-xs text-faint tabular-nums">
                    {at + 1} / {seen.length}
                  </span>
                )}
              </div>
            </DialogHeader>
            <DialogBody scroll="held" className="gap-2">
              {/* Keyed by the file, so a picture opens at its own size and a
                  clip at its own beginning rather than at the last one's. */}
              <Sight
                key={entry.key}
                entry={entry}
                loops={loops}
                actions={menuOf(entry)}
                onFrame={onFrame === undefined ? undefined : (frame) => onFrame(entry, frame)}
              />
            </DialogBody>
            <DialogActions
              // One file alone has nothing to page to: no arrows that never light.
              start={
                seen.length > 1 && (
                  <span className="flex items-center gap-1">
                    <Button
                      variant="icon"
                      size="icon-sm"
                      aria-label={t('viewer.previous')}
                      title={t('viewer.previous')}
                      disabled={before === undefined}
                      onClick={() => before !== undefined && onChange(before.key)}
                    >
                      <ChevronLeft aria-hidden />
                    </Button>
                    <Button
                      variant="icon"
                      size="icon-sm"
                      aria-label={t('viewer.next')}
                      title={t('viewer.next')}
                      disabled={after === undefined}
                      onClick={() => after !== undefined && onChange(after.key)}
                    >
                      <ChevronRight aria-hidden />
                    </Button>
                  </span>
                )
              }
            >
              {isGhost(entry) ? (
                <Button
                  variant="primary"
                  disabled={onFetch === undefined || isPending(entry.transfer)}
                  onClick={() => onFetch?.(entry)}
                >
                  <CloudDownload aria-hidden />
                  {isPending(entry.transfer)
                    ? t(
                        entry.transfer?.state === 'running'
                          ? 'cloud.mark.comingDown'
                          : 'cloud.mark.waitingDown',
                      )
                    : t('cloud.download')}
                </Button>
              ) : (
                <>
                  {extra?.(entry)}
                  {copiesAsPicture(entry) && (
                    <Button onClick={() => void copyPicture(entry)}>
                      <Copy aria-hidden />
                      {t('picture.copy')}
                    </Button>
                  )}
                  <Button onClick={() => reveal(entry.path)}>
                    <FolderOpen aria-hidden />
                    {t('folder.reveal')}
                  </Button>
                  {opensInSystem(entry) && (
                    <Button onClick={() => openOutside(entry.path)}>
                      <ExternalLink aria-hidden />
                      {t('viewer.openOutside')}
                    </Button>
                  )}
                </>
              )}
            </DialogActions>
          </>
        )}
      </DialogPopup>
    </Dialog>
  )
}
