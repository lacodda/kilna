import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { open } from '@tauri-apps/plugin-dialog'
import {
  BadgeCheck,
  BookImage,
  CircleCheck,
  ClipboardCopy,
  CloudDownload,
  CloudOff,
  CloudUpload,
  Copy,
  CopyMinus,
  Download,
  ExternalLink,
  Eye,
  File as FileIcon,
  FolderInput,
  FolderOpen,
  HardDrive,
  Image as ImageIcon,
  Paperclip,
  Pencil,
  PictureInPicture2,
  RotateCw,
  Search,
  TextCursorInput,
  Trash2,
  Unlink,
  Upload,
  X,
} from 'lucide-react'
import {
  chooseCover,
  chooseCoverFile,
  detachAsset,
  markCandidates,
  moveAssetToFolder,
  relinkAsset,
  renameAsset,
} from '@/lib/api/assets'
import { moveWorkFiles, renameWorkFile, trashFolderFile } from '@/lib/api/folders'
import { cloudCancel, cloudFetch, cloudRetry, cloudSend } from '@/lib/api/cloud'
import i18n from '@/i18n'
import { playTrack, usePlaying } from '@/lib/player'
import { isGhost, isPending, previewsOf, withCloud } from '@/lib/cloud'
import { formatBytes } from '@/lib/format'
import type { Asset, Work, WorkFolder } from '@/lib/api/types'
import { updateWork } from '@/lib/api/works'
import { announceEdited } from '@/lib/edited'
import {
  arrange,
  assetName,
  CATEGORIES,
  ELSEWHERE_PLACE,
  entryOfWorkFile,
  type FileCategory,
  type FileEntry,
  type FileGroup,
  type FilesLook,
  keepKindLook,
  kindLook,
  loadLook,
  MEDIA_PLACE,
  opensInSystem,
  saveLook,
} from '@/lib/fileList'
import { keys } from '@/lib/query/keys'
import { queries } from '@/lib/query/queries'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { pictureIn, readPicture } from '@/lib/pastedPicture'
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
import { useListening } from '@/features/listen/useListening'
import { aboutWork } from '@/features/work/player'
import { carryJustEnded, pressFile, useCarry } from '@/features/work/coverCarry'
import type { RowAction } from '@/components/RowMenu'
import { useBringing } from '@/components/useBringing'
import { NamingDialog } from '@/features/work/tabs/files/NamingDialog'
import { FileEntries, type Choosing } from '@/features/work/tabs/files/FileEntries'
import { SelectionBar, type Batch } from '@/features/work/tabs/files/FileSelection'
import { isStep, stepFrom } from '@/features/work/tabs/files/choosing'
import { heldNames, RenameChosen } from '@/features/work/tabs/files/RenameChosen'
import { useChoiceBand } from '@/features/work/tabs/files/useChoiceBand'
import { isTypingTarget } from '@/components/ui/shortcut'
import { CoverPicker, FindFile } from '@/features/work/tabs/files/FileDialogs'
import { Viewer } from '@/components/Viewer'
import { copiesAsPicture, copyPicture } from '@/lib/copyPicture'
import { openOutside, reveal } from '@/lib/openFile'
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
  // How the tab is arranged: as the last work of this kind was (v0.196),
  // else the person's, kept on this machine - in the view the
  // space opens its files in until they choose one (v0.191).
  const spaceView = config.files?.view ?? 'tiles'
  const [look, setLook] = useState<FilesLook>(
    () => kindLook(work.kind, spaceView) ?? loadLook(localStorage, spaceView),
  )
  const arrangeAs = (next: FilesLook) => {
    setLook(next)
    saveLook(next, localStorage, next.view !== look.view)
    keepKindLook(work.kind, next)
  }
  const playing = usePlaying().track?.path
  const listening = useListening()
  const gestures = useFileGestures()
  // The file open in the viewer, by its key.
  const [viewing, setViewing] = useState<string | null>(null)

  const files = useQuery(queries.files(work.id))
  const folder = files.data?.folder
  // How the work's files stand with the space's cloud (v0.193): marked on
  // them, and the files only the cloud holds drawn where they were.
  const cloud = useQuery(queries.workCloud(work.id)).data
  const transfers = useQuery({ ...queries.cloudTransfers(), enabled: cloud?.on === true }).data
  const entries = useMemo(
    () => withCloud((files.data?.files ?? []).map(entryOfWorkFile), cloud, transfers),
    [files.data, cloud, transfers],
  )
  // What the files' names are searched for (v0.202): a name or the folder
  // inside the work's it lies in. Another work starts with none.
  const [searched, setSearched] = useState({ work: work.id, query: '' })
  if (searched.work !== work.id) setSearched({ work: work.id, query: '' })
  const query = searched.query
  const matching = useMemo(() => entries.filter((entry) => named(entry, query)), [entries, query])
  const groups = arrange(matching, look)
  const shown = groups.flatMap((group) => group.entries)
  const worn = entries.find((entry) => entry.roles.includes('cover'))

  // The files chosen to do something to all at once (v0.201), by key, and
  // the one a Shift press runs from. Another work starts with none; a file
  // the filter hides is not acted on, chosen or not.
  const [picked, setPicked] = useState<Picked>({ work: work.id, keys: NONE, anchor: null })
  if (picked.work !== work.id) setPicked({ work: work.id, keys: NONE, anchor: null })
  const chosen = shown.filter((entry) => picked.keys.has(entry.key))
  const clearChoice = () => setPicked({ work: work.id, keys: NONE, anchor: null })
  const choose = (entry: FileEntry, how: Choosing) => {
    const next = new Set(picked.keys)
    const from = shown.findIndex((one) => one.key === picked.anchor)
    const to = shown.findIndex((one) => one.key === entry.key)
    if (how === 'range' && from !== -1 && to !== -1) {
      const [low, high] = from < to ? [from, to] : [to, from]
      // The anchor's own state decides the run, as in the catalogue: from a
      // chosen file it chooses, from one let go of it lets go.
      const adding = picked.anchor !== null && picked.keys.has(picked.anchor)
      for (const one of shown.slice(low, high + 1)) {
        if (adding) next.add(one.key)
        else next.delete(one.key)
      }
      setPicked({ ...picked, keys: next, base: undefined })
      return
    }
    if (!next.delete(entry.key)) next.add(entry.key)
    setPicked({ work: work.id, keys: next, anchor: entry.key })
  }
  // Shift and the arrows (v0.263): the run from the anchor - or from the
  // file the keyboard stood on - to the file it moved to, over what was
  // chosen before the run began.
  const extendTo = (from: string, to: string) => {
    const anchor =
      picked.anchor !== null && shown.some((one) => one.key === picked.anchor)
        ? picked.anchor
        : from
    const base = picked.base ?? picked.keys
    const a = shown.findIndex((one) => one.key === anchor)
    const b = shown.findIndex((one) => one.key === to)
    if (a === -1 || b === -1) return
    const next = new Set(base)
    for (const one of shown.slice(Math.min(a, b), Math.max(a, b) + 1)) next.add(one.key)
    setPicked({ work: work.id, keys: next, anchor, base })
  }
  // The files as the keyboard walks them: the region they are drawn in, and
  // whether they stand in a grid.
  const filesRegion = useRef<HTMLDivElement>(null)
  const grid = look.view === 'large' || look.view === 'tiles'
  // The keyboard among the files (v0.263, wish 10057): the arrows, Home and
  // End walk them - a grid by its rows and columns - and with Shift choose
  // the run walked; Space chooses the file stood on or lets it go, Enter
  // opens it.
  const onWalk = (event: KeyboardEvent<HTMLDivElement>): boolean => {
    if (!(event.target instanceof Element) || event.altKey) return false
    const item = event.target.closest<HTMLElement>('[data-file-key]')
    const root = filesRegion.current
    if (item === null || root === null) return false
    const key = item.dataset.fileKey ?? ''
    if (event.key === ' ' && event.target.hasAttribute('data-file-open')) {
      event.preventDefault()
      const entry = shown.find((one) => one.key === key)
      if (entry !== undefined) choose(entry, event.shiftKey ? 'range' : 'toggle')
      return true
    }
    if (!isStep(event.key)) return false
    event.preventDefault()
    const items = [...root.querySelectorAll<HTMLElement>('[data-file-key]')]
    const to = stepFrom(
      items.map((one) => one.getBoundingClientRect()),
      items.indexOf(item),
      event.key,
      grid,
    )
    const next = to === undefined ? undefined : items[to]
    if (next === undefined) return true
    next.querySelector<HTMLElement>('[data-file-open]')?.focus()
    if (event.shiftKey && next.dataset.fileKey !== undefined) extendTo(key, next.dataset.fileKey)
    return true
  }
  // A Space let go on a file's control would open it: Space chooses here.
  const onWalkUp = (event: KeyboardEvent<HTMLDivElement>) => {
    if (
      event.key === ' ' &&
      event.target instanceof Element &&
      event.target.hasAttribute('data-file-open')
    )
      event.preventDefault()
  }
  // The bar stands where the arrangement was, as tall as it was (v0.263):
  // in a narrow card the arrangement wraps to two rows and the bar takes
  // one, and the list under them jumped when the first file was chosen -
  // under a band being drawn, too.
  const choosing = chosen.length > 0
  const arranging = useRef<HTMLDivElement>(null)
  const [arrangingHeight, setArrangingHeight] = useState<number>()
  useEffect(() => {
    const box = arranging.current
    if (box === null || choosing) return
    const observer = new ResizeObserver(() => setArrangingHeight(box.offsetHeight))
    observer.observe(box)
    return () => observer.disconnect()
  }, [choosing])
  // A band drawn over the files chooses every file it touches (v0.263).
  const scrollRegion = useRef<HTMLDivElement>(null)
  const band = useChoiceBand(scrollRegion, {
    enabled: shown.length > 0,
    chosen: () => picked.keys,
    onChoose: (keys, first) => setPicked({ work: work.id, keys, anchor: first }),
  })
  // Ctrl+A chooses every file shown, Escape lets them go - by the key's
  // place, so a Russian layout's Ф is the same A (v0.201).
  const onChoiceKeys = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!(event.target instanceof Node) || !event.currentTarget.contains(event.target)) return
    if (isTypingTarget(event.target)) return
    if (onWalk(event)) return
    const command = event.ctrlKey || event.metaKey
    if (event.code === 'KeyA' && command && !event.altKey && !event.shiftKey) {
      event.preventDefault()
      setPicked({ work: work.id, keys: new Set(shown.map((one) => one.key)), anchor: null })
    } else if (event.key === 'Escape' && picked.keys.size > 0) {
      event.preventDefault()
      clearChoice()
    }
  }
  const [moving, setMoving] = useState(false)
  const [binningChosen, setBinningChosen] = useState(false)
  const pictures = entries.filter(
    (entry) => entry.category === 'image' && entry.missing !== true && !isGhost(entry),
  )
  // What freeing the work's space would send and free: every file of its
  // folder on the disk but the cover it wears.
  const freeable = entries.filter((entry) => canFree(entry, cloud?.on === true))
  const [freeing, setFreeing] = useState(false)

  // What a change to a file of the work disturbs: the list, the folder's
  // own reading, every cover, and the tab's number.
  const settled = [
    keys.assetsFor(work.id),
    keys.folderFor(work.id),
    keys.covers,
    keys.cardCounts(work.id),
    // The day its cover changed (v0.235).
    keys.catalogue,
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

  // To the space's cloud (v0.193): kept here, or its place freed once it is
  // there - with the picture it is known by from then on, drawn here.
  const send = useAppMutation({
    mutationFn: async ({ sent, free }: { sent: FileEntry[]; free: boolean }) => {
      const previews = free ? await previewsOf(sent.map((entry) => entry.path)) : []
      return cloudSend({
        paths: sent.map((entry) => entry.path),
        free,
        previews,
        language: i18n.language,
      })
    },
    failure: 'cloud.sendFailed',
    refresh: [keys.cloudTransfers],
    onSuccess: (asked, { free }) => {
      setFreeing(false)
      if (asked.count === 0) return
      say.ok(
        t(free ? 'cloud.askedFree' : 'cloud.askedUp', {
          count: asked.count,
          size: formatBytes(asked.bytes),
        }),
      )
    },
  })

  // Back from the cloud to its place.
  const bringBack = useAppMutation({
    mutationFn: (entry: FileEntry) => cloudFetch([entry.path], i18n.language),
    failure: 'cloud.fetchFailed',
    refresh: [keys.cloudTransfers],
    onSuccess: (_, entry) => say.ok(t('cloud.askedDown', { name: entry.name })),
  })

  const stop = useAppMutation({
    mutationFn: (id: string) => cloudCancel(id),
    failure: 'cloud.cancelFailed',
    refresh: [keys.cloudTransfers],
  })

  const retry = useAppMutation({
    mutationFn: cloudRetry,
    failure: 'cloud.retryFailed',
    refresh: [keys.cloudTransfers],
  })

  // Pictures of the folder chosen together, recorded where they lie as
  // candidates for the cover (v0.201): one undo lets them go.
  const markChosen = useAppMutation({
    mutationFn: (sent: FileEntry[]) =>
      markCandidates(
        work.id,
        sent.map((entry) => entry.path),
      ),
    failure: 'files.select.candidatesFailed',
    onSuccess: (count) => {
      clearChoice()
      announceEdited({
        client,
        message: t('files.select.marked', { count }),
        refresh: [...settled, keys.journal],
      })
    },
  })

  // Files chosen together, moved into a folder inside the work's (v0.201):
  // made when it is not there, and one undo takes them all back.
  const moveChosen = useAppMutation({
    mutationFn: ({ sent, into }: { sent: FileEntry[]; into: string }) =>
      moveWorkFiles(
        work.id,
        sent.map((entry) => entry.path),
        into,
      ),
    failure: 'files.select.moveFailed',
    onSuccess: (count, { into }) => {
      clearChoice()
      setMoving(false)
      announceEdited({
        client,
        message: t('files.select.moved', { count, folder: into === '' ? t('folder.top') : into }),
        refresh: [...settled, ...refresh.finishedFile(work.id), keys.journal],
      })
    },
  })

  // Files chosen together, to the system's recycle bin one after another:
  // what went before a failure stays gone, and the list says so.
  const binChosen = useAppMutation({
    mutationFn: async (sent: FileEntry[]) => {
      try {
        for (const entry of sent) await trashFolderFile(work.id, entry.relative ?? '')
      } catch (cause) {
        setBinningChosen(false)
        for (const key of settled) void client.invalidateQueries({ queryKey: key })
        throw cause
      }
      return sent.length
    },
    failure: 'files.menu.toBinFailed',
    refresh: [...settled, ...refresh.finishedFile(work.id)],
    onSuccess: (count) => {
      setBinningChosen(false)
      clearChoice()
      say.ok(t('files.select.binned', { count }))
    },
  })

  // Files chosen together brought back from the cloud (v0.263).
  const fetchChosen = useAppMutation({
    mutationFn: (sent: FileEntry[]) =>
      cloudFetch(
        sent.map((entry) => entry.path),
        i18n.language,
      ),
    failure: 'cloud.fetchFailed',
    refresh: [keys.cloudTransfers],
    onSuccess: (asked) => {
      clearChoice()
      say.ok(t('files.select.fetched', { count: asked.count, size: formatBytes(asked.bytes) }))
    },
  })

  // Their ways to the cloud or back stopped (v0.263): each one as its own
  // menu stops it, and the ones stopped before a failure stay stopped.
  const stopChosen = useAppMutation({
    mutationFn: async (sent: FileEntry[]) => {
      let stopped = 0
      for (const entry of sent) {
        if (entry.transfer === undefined) continue
        await cloudCancel(entry.transfer.id)
        stopped += 1
      }
      return stopped
    },
    failure: 'cloud.cancelFailed',
    refresh: [keys.cloudTransfers],
    onSuccess: (count) => {
      clearChoice()
      say.ok(t('files.select.stopped', { count }))
    },
  })
  const [renamingChosen, setRenamingChosen] = useState(false)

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

  // A picture pasted while the tab is open is the work's (v0.202): a frame
  // copied from a generator's page or a screenshot comes in with no trip
  // through the disk, the way a dropped file does - asked about when the
  // space has it already. A paste into a box is the box's.
  const bringPasted = attach.mutate
  useEffect(() => {
    const onPaste = (event: ClipboardEvent) => {
      if (isTypingTarget(event.target)) return
      const file = pictureIn(event)
      if (file === undefined) return
      event.preventDefault()
      readPicture(file).then(
        ({ bytes, name }) =>
          bringPasted({ bytes: new Uint8Array(bytes), name, asset: { work_id: work.id } }),
        (cause: unknown) => say.failedTo(t('files.attachFailed'), cause),
      )
    }
    window.addEventListener('paste', onPaste)
    return () => window.removeEventListener('paste', onPaste)
  }, [bringPasted, work.id, t])

  const counts = useMemo(() => {
    const counted = Object.fromEntries(CATEGORIES.map((one) => [one, 0])) as Record<
      FileCategory,
      number
    >
    for (const entry of matching) counted[entry.category] += 1
    return counted
  }, [matching])

  const movable = canMove(folder)
  const wearable = (entry: FileEntry) =>
    covered &&
    entry.category === 'image' &&
    entry.missing !== true &&
    !isGhost(entry) &&
    !entry.roles.includes('cover')
  const finishable = (entry: FileEntry) =>
    entry.lies === 'folder' &&
    entry.missing !== true &&
    !isGhost(entry) &&
    (entry.category === 'video' || entry.category === 'audio') &&
    !entry.roles.includes('finished')

  // What the files chosen together can have done to them: each gesture the
  // files of the choice it fits, the way each file's own menu offers it.
  const here = (entry: FileEntry) =>
    entry.lies === 'folder' && entry.missing !== true && !isGhost(entry)
  // A file the cloud has a copy of moves with it (v0.257): the copy follows
  // through the queue. One on its way to or from the cloud right now stays
  // until it is there.
  const canMoveOne = (entry: FileEntry) =>
    folder?.state === 'found' && here(entry) && entry.transfer?.state !== 'running'
  const batch: Batch = {
    send: chosen.filter(
      (entry) =>
        cloud?.on === true && here(entry) && !isPending(entry.transfer) && entry.cloud !== 'up',
    ),
    free: chosen.filter((entry) => canFree(entry, cloud?.on === true)),
    fetch: chosen.filter(
      (entry) =>
        cloud?.on === true &&
        entry.lies === 'folder' &&
        isGhost(entry) &&
        !isPending(entry.transfer),
    ),
    // A move in the cloud that runs is a moment's work and is not stopped,
    // as its own menu says (v0.257).
    stop: chosen.filter(
      (entry) =>
        entry.transfer !== undefined &&
        isPending(entry.transfer) &&
        !(entry.transfer.direction === 'move' && entry.transfer.state === 'running'),
    ),
    candidates: covered
      ? chosen.filter(
          (entry) => here(entry) && entry.category === 'image' && entry.asset === undefined,
        )
      : [],
    move: chosen.filter(canMoveOne),
    rename: chosen.filter(
      (entry) =>
        folder?.state === 'found' &&
        here(entry) &&
        entry.relative !== undefined &&
        entry.transfer?.state !== 'running',
    ),
    bin: chosen.filter((entry) => here(entry) && entry.relative !== undefined),
  }
  const batchBusy =
    send.isPending ||
    fetchChosen.isPending ||
    stopChosen.isPending ||
    markChosen.isPending ||
    moveChosen.isPending ||
    binChosen.isPending

  // What goes out of the window with a file pressed (v0.202): every file
  // chosen with it that is on the disk, or the file alone.
  const carriedOut = (entry: FileEntry): string[] =>
    picked.keys.has(entry.key)
      ? chosen.filter((one) => one.missing !== true && !isGhost(one)).map((one) => one.path)
      : [entry.path]

  // A file carried onto a folder of the work's (v0.202) moves into it, with
  // the files chosen with it that can move; a file already there stays.
  const movedWith = (entry: FileEntry): ((into: string) => void) | undefined => {
    const moving = (picked.keys.has(entry.key) ? chosen : [entry]).filter(canMoveOne)
    if (moving.length === 0) return undefined
    return (into) => {
      const sent = moving.filter((one) => one.place !== into)
      if (sent.length > 0) moveChosen.mutate({ sent, into })
    }
  }

  // A file the work had already, looked at where it lies in the list.
  const showThere = ({ path }: AlreadyThere) => {
    const entry = entries.find((one) => one.path === path)
    if (entry !== undefined) setViewing(entry.key)
  }

  // A sound is played, one only the cloud holds once it is back; a file that
  // is not there is looked for; everything else is looked at in the viewer (FR-14) - a
  // file only the cloud holds too, by its cloud's picture, with the way to
  // bring it back (v0.221). A press that carried a picture onto the cover
  // opens nothing.
  const openEntry = (entry: FileEntry) => {
    if (carryJustEnded()) return
    if (entry.missing === true) {
      setFinding(entry)
      return
    }
    if (entry.category === 'audio') {
      const { path, name } = entry
      playTrack({ path, name, where: whereOf(entry), away: isGhost(entry), about: aboutWork(work) })
      return
    }
    setViewing(entry.key)
  }
  const openLabel = (entry: FileEntry) =>
    entry.missing === true
      ? t('files.missing.findNamed', { name: entry.name })
      : entry.category === 'audio'
        ? t('player.play', { name: entry.name })
        : isGhost(entry)
          ? t('cloud.viewNamed', { name: entry.name })
          : t('picture.look', { name: entry.name })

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
    if (isGhost(entry)) {
      return [
        { key: 'view', icon: Eye, label: t('files.menu.view'), onSelect: () => openEntry(entry) },
        ...cloudActions(entry),
        {
          key: 'path',
          icon: ClipboardCopy,
          label: t('files.menu.copyPath'),
          onSelect: () => gestures.copyPath(entry),
        },
      ]
    }
    if (entry.missing === true) {
      return [
        {
          key: 'find',
          icon: Search,
          label: t('files.missing.find'),
          onSelect: () => setFinding(entry),
        },
        {
          key: 'path',
          icon: ClipboardCopy,
          label: t('files.menu.copyPath'),
          onSelect: () => gestures.copyPath(entry),
        },
        {
          key: 'remove',
          icon: Unlink,
          label: t('files.missing.forget'),
          tone: 'danger',
          onSelect: () => setLeaving(entry),
        },
      ]
    }
    return [
      {
        key: 'view',
        icon: Eye,
        label: entry.category === 'audio' ? t('files.menu.play') : t('files.menu.view'),
        onSelect: () => openEntry(entry),
      },
      ...optional(entry.category === 'video', {
        key: 'watch',
        icon: PictureInPicture2,
        label: t('clip.watch'),
        onSelect: () =>
          playTrack({
            path: entry.path,
            name: entry.name,
            where: whereOf(entry),
            clip: true,
            about: aboutWork(work),
          }),
      }),
      ...(entry.category === 'audio' || entry.category === 'video'
        ? listening.actions({ workId: work.id, title: work.title, file: entry.name })
        : []),
      ...optional(copiesAsPicture(entry), {
        key: 'copy',
        icon: Copy,
        label: t('picture.copy'),
        onSelect: () => void copyPicture(entry),
      }),
      ...optional(opensInSystem(entry), {
        key: 'outside',
        icon: ExternalLink,
        label: t('viewer.openOutside'),
        onSelect: () => openOutside(entry.path),
      }),
      {
        key: 'reveal',
        icon: FolderOpen,
        label: t('folder.reveal'),
        onSelect: () => reveal(entry.path),
      },
      {
        key: 'rename',
        icon: Pencil,
        label: t('files.menu.rename'),
        onSelect: () => setRenaming(entry),
      },
      ...optional(entry.lies === 'media' && movable && asset !== undefined, {
        key: 'toFolder',
        icon: FolderInput,
        label: t('files.menu.toFolder'),
        onSelect: () => {
          if (asset !== undefined) moveOut.mutate([asset])
        },
      }),
      {
        key: 'save',
        icon: Download,
        label: t('files.menu.saveCopy'),
        onSelect: () => gestures.saveCopy(entry),
      },
      {
        key: 'path',
        icon: ClipboardCopy,
        label: t('files.menu.copyPath'),
        onSelect: () => gestures.copyPath(entry),
      },
      ...optional(finishable(entry), {
        key: 'finished',
        icon: BadgeCheck,
        tone: 'main',
        label: t('folder.finished.makeIt'),
        onSelect: () => finish.mutate(entry),
      }),
      ...optional(wearable(entry), {
        key: 'cover',
        icon: ImageIcon,
        tone: 'main',
        label: t('files.menu.setCover'),
        onSelect: () => wear.mutate(entry),
      }),
      ...cloudActions(entry),
      ...optional(asset !== undefined, {
        key: 'remove',
        icon: Unlink,
        label: entry.lies === 'media' ? t('files.detach') : t('files.menu.forget'),
        tone: 'danger',
        onSelect: () => setLeaving(entry),
      }),
      ...optional(entry.lies === 'folder' && entry.relative !== undefined, {
        key: 'bin',
        icon: Trash2,
        label: t('files.menu.toBin'),
        tone: 'danger',
        onSelect: () => setBinning(entry),
      }),
    ]
  }

  // What can be done with a file and the space's cloud: send it up, free
  // its place, bring it back; stop what is under way, try a failure again.
  function cloudActions(entry: FileEntry): RowAction[] {
    if (cloud?.on !== true || entry.lies !== 'folder') return []
    const transfer = entry.transfer
    // A move in the cloud is a moment's work once it runs, and is not stopped;
    // waiting or failed, its copy may be left where it is (v0.257).
    if (transfer?.direction === 'move') {
      if (transfer.state === 'running') return []
      const leave: RowAction = {
        key: 'cloudStop',
        icon: CloudOff,
        label: t('cloud.menu.stopMove'),
        onSelect: () => stop.mutate(transfer.id),
      }
      if (transfer.state === 'waiting') return [leave]
      return [
        {
          key: 'cloudRetry',
          icon: RotateCw,
          label: t('cloud.menu.retry'),
          onSelect: () => retry.mutate(),
        },
        leave,
      ]
    }
    if (transfer !== undefined && isPending(transfer)) {
      return [
        {
          key: 'cloudStop',
          icon: CloudOff,
          label: transfer.direction === 'up' ? t('cloud.menu.stopUp') : t('cloud.menu.stopDown'),
          onSelect: () => stop.mutate(transfer.id),
        },
      ]
    }
    const again: RowAction[] =
      transfer?.state === 'failed'
        ? [
            {
              key: 'cloudRetry',
              icon: RotateCw,
              label: t('cloud.menu.retry'),
              onSelect: () => retry.mutate(),
            },
          ]
        : []
    if (isGhost(entry)) {
      return [
        {
          key: 'cloudFetch',
          icon: CloudDownload,
          label: t('cloud.menu.fetch'),
          onSelect: () => bringBack.mutate(entry),
        },
        ...again,
      ]
    }
    if (entry.missing === true) return again
    return [
      ...again,
      ...(entry.cloud === 'up'
        ? []
        : [
            {
              key: 'cloudSend',
              icon: CloudUpload,
              label: entry.cloud === 'changed' ? t('cloud.menu.sendAgain') : t('cloud.menu.send'),
              onSelect: () => send.mutate({ sent: [entry], free: false }),
            },
          ]),
      ...(canFree(entry, true)
        ? [
            {
              key: 'cloudFree',
              icon: HardDrive,
              label: t('cloud.menu.free'),
              onSelect: () => send.mutate({ sent: [entry], free: true }),
            },
          ]
        : []),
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
    if (isGhost(entry)) {
      return isPending(entry.transfer)
        ? []
        : [
            button(
              t('cloud.menu.fetch'),
              <CloudDownload aria-hidden />,
              () => bringBack.mutate(entry),
              bringBack.isPending,
            ),
          ]
    }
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
      button(t('folder.reveal'), <FolderOpen aria-hidden />, () => reveal(entry.path)),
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

  // Empty is nothing to show at all: a work whose files are all only in the
  // cloud has its folder bare and every file still drawn, to bring back.
  const empty = files.data !== undefined && entries.length === 0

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
            {freeable.length > 0 && (
              <Button size="sm" variant="ghost" onClick={() => setFreeing(true)}>
                <CloudUpload aria-hidden />
                {t('cloud.freeWork')}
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
          {!empty && (
            <div
              ref={arranging}
              className={cn('w-full', choosing && 'flex items-center')}
              onKeyDown={choosing ? onChoiceKeys : undefined}
              style={choosing ? { minHeight: arrangingHeight } : undefined}
            >
              {choosing ? (
                <SelectionBar
                  chosen={chosen}
                  shown={shown.length}
                  batch={batch}
                  busy={batchBusy}
                  onAll={() =>
                    setPicked({
                      work: work.id,
                      keys: new Set(shown.map((one) => one.key)),
                      anchor: null,
                    })
                  }
                  onClear={clearChoice}
                  onSend={() =>
                    send.mutate({ sent: batch.send, free: false }, { onSuccess: clearChoice })
                  }
                  onFree={() =>
                    send.mutate({ sent: batch.free, free: true }, { onSuccess: clearChoice })
                  }
                  onFetch={() => fetchChosen.mutate(batch.fetch)}
                  onStop={() => stopChosen.mutate(batch.stop)}
                  onCandidates={() => markChosen.mutate(batch.candidates)}
                  onMove={() => setMoving(true)}
                  onRename={() => setRenamingChosen(true)}
                  onBin={() => setBinningChosen(true)}
                />
              ) : (
                <FilesToolbar
                  look={look}
                  onChange={arrangeAs}
                  counts={counts}
                  query={query}
                  onQuery={(next) => setSearched({ work: work.id, query: next })}
                />
              )}
            </div>
          )}
        </div>
      }
    >
      <Scroll
        label={t('card.tab.files')}
        contentClassName="flex flex-col gap-3"
        viewportRef={scrollRegion}
      >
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
          <Said>
            {query.trim() === ''
              ? t('files.noneOfThese')
              : t('files.noneNamed', { query: query.trim() })}
          </Said>
        ) : (
          <div ref={filesRegion} onKeyDown={onChoiceKeys} onKeyUp={onWalkUp}>
            <FileEntries
              groups={groups}
              selected={picked.keys}
              onSelect={choose}
              view={look.view}
              sort={look}
              onSort={(sorted) => arrangeAs({ ...look, ...sorted })}
              pathHeadings
              headingOf={headingOf}
              headingAction={headingAction}
              onOpen={openEntry}
              openLabel={openLabel}
              menu={menuOf}
              playing={playing}
              whereOf={whereOf}
              actions={actionsOf}
              onPress={(entry, event) => {
                const out = carriedOut(entry)
                pressFile(event, {
                  carried: {
                    workId: work.id,
                    name: entry.name,
                    path: entry.path,
                    picture: entry.category === 'image',
                    count: out.length,
                    // Only a picture that can be the cover is let go on it.
                    wear: wearable(entry) ? () => wear.mutate(entry) : undefined,
                    into: movedWith(entry),
                  },
                  out,
                })
              }}
            />
          </div>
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
      {band}
      <RenameChosen
        workId={work.id}
        title={work.title}
        files={batch.rename}
        held={heldNames(entries)}
        open={renamingChosen}
        onOpenChange={setRenamingChosen}
        onRenamed={clearChoice}
      />
      {twinDialog}

      <Viewer
        entries={groups.flatMap((group) => group.entries).filter((entry) => entry.missing !== true)}
        current={viewing}
        onChange={setViewing}
        onFetch={(entry) => bringBack.mutate(entry)}
        // A frame of a clip becomes the cover as a picture brought in does:
        // a new file of the work, worn, and asked about if the space has it.
        onFrame={
          covered
            ? (_entry, { bytes, name }) =>
                attach.mutate({ bytes, name, asset: { work_id: work.id, kind: COVER } })
            : undefined
        }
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

      {/* Asked, because the files leave the disk: each once the cloud has
          it, and kept by a picture - but a space freed is a space whose
          files are a download away. */}
      <ConfirmAction
        open={freeing}
        onOpenChange={setFreeing}
        title={t('cloud.freeWorkTitle', { count: freeable.length })}
        description={[
          t('cloud.freeWorkBody', {
            count: freeable.length,
            size: formatBytes(freeable.reduce((sum, entry) => sum + entry.size, 0)),
          }),
          // Said only of a work that has one: a promise about a cover that
          // is not there reads as one the window did not check.
          ...(worn === undefined ? [] : [t('cloud.freeWorkKeepsCover')]),
        ].join(' ')}
        actionLabel={t('cloud.freeWorkConfirm')}
        pending={send.isPending}
        onConfirm={() => send.mutate({ sent: freeable, free: true })}
      />

      <PromptDialog
        open={moving}
        onOpenChange={setMoving}
        title={t('files.select.moveTitle', { count: batch.move.length })}
        label={t('files.select.moveLabel')}
        description={t('files.select.moveBody')}
        initialValue=""
        confirmLabel={t('files.select.moveConfirm')}
        onSubmit={(into) => {
          if (into.trim() !== '') moveChosen.mutate({ sent: batch.move, into: into.trim() })
        }}
      />

      {/* Asked, as for one file: they leave the folder for the system's
          recycle bin, which kilna's own undo does not reach. */}
      <ConfirmAction
        open={binningChosen}
        onOpenChange={setBinningChosen}
        title={t('files.select.binTitle', { count: batch.bin.length })}
        description={t('files.select.binBody', { count: batch.bin.length })}
        actionLabel={t('files.menu.toBinConfirm')}
        pending={binChosen.isPending}
        onConfirm={() => binChosen.mutate(batch.bin)}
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

/** Whether a file's name, or the folder it lies in, has what was searched
 *  for in it, in any case (v0.202). */
function named(entry: FileEntry, query: string): boolean {
  const sought = query.trim().toLocaleLowerCase()
  if (sought === '') return true
  return `${entry.place}/${entry.name}`.toLocaleLowerCase().includes(sought)
}

/** The files chosen, and the one a Shift press runs from. */
interface Picked {
  work: string
  keys: ReadonlySet<string>
  anchor: string | null
  /** The files chosen before Shift and the arrows began a run (v0.263): the
   *  run is drawn over them again at each step, so it shrinks as well as
   *  grows. Any other choosing forgets it. */
  base?: ReadonlySet<string>
}

/** No file chosen. */
const NONE: ReadonlySet<string> = new Set()

/**
 * Whether a file's place on the disk can be freed: a file of the work's
 * folder that is there, not on its way anywhere, and not the cover the work
 * wears - a card without its face is a card nobody finds (v0.193).
 */
function canFree(entry: FileEntry, on: boolean): boolean {
  return (
    on &&
    entry.lies === 'folder' &&
    entry.missing !== true &&
    !isGhost(entry) &&
    !isPending(entry.transfer) &&
    !entry.roles.includes('cover')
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
  const { carried, x, y, over, folder } = useCarry()
  if (carried?.workId !== workId) return null
  return (
    <div
      aria-hidden
      className={cn(
        'pointer-events-none fixed [z-index:var(--z-modal)] flex h-20 w-20 flex-col overflow-hidden rounded-md border bg-raise shadow-lift',
        over || folder !== null ? 'border-accent' : 'border-line',
      )}
      style={{ left: x + 14, top: y + 14 }}
    >
      {carried.picture ? (
        <MediaPreview
          path={carried.path}
          alt=""
          across={80}
          className="min-h-0 w-full flex-1 object-cover"
        />
      ) : (
        <span className="flex min-h-0 flex-1 items-center justify-center text-faint">
          <FileIcon className="size-7" />
        </span>
      )}
      <p className="flex items-center gap-1 px-1.5 py-0.5 text-2xs">
        <span className="min-w-0 truncate">{carried.name}</span>
        {carried.count > 1 && (
          <span className="ml-auto shrink-0 rounded-full bg-accent px-1 font-mono text-on-accent">
            {carried.count}
          </span>
        )}
      </p>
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
