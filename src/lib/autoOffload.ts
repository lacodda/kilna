import { useCallback } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { storageSummary } from '@/lib/api/cloud'
import { freeFiles } from '@/lib/cloud'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { say } from '@/lib/toast'
import { useProfile } from '@/lib/useProfile'

/**
 * The space's rules for the cloud, kept by themselves (v0.201, task 3207):
 * when the profile says so, what they name is sent up and its place freed.
 * When that is looked at is the background's to say (v1.13): a minute after
 * the space is opened and every six hours after.
 *
 * The freeing itself is in the window, because a file freed is kept by its
 * picture, and only the window can draw one - a clip's frame is a video
 * element's. A window behind the tray draws as well as one in front; the
 * spaces it does not show wait until they are opened, and nothing is lost by
 * it: the rules name the same files next time.
 */
export function useOffload(): () => Promise<void> {
  const { t, i18n } = useTranslation()
  const client = useQueryClient()
  const cloud = useProfile().config.files?.cloud
  const on =
    cloud?.automatic === true &&
    cloud.rules.length > 0 &&
    cloud.plugin !== undefined &&
    cloud.plugin !== '' &&
    cloud.folder.replaceAll('/', '').trim() !== ''
  const language = i18n.language

  return useCallback(async () => {
    if (!on) return
    try {
      const storage = await storageSummary()
      const paths = storage.offload.works.flatMap((work) => work.files.map((file) => file.path))
      if (paths.length === 0) return
      const asked = await freeFiles(paths, language)
      if (asked.count === 0) return
      void client.invalidateQueries({ queryKey: keys.cloudTransfers })
      void client.invalidateQueries({ queryKey: keys.fileStorage })
      say.ok(
        t('storage.auto', { count: asked.count, size: formatBytes(asked.bytes) }),
        t('storage.freeingHint'),
      )
    } catch (cause) {
      say.failedTo(t('storage.autoFailed'), cause)
    }
  }, [on, language, client, t])
}
