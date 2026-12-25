import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { defaultWindowIcon } from '@tauri-apps/api/app'
import { listen } from '@tauri-apps/api/event'
import { TrayIcon } from '@tauri-apps/api/tray'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { setTrayWords } from '@/lib/api/shell'
import { useBackgroundNews } from '@/lib/background'
import { badgeDisc, badgedIcon, trayLine } from '@/lib/badge'
import { hearMessages, setMessageRules, watchPresence } from '@/lib/outward'
import { queries } from '@/lib/query/queries'

/** The tray's id, as the backend builds it (`tray::ID`). */
const TRAY = 'kilna'

/** Whether there is a Tauri window around the page - not in a browser tab. */
const inTauri = () => '__TAURI_INTERNALS__' in window

/**
 * What the window says outside itself (v0.107): the tray's words and badge,
 * the number on the taskbar, what kilna did by itself, and the click on a notification that brings back what it was about.
 *
 * Mounted once, at the shell. It draws nothing: everything it says is in the
 * system's places, which the page reaches through Tauri. The door back to the
 * window is the backend's (`tray.rs`); the words on it are the page's.
 */
export function Outside() {
  useTrayWords()
  useBadges()
  useNoticeClicks()
  useBackgroundNews()
  return null
}

/** The tray's menu in the window's language, sent again when it changes. */
function useTrayWords() {
  const { t, i18n } = useTranslation()
  const language = i18n.resolvedLanguage
  useEffect(() => {
    if (!inTauri()) return
    setTrayWords({
      open: t('outside.trayOpen'),
      quit: t('outside.trayQuit'),
      language: language ?? 'en',
      // For a start that fails before there is a page to say it (v1.38). The
      // core puts in what it knows then.
      refusal: {
        newer_title: t('outside.refusal.newerTitle'),
        newer: t('outside.refusal.newer', { version: '{version}', path: '{path}' }),
        failed_title: t('outside.refusal.failedTitle'),
        failed: t('outside.refusal.failed', { cause: '{cause}', path: '{path}' }),
        releases: t('outside.refusal.releases'),
        close: t('outside.refusal.close'),
      },
    }).catch(() => undefined)
  }, [t, language])
}

/**
 * The count of what is going, on the taskbar while the window is open and
 * on the tray while it is closed - with the tray's tooltip saying it in
 * words.
 */
function useBadges() {
  const { t } = useTranslation()
  const busy = useQuery(queries.activity()).data
  const [hidden, setHidden] = useState(false)

  useEffect(() => {
    const stop = listen<boolean>('app:background', ({ payload }) => setHidden(payload))
    return () => {
      void stop.then((unlisten) => unlisten())
    }
  }, [])

  useEffect(() => {
    if (!inTauri() || busy === undefined) return
    let gone = false
    const count = busy.running
    const draw = async () => {
      const window = getCurrentWindow()
      // Windows lays a picture over the taskbar button; the other systems
      // keep a count of their own. Each refuses what it does not do, and
      // neither refusal is worth a word.
      // A picture handed to the system is a resource the backend holds for
      // the page; each is let go once it has been given.
      const disc = count > 0 ? await badgeDisc(count) : null
      if (!gone) {
        await window.setOverlayIcon(disc ?? undefined).catch(() => undefined)
        await window.setBadgeCount(count > 0 ? count : undefined).catch(() => undefined)
      }
      await disc?.close().catch(() => undefined)
      if (!hidden || gone) return
      const tray = await TrayIcon.getById(TRAY)
      if (tray === null || gone) return
      await tray.setTooltip(trayLine(busy, t))
      const base = await defaultWindowIcon()
      const icon = base === null ? null : await badgedIcon(base, count)
      await base?.close().catch(() => undefined)
      if (icon !== null && !gone) await tray.setIcon(icon)
      await icon?.close().catch(() => undefined)
    }
    draw().catch(() => undefined)
    return () => {
      gone = true
    }
  }, [busy, hidden, t])
}

/**
 * A click on a notification opens what it was about; and where the window is
 * - in front, behind another program, behind the tray - is kept from the
 * system's own word, which decides between a toast and a notification.
 */
function useNoticeClicks() {
  const kept = useQuery(queries.background()).data
  useEffect(() => {
    if (kept !== undefined) setMessageRules(kept)
  }, [kept])
  useEffect(() => {
    if (!inTauri()) return
    const stops: (() => void)[] = []
    let gone = false
    const keep = (unlisten: () => void) => {
      if (gone) unlisten()
      else stops.push(unlisten)
    }
    hearMessages()
      .then(keep)
      .catch(() => undefined)
    watchPresence()
      .then(keep)
      .catch(() => undefined)
    return () => {
      gone = true
      for (const stop of stops) stop()
    }
  }, [])
}
