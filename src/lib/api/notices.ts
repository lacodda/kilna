import { invoke } from '@tauri-apps/api/core'
import type { Notice, NoticeSource, SeenNotice } from '@/lib/api/types'

// The bell: what asks to be looked at, across the spaces of this machine.

/** The event the backend says when the notices of any space change, whoever
 *  wrote it - this window or an agent beside it. */
export const NOTICES_CHANGED = 'app:notices'

export const listNotices = () => invoke<Notice[]>('list_notices')
export const seeNotices = (seen: SeenNotice[]) => invoke<void>('see_notices', { seen })
/** Hear no more of a source, or hear it again. */
export const quietNotices = (source: NoticeSource, quiet: boolean) =>
  invoke<void>('quiet_notices', { source, quiet })
export const quietedNotices = () => invoke<NoticeSource[]>('quieted_notices')
