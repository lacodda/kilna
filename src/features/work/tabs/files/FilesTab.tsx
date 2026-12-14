import { useMemo, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { open } from '@tauri-apps/plugin-dialog'
import {
  BookImage,
  CircleCheck,
  CopyMinus,
  FolderInput,
  FolderOpen,
  Image as ImageIcon,
  Paperclip,
  Search,
  TextCursorInput,
  Upload,
  X,
} from 'lucide-react'
import {
  chooseCover,
  chooseCoverFile,
  detachAsset,
  moveAssetToFolder,
  relinkAsset,
  renameAsset,
} from '@/lib/api/assets'
import { renameWorkFile, trashFolderFile } from '@/lib/api/folders'
import type { Asset, Work, WorkFolder } from '@/lib/api/types'
import { updateWork } from '@/lib/api/works'
import { announceEdited } from '@/lib/edited'
import {
  arrange,
  assetName,
  CATEGORIES,
  ELSEWHERE_PLACE,
  entryOfWorkFile,
  loadLook,
  MEDIA_PLACE,
  opensInSystem,
  saveLook,
  sightOf,
  type FileCategory,
  type FileEntry,
  type FileGroup,
  type FilesLook,
} from '@/lib/fileList'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'
import { PICTURES } from '@/lib/media'
import { cn } from '@/lib/utils'
import { hasDoors, useProfile, vocabularyOf } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'
import { PromptDialog } from '@/components/AppDialog'
import { ConfirmAction } from '@/components/ConfirmAction'
import { useDesktopDrop } from '@/components/useDesktopDrop'
import { sayAlreadyThere, type AlreadyThere } from '@/lib/bring'
import { DuplicatesDialog } from '@/components/DuplicatesDialog'
import { Skeleton } from '@/components/ui/skeleton'
import { Frame } from '@/components/ui/frame'
import { Scroll } from '@/components/Scroll'
import { MediaPreview } from '@/components/MediaPreview'
import { usePlayer } from '@/features/work/player'
import { carryJustEnded, pressPicture, useCarry } from '@/features/work/coverCarry'
import type { RowAction } from '@/components/RowMenu'
import { useBringing } from '@/components/useBringing'
import { NamingDialog } from '@/features/work/tabs/files/NamingDialog'
import { FileEntries } from '@/features/work/tabs/files/FileEntries'
import { CoverPicker, FindFile } from '@/features/work/tabs/files/FileDialogs'
import { FileViewer } from '@/features/work/tabs/files/FileViewer'
import { FilesToolbar } from '@/features/work/tabs/files/FilesToolbar'
import { FolderLine, Said } from '@/features/work/tabs/files/FolderLine'
import { useFileGestures } from '@/features/work/tabs/files/useFileGestures'

interface Props {
  work: Work
}

/** The kind an asset takes when it is the work's cover. */
const COVER = 'cover'

/**
 * The files of a work, as one list (v0.189): what lies in its folder on
 * disk and what kilna records against it, drawn together - by what they
 * are, or by the folder they are in.
 *
 * Until v0.189 the tab drew two lists - the files attached to the work, by
 * what each was for, and under them the work's folder - and a file attached
 * in place lay in the folder and stood in the first list only. The folder
 * is the arrangement a person keeps on disk (ADR 0057), so it is the one the
 * tab shows; what a file is to the work - its cover, a candidate, the file
 * it is finished as, a still of a scene - is marked on it.
 *
 * A file attached goes to the work's folder when the space has a media
 * folder, and into the space's own `media/` when it has none (v0.164).
 * Those copies stand in a group of their own, with the way into the work's
 * folder beside them: a backup of the space carries them, and nothing else.
 */
export function FilesTab({ work }: Props) {
  const { t } = useTranslation()
  const client = useQueryClient()
  const { config } = useProfile()
  // A cover is what a work going out wears; a song, which goes out only as
  // what is made from it, has its folder here and no cover to set.
  const covered = hasDoors(config, work.kind) || vocabularyOf(config, work.kind).cover
  const [busy, setBusy] = useState(false)
  // The file whose record is being let go of, the one going to the recycle
  // bin, the one being renamed, the one being looked for.
  const [leaving, setLeaving] = useState<FileEntry | null>(null)
  const [binning, setBinning] = useState<FileEntry | null>(null)
  const [renaming, setRenaming] = useState<FileEntry | null>(null)
  const [finding, setFinding] = useState<FileEntry | null>(null)
  const [choosingCover, setChoosingCover] = useState(false)
  // The reading for files the work holds twice (v0.190).
  const [doubling, setDoubling] = useState(false)
  // The work's files named again by the space's template (v0.191).
  const [naming, setNaming] = useState(false)
  const namesByTemplate = config.files?.naming.by_template ?? true
  // How the tab is arranged: the person's, kept on this machine - in the
  // view the space opens its files in until they choose one (v0.191).
  const spaceView = config.files?.view ?? 'tiles'
  const [look, setLook] = useState<FilesLook>(() => loadLook(localStorage, spaceView))
  const arrangeAs = (next: FilesLook) => {
    setLook(next)
    saveLook(next, localStorage, next.view !== look.view)
  }
  const player = usePlayer()
  const gestures = useFileGestures()
  // The file open in the viewer, by its key.
  const [viewing, setViewing] = useState<string | null>(null)

  const files = useQuery(queries.files(work.id))
  const folder = files.data?.folder
  const entries = useMemo(() => (files.data?.files ?? []).map(entryOfWorkFile), [files.data])
  const groups = arrange(entries, look)
  const worn = entries.find((entry) => entry.roles.includes('cover'))
  const pictures = entries.filter((entry) => entry.category === 'image' && entry.missing !== true)

  // What a change to a file of the work disturbs: the list, the folder's
  // own reading, every cover, and the tab's number.
  const settled = [
    keys.assetsFor(work.id),
    keys.folderFor(work.id),
    keys.covers,
    keys.cardCounts(work.id),
  ] as const

  // Any file, and as many as were picked or dropped (FR-14): a text, a
  // subtitle track, an archive is a file of the work as much as a picture
  // is. One toast for the lot - forty files dropped are not forty toasts. A
  // file the space already has comes in no second time (v0.190), and is
  // shown on asking - or, where the space asks (v0.191), the person says
  // what to do with it.
  const { bring: attach, dialog: twinDialog } = useBringing({
    failure: 'files.attachFailed',
    refresh: settled,
    onTold: (told, { asset: { kind } }) => {
      const { attached, there } = told
      if (there.length > 0) {
        sayAlreadyThere(told, showThere)
        return
      }
      const [only] = attached
      if (only === undefined) return
      say.ok(
        kind === COVER
          ? t('files.menu.coverSet')
          : attached.length === 1
            ? t('files.attached', { name: assetName(only) })
            : t('files.attachedMany', { count: attached.length }),
      )
    },
  })

  // A record let go of: to kilna's trash, from where an undo or the trash
  // brings it back. A copy in `media/` goes with it; a file anywhere else
  // stays where it lies.
  const detach = useAppMutation({
    mutationFn: (asset: Asset) => detachAsset(asset.id),
    failure: 'files.detachFailed',
    refresh: settled,
    onSuccess: () => {
      setLeaving(null)
      setFinding(null)
      say.ok(t('files.detached'))
    },
  })

  // Any picture of the work made the cover (v0.189): one with a record by
  // the record, one of the folder nothing records by its path - recorded
  // where it lies, never copied.
  const wear = useAppMutation({
    mutationFn: (entry: FileEntry) =>
      entry.asset !== undefined
        ? chooseCover(entry.asset.id)
        : chooseCoverFile(work.id, entry.path),
    failure: 'files.menu.setCoverFailed',
    onSuccess: () => {
      setChoosingCover(false)
      announceEdited({ client, message: t('files.menu.coverSet'), refresh: settled })
    },
  })

  // A name (FR-14): a copy kilna keeps is given a label of the person's -
  // its name on disk is the workspace's; any other file is renamed on disk,
  // and its record follows it (v0.189). Either way an undo puts it back.
  const rename = useAppMutation({
    mutationFn: async ({ entry, name }: { entry: FileEntry; name: string }) => {
      const asset = entry.asset
      if (entry.lies === 'media' && asset !== undefined) {
        await renameAsset(asset.id, name === '' || name === asset.original_name ? null : name)
      } else {
        await renameWorkFile(work.id, entry.path, name)
      }
    },
    failure: 'files.menu.renameFailed',
    onSuccess: () =>
      announceEdited({
        client,
        message: t('files.menu.renamed'),
        refresh: [...settled, ...refresh.finishedFile(work.id), keys.journal],
      }),
  })

  // Out of the space's own copies and into the work's folder (v0.172) - one
  // file, or the whole group at once. It stays attached, and is the
  // person's file from then on: emptying the trash never takes it.
  const moveOut = useAppMutation({
    mutationFn: async (assets: Asset[]) => {
      const moved: Asset[] = []
      for (const asset of assets) moved.push(await moveAssetToFolder(asset.id))
      return moved
    },
    failure: 'files.menu.toFolderFailed',
    onSuccess: (moved) => {
      const [only] = moved
      if (only === undefined) return
      announceEdited({
        client,
        message:
          moved.length === 1
            ? t('files.menu.movedToFolder', { name: assetName(only) })
            : t('files.menu.movedManyToFolder', { count: moved.length }),
        refresh: settled,
      })
    },
  })

  // To the system's recycle bin, where it can be brought back from; a
  // record of it goes to kilna's trash with it.
  const bin = useAppMutation({
    mutationFn: (entry: FileEntry) => trashFolderFile(work.id, entry.relative ?? ''),
    failure: 'files.menu.toBinFailed',
    refresh: [...settled, ...refresh.finishedFile(work.id)],
    onSuccess: () => {
      setBinning(null)
      say.ok(t('files.menu.binned'))
    },
  })

  const finish = useAppMutation({
    mutationFn: (entry: FileEntry) => updateWork(work.id, { file: entry.relative ?? null }),
    refresh: refresh.finishedFile(work.id),
    onSuccess: (_, entry) => say.ok(t('folder.finished.madeIt', { name: entry.name })),
  })

  // A file whose record lost it, found again (v0.189).
  const relink = useAppMutation({
    mutationFn: ({ entry, path }: { entry: FileEntry; path: string }) =>
      relinkAsset(entry.asset?.id ?? '', path),
    failure: 'files.missing.relinkFailed',
    onSuccess: (found) => {
      setFinding(null)
      announceEdited({
        client,
        message: t('files.missing.found', { name: assetName(found) }),
        refresh: settled,
      })
    },
  })

  /** Ask for files and attach them - the other way in is dropping them on
      the tab. A cover is one picture; anything else is any files at all. */
  const pick = async (kind?: string) => {
    setBusy(true)
    try {
      const chosen =
        kind === COVER
          ? await open({
              multiple: false,
              filters: [{ name: t('files.pictures'), extensions: PICTURES }],
            })
          : await open({ multiple: true })
      const sources = chosen === null ? [] : Array.isArray(chosen) ? chosen : [chosen]
      if (sources.length > 0) attach.mutate({ sources, asset: { work_id: work.id, kind } })
    } catch (cause) {
      say.failedTo(t('files.attachFailed'), cause)
    } finally {
      setBusy(false)
    }
  }

  /** The cover: chosen among the work's pictures when it has any, from the
      disk when it has none. */
  const changeCover = () => {
    if (pictures.length === 0) void pick(COVER)
    else setChoosingCover(true)
  }

  /** Any file picked for a missing one, from the work's folder on. */
  const pickFor = async (entry: FileEntry) => {
    try {
      const chosen = await open({ multiple: false, defaultPath: folder?.path })
      const path = Array.isArray(chosen) ? chosen[0] : chosen
      if (path !== null && path !== undefined) relink.mutate({ entry, path })
    } catch (cause) {
      say.failedTo(t('files.missing.relinkFailed'), cause)
    }
  }

  // Files dropped on the window. The drop is the window's - Tauri takes it
  // before the page - so this listens only while the tab is open, and a drop
  // anywhere in it lands here.
  const over = useDesktopDrop('window', (sources) =>
    attach.mutate({ sources, asset: { work_id: work.id } }),
  )

  const counts = useMemo(() => {
    const counted = Object.fromEntries(CATEGORIES.map((one) => [one, 0])) as Record<
      FileCategory,
      number
    >
    for (const entry of entries) counted[entry.category] += 1
    return counted
  }, [entries])

  const movable = canMove(folder)
  const wearable = (entry: FileEntry) =>
    covered &&
    entry.category === 'image' &&
    entry.missing !== true &&
    !entry.roles.includes('cover')
  const finishable = (entry: FileEntry) =>
    entry.lies === 'folder' &&
    entry.missing !== true &&
    (entry.category === 'video' || entry.category === 'audio') &&
    !entry.roles.includes('finished')

  // A file the work had already, looked at where it lies in the list.
  const showThere = ({ path }: AlreadyThere) => {
    const entry = entries.find((one) => one.path === path)
    if (entry !== undefined) setViewing(entry.key)
  }

  // A sound is played here, in the card's player; a file that is not there
  // is looked for; everything else is looked at in the viewer (FR-14). A
  // press that carried a picture onto the cover opens nothing.
  const openEntry = (entry: FileEntry) => {
    if (carryJustEnded()) return
    if (entry.missing === true) {
      setFinding(entry)
      return
    }
    if (sightOf(entry) === 'sound' && player !== null) {
      player.play(entry.path)
      return
    }
    setViewing(entry.key)
  }
  const openLabel = (entry: FileEntry) =>
    entry.missing === true
      ? t('files.missing.findNamed', { name: entry.name })
      : sightOf(entry) === 'sound'
        ? t('player.play', { name: entry.name })
        : t('files.menu.viewNamed', { name: entry.name })

  // Where a file lies, in words: the folder inside the work's, the space's
  // own copies, or the folder it was named in.
  const whereOf = (entry: FileEntry): string => {
    if (entry.lies === 'media') return t('files.where.media')
    if (entry.lies === 'elsewhere') return parentOf(entry.path)
    return entry.place === '' ? t('files.where.top') : entry.place
  }
  const headingOf = (group: FileGroup) => {
    if (group.by === 'type') return t(`files.category.${group.key}`)
    if (group.key === '') return t('folder.top')
    if (group.key === MEDIA_PLACE) return t('files.where.mediaGroup')
    if (group.key === ELSEWHERE_PLACE) return t('files.where.elsewhereGroup')
    return group.key
  }
  // The space's own copies move into the work's folder all at once.
  const headingAction = (group: FileGroup) => {
    if (group.by !== 'place' || group.key !== MEDIA_PLACE || !movable) return null
    const assets = group.entries.flatMap((entry) =>
      entry.asset !== undefined && entry.missing !== true ? [entry.asset] : [],
    )
    if (assets.length === 0) return null
    return (
      <Button
        size="xs"
        variant="ghost"
        disabled={moveOut.isPending}
        onClick={() => moveOut.mutate(assets)}
      >
        <FolderInput aria-hidden />
        {t('files.menu.toFolderAll')}
      </Button>
    )
  }

  // Everything a file can have done to it, by name: what a right click on
  // it offers.
  const menuOf = (entry: FileEntry): RowAction[] => {
    const optional = (wanted: boolean, action: RowAction) => (wanted ? [action] : [])
    const asset = entry.asset
    if (entry.missing === true) {
      return [
        { key: 'find', label: t('files.missing.find'), onSelect: () => setFinding(entry) },
        { key: 'path', label: t('files.menu.copyPath'), onSelect: () => gestures.copyPath(entry) },
        {
          key: 'remove',
          label: t('files.missing.forget'),
          danger: true,
          onSelect: () => setLeaving(entry),
        },
      ]
    }
    return [
      {
        key: 'view',
        label: sightOf(entry) === 'sound' ? t('files.menu.play') : t('files.menu.view'),
        onSelect: () => openEntry(entry),
      },
      ...optional(opensInSystem(entry), {
        key: 'outside',
        label: t('viewer.openOutside'),
        onSelect: () => gestures.openOutside(entry),
      }),
      { key: 'reveal', label: t('folder.reveal'), onSelect: () => gestures.reveal(entry) },
      { key: 'rename', label: t('files.menu.rename'), onSelect: () => setRenaming(entry) },
      ...optional(entry.lies === 'media' && movable && asset !== undefined, {
        key: 'toFolder',
        label: t('files.menu.toFolder'),
        onSelect: () => {
          if (asset !== undefined) moveOut.mutate([asset])
        },
      }),
      { key: 'save', label: t('files.menu.saveCopy'), onSelect: () => gestures.saveCopy(entry) },
      { key: 'path', label: t('files.menu.copyPath'), onSelect: () => gestures.copyPath(entry) },
      ...optional(finishable(entry), {
        key: 'finished',
        label: t('folder.finished.makeIt'),
        onSelect: () => finish.mutate(entry),
      }),
      ...optional(wearable(entry), {
        key: 'cover',
        label: t('files.menu.setCover'),
        onSelect: () => wear.mutate(entry),
      }),
      ...optional(asset !== undefined, {
        key: 'remove',
        label: entry.lies === 'media' ? t('files.detach') : t('files.menu.forget'),
        danger: true,
        onSelect: () => setLeaving(entry),
      }),
      ...optional(entry.lies === 'folder' && entry.relative !== undefined, {
        key: 'bin',
        label: t('files.menu.toBin'),
        danger: true,
        onSelect: () => setBinning(entry),
      }),
    ]
  }

  // The things done most with a file, a press away on the file itself; the
  // rest are in its menu.
  const actionsOf = (entry: FileEntry) => {
    const onPicture = 'rounded-sm bg-raise/85 shadow-lift not-data-disabled:hover:bg-raise'
    const button = (label: string, icon: ReactNode, onClick: () => void, disabled = false) => (
      <Button
        key={label}
        variant="icon"
        size="icon-xs"
        title={label}
        aria-label={label}
        disabled={disabled}
        className={onPicture}
        onClick={onClick}
      >
        {icon}
      </Button>
    )
    if (entry.missing === true) {
      return [
        button(t('files.missing.find'), <Search aria-hidden />, () => setFinding(entry)),
        button(t('files.missing.forget'), <X aria-hidden />, () => setLeaving(entry)),
      ]
    }
    if (entry.lies === 'media') {
      return [
        ...(movable && entry.asset !== undefined
          ? [
              button(
                t('files.menu.toFolder'),
                <FolderInput aria-hidden />,
                () => {
                  if (entry.asset !== undefined) moveOut.mutate([entry.asset])
                },
                moveOut.isPending,
              ),
            ]
          : []),
        button(t('files.detach'), <X aria-hidden />, () => setLeaving(entry)),
      ]
    }
    return [
      button(t('folder.reveal'), <FolderOpen aria-hidden />, () => gestures.reveal(entry)),
      ...(finishable(entry)
        ? [
            button(
              t('folder.finished.makeIt'),
              <CircleCheck aria-hidden />,
              () => finish.mutate(entry),
              finish.isPending,
            ),
          ]
        : []),
    ]
  }

  const empty = files.data !== undefined && files.data.files.length === 0

  return (
    <Frame
      className={cn(
        'rounded-lg transition-colors',
        over && 'outline-2 outline-dashed outline-offset-4 outline-accent',
      )}
      head={
        // The cover's prompt has a tab of its own since v0.86 (`tabs/cover`);
        // what stands here is what adds a file, where the work's folder is,
        // and how the files are arranged.
        <div className="flex w-full flex-col gap-2">
          <div className="flex w-full flex-wrap items-center gap-2">
            {covered && (
              <Button size="sm" disabled={busy || attach.isPending} onClick={changeCover}>
                <ImageIcon aria-hidden />
                {worn === undefined ? t('files.setCover') : t('files.changeCover')}
              </Button>
            )}
            <Button size="sm" disabled={busy || attach.isPending} onClick={() => void pick()}>
              <Paperclip aria-hidden />
              {t('files.attach')}
            </Button>
            {!empty && (
              <Button size="sm" variant="ghost" onClick={() => setDoubling(true)}>
                <CopyMinus aria-hidden />
                {t('duplicates.find')}
              </Button>
            )}
            {!empty && namesByTemplate && folder?.state === 'found' && (
              <Button size="sm" variant="ghost" onClick={() => setNaming(true)}>
                <TextCursorInput aria-hidden />
                {t('naming.open')}
              </Button>
            )}
            <span className="ml-auto text-xs text-faint">
              {over ? t('files.dropHere') : hintOf(folder, t)}
            </span>
          </div>
          <FolderLine
            work={work}
            folder={folder}
            fetching={files.isFetching}
            onRefresh={() => void files.refetch()}
          />
          {!empty && <FilesToolbar look={look} onChange={arrangeAs} counts={counts} />}
        </div>
      }
    >
      <Scroll label={t('card.tab.files')} contentClassName="flex flex-col gap-3">
        {files.isPending ? (
          <Skeleton className="h-32 w-full" />
        ) : files.isError ? (
          <p className="text-sm text-bad">{t('folder.loadFailed')}</p>
        ) : empty ? (
          // Nothing yet: the place to drop the first files, said as one.
          <DropZone
            over={over}
            hint={covered ? t('files.empty') : t('files.emptyNoCover')}
            disabled={busy || attach.isPending}
            onPick={() => void pick()}
          />
        ) : groups.length === 0 ? (
          <Said>{t('files.noneOfThese')}</Said>
        ) : (
          <FileEntries
            groups={groups}
            view={look.view}
            sort={look}
            onSort={(sorted) => arrangeAs({ ...look, ...sorted })}
            pathHeadings
            headingOf={headingOf}
            headingAction={headingAction}
            onOpen={openEntry}
            openLabel={openLabel}
            menu={menuOf}
            playing={player?.selected}
            whereOf={whereOf}
            actions={actionsOf}
            onPress={
              covered
                ? (entry, event) =>
                    pressPicture(event, {
                      workId: work.id,
                      name: entry.name,
                      path: entry.path,
                      wear: () => wear.mutate(entry),
                    })
                : undefined
            }
          />
        )}
        {files.data?.truncated === true && (
          <Said>
            {t('folder.truncated', {
              count: entries.filter((entry) => entry.lies === 'folder').length,
            })}
          </Said>
        )}
      </Scroll>

      <CarriedPicture workId={work.id} />

      <DuplicatesDialog workId={work.id} open={doubling} onOpenChange={setDoubling} />
      <NamingDialog workId={work.id} open={naming} onOpenChange={setNaming} />
      {twinDialog}

      <FileViewer
        entries={groups.flatMap((group) => group.entries).filter((entry) => entry.missing !== true)}
        current={viewing}
        onChange={setViewing}
        onOpenOutside={gestures.openOutside}
        onReveal={gestures.reveal}
        extra={(entry) =>
          wearable(entry) ? (
            <Button disabled={wear.isPending} onClick={() => wear.mutate(entry)}>
              <BookImage aria-hidden />
              {t('files.menu.setCover')}
            </Button>
          ) : null
        }
      />

      <CoverPicker
        open={choosingCover}
        onOpenChange={setChoosingCover}
        pictures={pictures}
        onWear={(entry) => wear.mutate(entry)}
        onFromDisk={() => {
          setChoosingCover(false)
          void pick(COVER)
        }}
      />

      <FindFile
        workId={work.id}
        entry={finding}
        onClose={() => setFinding(null)}
        onFound={(entry, path) => relink.mutate({ entry, path })}
        onPick={(entry) => void pickFor(entry)}
        onForget={(entry) => setLeaving(entry)}
      />

      <PromptDialog
        open={renaming !== null}
        onOpenChange={(asking) => {
          if (!asking) setRenaming(null)
        }}
        title={t('files.menu.renameTitle', { name: renaming?.name ?? '' })}
        label={
          renaming?.lies === 'media'
            ? t('files.menu.renameLabelAttached')
            : t('files.menu.renameLabel')
        }
        description={
          renaming?.lies === 'media'
            ? t('files.menu.renameBodyAttached', { name: renaming.asset?.original_name ?? '' })
            : undefined
        }
        initialValue={renaming?.name ?? ''}
        confirmLabel={t('files.menu.renameConfirm')}
        onSubmit={(name) => {
          if (renaming !== null && name.trim() !== renaming.name) {
            rename.mutate({ entry: renaming, name: name.trim() })
          }
        }}
      />

      {/* Asked, because the record goes: to kilna's trash, from where it
          comes back. A copy in `media/` goes with it; a file anywhere else
          stays on disk - the question says which. */}
      <ConfirmAction
        open={leaving !== null}
        onOpenChange={(asking) => {
          if (!asking) setLeaving(null)
        }}
        title={
          leaving?.lies === 'media'
            ? t('files.detachTitle', { name: leaving.name })
            : t('files.forgetTitle', { name: leaving?.name ?? '' })
        }
        description={leaving?.lies === 'media' ? t('files.detachBody') : t('files.forgetBody')}
        actionLabel={
          leaving?.lies === 'media' ? t('files.detachConfirm') : t('files.forgetConfirm')
        }
        pending={detach.isPending}
        onConfirm={() => {
          if (leaving?.asset !== undefined) detach.mutate(leaving.asset)
        }}
      />

      {/* Asked, because it leaves the folder: to the system's recycle bin,
          where it can be brought back from - kilna's own undo does not
          reach a file on disk. */}
      <ConfirmAction
        open={binning !== null}
        onOpenChange={(asking) => {
          if (!asking) setBinning(null)
        }}
        title={t('files.menu.toBinTitle', { name: binning?.name ?? '' })}
        description={t('files.menu.toBinBody')}
        actionLabel={t('files.menu.toBinConfirm')}
        pending={bin.isPending}
        onConfirm={() => {
          if (binning !== null) bin.mutate(binning)
        }}
      />
    </Frame>
  )
}

/**
 * Whether a copy kilna keeps can be moved into its work's folder: the work
 * has one to name - a media folder on this machine and a kind that names its
 * folders. The backend says the last word; this only decides the offer.
 */
function canMove(folder: WorkFolder | undefined): boolean {
  return folder?.root !== undefined && (folder.state === 'found' || folder.state === 'absent')
}

/** Where a file attached lands, said where it is added - and what a backup
 *  of the space carries, which is only what lies in the space itself
 *  (v0.189: until then the tab said every file was copied into the
 *  workspace, and a backup carried it). */
function hintOf(folder: WorkFolder | undefined, t: ReturnType<typeof useTranslation>['t']) {
  return canMove(folder) ? t('files.hint.folder') : t('files.hint.space')
}

/** The folder a file lies in, from its whole path. */
function parentOf(path: string): string {
  const cut = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  return cut === -1 ? path : path.slice(0, cut)
}

/**
 * The picture being carried onto the cover, under the pointer: small, and
 * saying where to let it go.
 */
function CarriedPicture({ workId }: { workId: string }) {
  const { carried, x, y, over } = useCarry()
  if (carried?.workId !== workId) return null
  return (
    <div
      aria-hidden
      className={cn(
        'pointer-events-none fixed [z-index:var(--z-modal)] flex h-20 w-20 flex-col overflow-hidden rounded-md border bg-raise shadow-lift',
        over ? 'border-accent' : 'border-line',
      )}
      style={{ left: x + 14, top: y + 14 }}
    >
      <MediaPreview path={carried.path} alt="" className="min-h-0 w-full flex-1 object-cover" />
      <p className="truncate px-1.5 py-0.5 text-2xs">{carried.name}</p>
    </div>
  )
}

/**
 * Where the first files are dropped (FR-14): a place drawn as one, with the
 * other way in beside it. It takes any files, several at once; while files
 * are held over the window it says so.
 */
function DropZone({
  over,
  hint,
  disabled,
  onPick,
}: {
  over: boolean
  hint: string
  disabled: boolean
  onPick: () => void
}) {
  const { t } = useTranslation()
  return (
    <div
      className={cn(
        'flex flex-col items-center gap-2 rounded-lg border border-dashed px-4 py-8 text-center transition-colors',
        over ? 'border-accent bg-soft forced-selected' : 'border-line-2',
      )}
    >
      <Upload aria-hidden className="size-6 text-faint" />
      <p className="text-sm font-semibold">{over ? t('files.dropHere') : t('files.dropZone')}</p>
      <p className="max-w-prose text-xs text-dim">{hint}</p>
      <Button size="sm" disabled={disabled} onClick={onPick}>
        <Paperclip aria-hidden />
        {t('files.attach')}
      </Button>
    </div>
  )
}
