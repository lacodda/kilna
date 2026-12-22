import { focusManager } from '@tanstack/react-query'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import i18n from '@/i18n'
import { isBehindTray, showMessage } from '@/lib/api/shell'
import type { Background, SystemMessagePress } from '@/lib/api/types'
import { openExternal } from '@/lib/link'
import { say } from '@/lib/toast'

/**
 * Saying something to a person who may not be looking at the window (v0.107).
 *
 * In front, the window says it the way it says everything: a toast, with a
 * way to go and look. Not in front - hidden behind the tray, minimised, under
 * another program - a toast would come and go unseen, so the system says it
 * instead: a message with a picture and buttons, which a click brings back to
 * the window and onto what it was about (v1.15, ADR 0172). The backend shows
 * the window on that click; what to do is kept here, by the message's id.
 *
 * Only what was *news* goes out: a task that ended, a release found unready
 * the day before its slot, a week that went over its budget - each written
 * into the history once, and said once.
 */
export interface Notice {
  /** The line itself: the toast's title, the notification's heading. */
  title: string
  /** More about it, under the line. */
  body?: string
  /** A warning rather than news. */
  warn?: boolean
  /** Where to go and look, with the toast's word for going there. */
  open?: { label: string; run: () => void }
  /** The file of a picture of what it is about, for the system's message. */
  picture?: string | null
  /** A page out there, for the browser. */
  link?: string | null
  /** Something to be done, not only known: the message offers to say it again
   *  in an hour. */
  waits?: boolean
  /** The answer to what the person did just now: said whatever the hour. */
  asked?: boolean
}

/**
 * Where the window is, as the system says it.
 *
 * Not as the page believes it: a window hidden behind the tray still answers
 * `document.hasFocus()` with true and `visibilityState` with visible in
 * WebView2 - found by the v0.107 rehearsal, where every ending was toasted
 * into a window nobody could see. So the window's own focus events and the
 * backend's word on hiding it (`app:background`) are kept here once the shell
 * watches them; the page's answer stands in only where nothing watches - a
 * browser tab, a test.
 */
const presence = { watched: false, focused: false, hidden: false }

/** Start keeping where the window is. Once, at the shell. */
export async function watchPresence(): Promise<() => void> {
  const window = getCurrentWindow()
  presence.focused = await window.isFocused().catch(() => document.hasFocus())
  presence.watched = true
  const focus = await window.onFocusChanged(({ payload }) => {
    presence.focused = payload
    // What is looked at again when the window comes back - a work's folder,
    // written into by other programs - hears it here too (v0.180): the page's
    // own focus event does not always come when another program took the
    // screen.
    focusManager.setFocused(payload)
  })
  const background = await listen<boolean>('app:background', ({ payload }) => {
    presence.hidden = payload
  })
  // Started with the system, the window went behind the tray before there was
  // a page to hear of it (v1.15).
  if (await isBehindTray().catch(() => false)) presence.hidden = true
  return () => {
    focus()
    background()
    presence.watched = false
    presence.hidden = false
  }
}

/** Whether the person is looking at the window right now. */
export function inFront(): boolean {
  if (presence.hidden) return false
  if (presence.watched) return presence.focused
  return document.visibilityState === 'visible' && document.hasFocus()
}

/** What a press on each message does, by the message's id. */
const said = new Map<number, Notice>()
let lastId = 0

const HOUR = 60 * 60 * 1000

/** When the system may be given a message, as Settings say. */
type Rules = Pick<Background, 'quiet' | 'messages'>
let rules: Rules = { quiet: null, messages: 0 }

export function setMessageRules(next: Rules): void {
  rules = next
}

/** When each message of the last hour was given. */
let given: number[] = []
/** What the hour or the limit held back. */
let held: Notice[] = []
/** What the person put off, and until when. */
let putOff: { notice: Notice; until: number }[] = []

/** Whether `now` falls into the quiet hours, over midnight or not. */
function isQuiet(now: Date): boolean {
  if (rules.quiet === null) return false
  const { from, to } = rules.quiet
  const time = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`
  return from <= to ? from <= time && time < to : time >= from || time < to
}

function isOverLimit(now: Date): boolean {
  // One from the future was given before the clock was set back.
  given = given.filter((at) => at <= now.getTime() && now.getTime() - at < HOUR)
  return rules.messages > 0 && given.length >= rules.messages
}

/** Hand it to the system now. */
function give(notice: Notice): void {
  lastId += 1
  const id = lastId
  said.set(id, notice)
  const buttons = [
    ...(notice.open === undefined ? [] : [{ key: 'open', label: notice.open.label }]),
    ...(notice.link == null ? [] : [{ key: 'link', label: i18n.t('outside.link') }]),
    ...(notice.waits === true ? [{ key: 'later', label: i18n.t('outside.later') }] : []),
  ]
  showMessage({
    id,
    title: notice.title,
    body: notice.body,
    picture: notice.picture ?? undefined,
    buttons,
  }).catch(() => {
    // No messages here - a browser tab, a system without them. The bell holds
    // what mattered; the toast would not have been seen either.
    said.delete(id)
  })
}

/**
 * Say it through the system, whatever the window is doing - unless the hours
 * are quiet or the hour has had enough: then it is held, and said with the
 * rest when it may be.
 */
export function notify(notice: Notice): void {
  const now = new Date()
  if (notice.asked === true) give(notice)
  else if (isQuiet(now) || isOverLimit(now)) held.push(notice)
  else {
    given.push(now.getTime())
    give(notice)
  }
}

/** Say what was held or put off, once it may be said. */
function sayHeld(): void {
  const now = new Date()
  if (isQuiet(now)) return
  const due = putOff.filter(({ until }) => until <= now.getTime())
  putOff = putOff.filter(({ until }) => until > now.getTime())
  // Asked for again by the person, so past the limit.
  for (const { notice } of due) tell(notice)

  if (held.length === 0 || isOverLimit(now)) return
  const waiting = held
  held = []
  const [first] = waiting
  if (waiting.length === 1 && first !== undefined) tell(first)
  else
    tell({
      title: i18n.t('outside.held', { count: waiting.length }),
      body: waiting.map((one) => one.title).join('\n'),
    })
}

/** Say it inside the window when it is in front, outside it when not. */
export function tell(notice: Notice): void {
  if (!inFront()) {
    notify(notice)
    return
  }
  if (notice.open !== undefined) {
    say.withAction(notice.title, notice.open.label, notice.open.run)
  } else if (notice.warn === true) {
    say.warn(notice.title, notice.body)
  } else {
    say.info(notice.title)
  }
}

/**
 * Hear the presses on the messages this window gave, and say what was held
 * when its time comes. Once, at the shell; the returned function stops.
 */
export async function hearMessages(): Promise<() => void> {
  const timer = setInterval(sayHeld, 60_000)
  const pressed = await listen<SystemMessagePress>('app:message-pressed', ({ payload }) => {
    const notice = said.get(payload.id)
    if (notice === undefined) return
    said.delete(payload.id)
    if (payload.button === 'later') putOff.push({ notice, until: Date.now() + HOUR })
    else if (payload.button === 'link') void openExternal(notice.link ?? '')
    else notice.open?.run()
  })
  return () => {
    clearInterval(timer)
    pressed()
  }
}
