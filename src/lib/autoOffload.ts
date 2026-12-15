import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { useQueryClient } from '@tanstack/react-query'
import { storageSummary } from '@/lib/api/cloud'
import { freeFiles } from '@/lib/cloud'
import { formatBytes } from '@/lib/format'
import { keys } from '@/lib/query/keys'
import { say } from '@/lib/toast'
import { useProfile } from '@/lib/useProfile'

/** How long after the window opens the rules are first looked at: the start
 *  is busy enough without every work's folder read. */
const FIRST_LOOK_MS = 60_000

/** How often the rules are looked at again while the window stays open. */
const EVERY_MS = 6 * 60 * 60_000

/**
 * The space's rules for the cloud, kept by themselves (v0.201, task 3207):
 * when the profile says so, what they name is sent up and its place freed,
 * a minute after the window opens and every six hours after.
 *
 * In the window rather than the backend's runner, because a file freed is
 * kept by its picture, and only the window can draw one - a clip's frame
 * is a video element's. With the window closed nothing is freed, and
 * nothing is lost by waiting: the rules name the same files next time.
 */
export function useAutoOffload() {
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

  useEffect(() => {
    if (!on) return
    let gone = false
    const look = async () => {
      try {
        const storage = await storageSummary()
        const paths = storage.offload.works.flatMap((work) => work.files.map((file) => file.path))
        if (gone || paths.length === 0) return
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
    }
    const first = window.setTimeout(() => void look(), FIRST_LOOK_MS)
    const every = window.setInterval(() => void look(), EVERY_MS)
    return () => {
      gone = true
      window.clearTimeout(first)
      window.clearInterval(every)
    }
  }, [on, language, client, t])
}
