import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { FolderSearch, HardDrive, Link, X } from 'lucide-react'
import { foundAgain } from '@/lib/api/folders'
import type { FileEntry } from '@/lib/fileList'
import { formatBytes, formatMoment } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogClose,
  DialogDescription,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from '@/components/ui/dialog'
import { Skeleton } from '@/components/ui/skeleton'
import { TileButton } from '@/components/ui/tile-button'
import { MediaPreview } from '@/components/MediaPreview'

/**
 * The cover chosen among the work's own pictures first (v0.189): a candidate
 * tried for it, a still of a scene, a picture lying in its folder. A file
 * from anywhere else on the disk is the second way, under them - until
 * v0.189 it was the only one, and a picture already in the folder was
 * copied in a second time to be worn.
 */
export function CoverPicker({
  open,
  onOpenChange,
  pictures,
  onWear,
  onFromDisk,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  /** The work's pictures that are there, the cover among them. */
  pictures: readonly FileEntry[]
  onWear: (entry: FileEntry) => void
  onFromDisk: () => void
}) {
  const { t } = useTranslation()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup size="xl">
        <DialogHeader
          action={
            <DialogClose
              render={<Button variant="icon" size="icon-sm" aria-label={t('dialog.close')} />}
            >
              <X aria-hidden />
            </DialogClose>
          }
        >
          <DialogTitle>{t('files.coverPicker.title')}</DialogTitle>
          <DialogDescription>{t('files.coverPicker.body')}</DialogDescription>
        </DialogHeader>
        <DialogBody scroll="held">
          <ul className="grid grid-cols-[repeat(auto-fill,minmax(132px,1fr))] gap-2.5">
            {pictures.map((picture) => {
              const worn = picture.roles.includes('cover')
              return (
                <li
                  key={picture.key}
                  className={cn(
                    'overflow-hidden ring-in rounded-md border bg-raise',
                    worn ? 'border-accent' : 'border-line',
                  )}
                >
                  <TileButton
                    className="h-28 w-full items-center justify-center rounded-none border-0 bg-bg hover:bg-soft focus-visible:-outline-offset-2"
                    title={
                      worn
                        ? t('files.coverPicker.worn', { name: picture.name })
                        : t('files.coverPicker.wear', { name: picture.name })
                    }
                    aria-label={
                      worn
                        ? t('files.coverPicker.worn', { name: picture.name })
                        : t('files.coverPicker.wear', { name: picture.name })
                    }
                    aria-pressed={worn}
                    disabled={worn}
                    onClick={() => onWear(picture)}
                  >
                    <MediaPreview
                      path={picture.path}
                      across={132}
                      alt={picture.name}
                      className="max-h-full max-w-full object-contain"
                    />
                  </TileButton>
                  <p className="truncate px-2 py-1 text-xs" title={picture.name}>
                    {picture.name}
                  </p>
                </li>
              )
            })}
          </ul>
        </DialogBody>
        <DialogActions>
          <Button onClick={onFromDisk}>
            <HardDrive aria-hidden />
            {t('files.coverPicker.fromDisk')}
          </Button>
        </DialogActions>
      </DialogPopup>
    </Dialog>
  )
}

/**
 * A file whose record names a place where nothing is any more, found again
 * (v0.189): the files of the work's folder called what it was called, a
 * copy's ` (2)` given or taken away, the same name first. Its size went with
 * it - kilna reads a size off the disk and never stores one - so each is
 * shown with its own size and date, to be told apart by the person. Any file can be picked instead, and a record
 * nothing will be found for can go.
 */
export function FindFile({
  workId,
  entry,
  onClose,
  onFound,
  onPick,
  onForget,
}: {
  workId: string
  /** The file being looked for; null when nothing is. */
  entry: FileEntry | null
  onClose: () => void
  onFound: (entry: FileEntry, path: string) => void
  onPick: (entry: FileEntry) => void
  onForget: (entry: FileEntry) => void
}) {
  const { t } = useTranslation()
  const assetId = entry?.asset?.id
  const found = useQuery({
    queryKey: ['assets', workId, 'foundAgain', assetId],
    queryFn: () => foundAgain(workId, assetId ?? ''),
    enabled: assetId !== undefined,
  })

  return (
    <Dialog
      open={entry !== null}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <DialogPopup size="lg">
        {entry !== null && (
          <>
            <DialogHeader
              action={
                <DialogClose
                  render={<Button variant="icon" size="icon-sm" aria-label={t('dialog.close')} />}
                >
                  <X aria-hidden />
                </DialogClose>
              }
            >
              <DialogTitle className="truncate">
                {t('files.missing.findTitle', { name: entry.name })}
              </DialogTitle>
              <DialogDescription>
                {t('files.missing.findBody', { path: entry.relative ?? entry.path })}
              </DialogDescription>
            </DialogHeader>
            <DialogBody scroll="held" className="gap-2">
              {found.isPending ? (
                <Skeleton className="h-16 w-full" />
              ) : found.isError || found.data.length === 0 ? (
                <p className="text-sm text-dim">{t('files.missing.noneFound')}</p>
              ) : (
                <ul className="flex flex-col gap-1">
                  {found.data.map((file) => (
                    <li
                      key={file.path}
                      className="flex min-w-0 items-center gap-2 rounded-md px-1.5 py-1 hover:bg-soft"
                    >
                      <span className="min-w-0 flex-1">
                        <span className="block truncate font-mono text-sm" title={file.relative}>
                          {file.relative}
                        </span>
                        <span className="block font-mono text-xs text-faint">
                          {[
                            formatBytes(file.size),
                            file.modified === undefined ? undefined : formatMoment(file.modified),
                          ]
                            .filter((one) => one !== undefined)
                            .join(' · ')}
                        </span>
                      </span>
                      <Button size="sm" onClick={() => onFound(entry, file.path)}>
                        <Link aria-hidden />
                        {t('files.missing.thisOne')}
                      </Button>
                    </li>
                  ))}
                </ul>
              )}
            </DialogBody>
            <DialogActions
              start={
                <Button variant="ghost" onClick={() => onForget(entry)}>
                  {t('files.missing.forget')}
                </Button>
              }
            >
              <Button onClick={() => onPick(entry)}>
                <FolderSearch aria-hidden />
                {t('files.missing.pick')}
              </Button>
            </DialogActions>
          </>
        )}
      </DialogPopup>
    </Dialog>
  )
}
