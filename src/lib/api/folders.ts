import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  Duplicates,
  DuplicatesProgress,
  ExampleFile,
  FilesConfig,
  FolderFile,
  FolderMove,
  MediaFacts,
  MediaMovePlan,
  MediaMoved,
  MediaMoveRequest,
  MediaShift,
  Merged,
  MergeSet,
  NameExample,
  Naming,
  Renaming,
  TextFile,
  WorkFiles,
  WorkFolder,
} from '@/lib/api/types'

// Folders on disk the workspace looks at (ADR 0057): the media folder this
// machine keeps for the open workspace, and each work's folder under it.

/** The media folder of the open workspace on this machine, if one is set. */
export const mediaRoot = () => invoke<string | null>('media_root')
/** Set the media folder, or forget it with `null`; answers with it as it now stands. */
export const setMediaRoot = (path: string | null) =>
  invoke<string | null>('set_media_root', { path })
/** A work's folder on disk, and the files in it. */
export const workFolder = (workId: string) => invoke<WorkFolder>('work_folder', { workId })
/** Open a work's folder in the system's file manager, making it first if it
    is not there: a folder is made when it is first needed (FR-04). Refused
    when there is no telling where it would be. */
export const openWorkFolder = (workId: string) => invoke<WorkFolder>('open_work_folder', { workId })
/** Where the workspace keeps its own files: what `media/<name>` in a note is read against. */
export const mediaDirectory = () => invoke<string>('media_directory')
/** Open a picture, a clip, a sound or a document kilna looks at in the
    program the system opens it with. Anything else is refused by the backend. */
export const openMedia = (path: string) => invoke<void>('open_media', { path })
/** A text read for the viewer: a lyric, subtitles, notes. Only a text under
    the media folder or among the workspace's own files, and only so much
    of it - the answer says when there is more. */
export const readTextFile = (path: string) => invoke<TextFile>('read_text_file', { path })

/** What a clip or a sound says of itself in its header (v0.202). */
export const readMediaFacts = (path: string) => invoke<MediaFacts>('read_media_facts', { path })
/** Save a copy of a file kilna looks at where the person chose. */
export const saveFileCopy = (source: string, destination: string) =>
  invoke<void>('save_file_copy', { source, destination })
/** A work's files as one list (v0.189): its folder's and the recorded ones,
    with what each is to it and the other names its bytes go by. */
export const workFiles = (workId: string) => invoke<WorkFiles>('work_files', { workId })
/** Rename a file of a work on disk, by its whole path - in its folder, or a
    recorded one named where it lay - and answer with its path now. Refused
    onto a name that is taken; its records and a finished file chosen by hand
    follow it, and an undo gives the name back. */
export const renameWorkFile = (workId: string, path: string, name: string) =>
  invoke<string>('rename_work_file', { workId, path, name })
/** Move files of a work's folder into a folder inside it, made when it is
 *  not there (v0.201); answers how many moved. One undo takes them back. */
export const moveWorkFiles = (workId: string, paths: string[], into: string) =>
  invoke<number>('move_work_files', { workId, paths, into })
/** Carry files out of the window to another program (v0.202), drawn under
 *  the pointer by `picture`, a PNG; answers whether they were let go
 *  somewhere that took them. Started while the button is still down. */
export const dragFilesOut = (paths: string[], picture: number[] | null) =>
  invoke<boolean>('drag_files_out', { paths, picture })
/** The files of a work's folder a missing file of it may be now. */
export const foundAgain = (workId: string, assetId: string) =>
  invoke<FolderFile[]>('found_again', { workId, assetId })
/** Move a file of a work's folder to the system's recycle bin. */
export const trashFolderFile = (workId: string, relative: string) =>
  invoke<WorkFolder>('trash_folder_file', { workId, relative })

/** The folders a rename left under the old title: the work's own, and those of
 *  the works made from it, when their folders are named by it. */
export const workFolderMoves = (workId: string, oldTitle: string) =>
  invoke<FolderMove[]>('work_folder_moves', { workId, oldTitle })
/** Move those folders to where the new title puts them; answers what moved. */
export const moveWorkFolders = (workId: string, oldTitle: string) =>
  invoke<FolderMove[]>('move_work_folders', { workId, oldTitle })
/** The files held twice (v0.190): in one work, or - with no work named -
    under the whole media folder and wherever the space records a file. A
    hard link is one file and no duplicate. How far the reading has got
    arrives as `duplicates:progress`. */
export const findDuplicates = (workId?: string) =>
  invoke<Duplicates>('find_duplicates', { workId: workId ?? null })
/** Keep one name of each content and send the others to the recycle bin,
    the records that named them pointed at the one kept - one gesture, so
    one undo takes every file of it out of the bin again. Refused when a
    file is not the same now. */
export const mergeFiles = (sets: MergeSet[]) => invoke<Merged>('merge_files', { sets })
/** The files of a work's folder the space's template names otherwise, each
    with the name it would take (v0.191) - shown before anything moves. */
/** What moving the media folder as asked would do (v0.192): which works'
    folders go where, what holds one back, what stays behind. */
export const mediaMovePlan = (request: MediaMoveRequest) =>
  invoke<MediaMovePlan>('media_move_plan', { request })
/** Move it as the plan the person saw said - `seen` is its moves: one
    gesture, one undo. Refused when anything is held or the plan reads
    otherwise now. */
export const moveMediaFolder = (request: MediaMoveRequest, seen: MediaShift[]) =>
  invoke<MediaMoved>('move_media_folder', { request, seen })
export const renamePlan = (workId: string) => invoke<Renaming[]>('rename_plan', { workId })
/** Rename them as shown: one gesture, one undo. Refused, with nothing
    renamed, when the folder no longer bears the plan. */
export const renameByTemplate = (workId: string, plan: Renaming[]) =>
  invoke<number>('rename_by_template', { workId, plan })
/** Rename files chosen together as the dialog showed them (v0.263): one
    gesture, one undo, refused whole when a name is taken. */
export const renameChosen = (workId: string, plan: Renaming[]) =>
  invoke<number>('rename_chosen', { workId, plan })
/** What a naming calls an example file, while its template is typed. */
export const nameExample = (naming: Naming, file: ExampleFile) =>
  invoke<NameExample>('name_example', { naming, file })
/** How a space keeps its files when it has not said. */
export const filesConfigDefault = () => invoke<FilesConfig>('files_config_default')
/** Tell the backend the language the window speaks: a space that pins no
    language names its files' roles in it. */
export const windowLanguage = (language: string) => invoke<void>('window_language', { language })
/** Hear how far a reading for duplicates has got. */
export const onDuplicatesProgress = (
  handler: (progress: DuplicatesProgress) => void,
): Promise<UnlistenFn> =>
  listen<DuplicatesProgress>('duplicates:progress', (event) => handler(event.payload))
