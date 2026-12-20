import { useTranslation } from 'react-i18next'
import { save } from '@tauri-apps/plugin-dialog'
import { saveFileCopy } from '@/lib/api/folders'
import type { FileEntry } from '@/lib/fileList'
import { say } from '@/lib/toast'

/**
 * What can be done with a file of a work, attached or on disk, that changes
 * nothing in the workspace (FR-14), beyond what any picture offers
 * (`useFileMenu`): copy its path, save a copy.
 */
export function useFileGestures() {
  const { t } = useTranslation()
  const failed = (cause: unknown) => say.failed(cause)

  return {
    copyPath: (entry: FileEntry) => {
      navigator.clipboard
        .writeText(entry.path)
        .then(() => say.ok(t('files.menu.pathCopied')), failed)
    },
    /** Ask where, and copy the file there. The system's own dialog asks
     *  about writing over a file that is there. */
    saveCopy: (entry: FileEntry) => {
      const run = async () => {
        const to = await save({ defaultPath: entry.name })
        if (to === null) return
        await saveFileCopy(entry.path, to)
        say.ok(t('files.menu.copySaved', { name: entry.name }))
      }
      run().catch((cause: unknown) => say.failedTo(t('files.menu.saveCopyFailed'), cause))
    },
  }
}
