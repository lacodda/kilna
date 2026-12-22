import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { focusManager } from '@tanstack/react-query'
import { emit } from '@tauri-apps/api/event'
import type { SystemMessage } from '@/lib/api/types'
import { hearMessages, inFront, notify, setMessageRules, tell, watchPresence } from '@/lib/outward'
import { mockBackend, type Backend } from '@/test/backend'
import { toastManager } from '@/lib/toast'

const opener = vi.hoisted(() => ({ openUrl: vi.fn(async () => undefined) }))
vi.mock('@tauri-apps/plugin-opener', () => opener)

let backend: Backend
beforeEach(() => {
  backend = mockBackend({})
})
afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
  setMessageRules({ quiet: null, messages: 0 })
})

/** What the system was given, the oldest first. */
const shown = () =>
  backend.argsOf('show_message').map(({ message }) => message as unknown as SystemMessage)

function looking(atTheWindow: boolean) {
  vi.spyOn(document, 'hasFocus').mockReturnValue(atTheWindow)
}

describe('saying it to a person who may not be looking', () => {
  it('is a toast with its way to go while the window is in front', () => {
    looking(true)
    const added = vi.spyOn(toastManager, 'add')
    const open = vi.fn()

    tell({ title: 'Finished: Tide', open: { label: 'Open', run: open } })

    expect(shown()).toEqual([])
    expect(added).toHaveBeenCalledWith(
      expect.objectContaining({ title: 'Finished: Tide', actionProps: expect.anything() }),
    )
  })

  it('is the system’s message while it is not, and each button does its own', async () => {
    looking(false)
    const stop = await hearMessages()
    const added = vi.spyOn(toastManager, 'add')
    const open = vi.fn()
    const notice = {
      title: '@ann on “Tide”',
      body: 'Love it',
      picture: 'C:/covers/tide.png',
      link: 'https://example.com/tide',
      waits: true,
      open: { label: 'Reply', run: open },
    }

    tell(notice)

    expect(added).not.toHaveBeenCalled()
    expect(shown()).toEqual([
      expect.objectContaining({
        title: '@ann on “Tide”',
        body: 'Love it',
        picture: 'C:/covers/tide.png',
        buttons: [
          { key: 'open', label: 'Reply' },
          { key: 'link', label: 'Open the page' },
          { key: 'later', label: 'In an hour' },
        ],
      }),
    ])
    const { id } = shown()[0]!
    const press = (pressed: number, button: string | null) =>
      emit('app:message-pressed', { id: pressed, button })

    await press(id + 1000, null)
    expect(open).not.toHaveBeenCalled()
    await press(id, null)
    expect(open).toHaveBeenCalledTimes(1)
    // Pressed once: the message is spent.
    await press(id, 'open')
    expect(open).toHaveBeenCalledTimes(1)

    tell(notice)
    await press(shown()[1]!.id, 'link')
    expect(opener.openUrl).toHaveBeenCalledWith('https://example.com/tide')
    expect(open).toHaveBeenCalledTimes(1)
    stop()
  })

  it('is said again an hour after it was put off, past the limit', async () => {
    looking(false)
    vi.useFakeTimers({ now: new Date(2027, 0, 15, 12, 0) })
    setMessageRules({ quiet: null, messages: 1 })
    const stop = await hearMessages()
    notify({ title: 'A comment', waits: true })
    await emit('app:message-pressed', { id: shown()[0]!.id, button: 'later' })

    vi.advanceTimersByTime(59 * 60_000)
    expect(shown()).toHaveLength(1)
    vi.advanceTimersByTime(2 * 60_000)
    expect(shown().map((one) => one.title)).toEqual(['A comment', 'A comment'])
    stop()
  })

  it('holds what comes in the quiet hours and says it together when they end', async () => {
    looking(false)
    vi.useFakeTimers({ now: new Date(2027, 0, 15, 23, 30) })
    setMessageRules({ quiet: { from: '23:00', to: '08:00' }, messages: 10 })
    const stop = await hearMessages()
    notify({ title: 'First' })
    notify({ title: 'Second' })
    // The answer to what the person did a moment ago is not held.
    notify({ title: 'Asked for', asked: true })
    expect(shown().map((one) => one.title)).toEqual(['Asked for'])

    vi.advanceTimersByTime(8 * 60 * 60_000)
    expect(shown()).toHaveLength(1)
    vi.advanceTimersByTime(31 * 60_000)
    expect(shown().slice(1)).toEqual([
      expect.objectContaining({ title: '2 messages were held', body: 'First\nSecond' }),
    ])
    stop()
  })

  it('holds what is over the hour’s limit until the hour has room', async () => {
    looking(false)
    vi.useFakeTimers({ now: new Date(2027, 0, 15, 12, 0) })
    const stop = await hearMessages()
    vi.advanceTimersByTime(2 * 60 * 60_000)
    setMessageRules({ quiet: null, messages: 2 })
    for (const title of ['One', 'Two', 'Three']) notify({ title })
    expect(shown().map((one) => one.title)).toEqual(['One', 'Two'])

    vi.advanceTimersByTime(61 * 60_000)
    expect(shown().map((one) => one.title)).toEqual(['One', 'Two', 'Three'])
    stop()
  })

  it('believes the system over the page about a window hidden behind the tray', async () => {
    // WebView2 keeps saying "focused" for a hidden window (v0.107 rehearsal).
    looking(true)
    const stop = await watchPresence()
    expect(inFront()).toBe(true)

    await emit('app:background', true)
    expect(inFront()).toBe(false)
    tell({ title: 'Finished: Tide' })
    expect(shown()).toHaveLength(1)

    await emit('app:background', false)
    stop()
    expect(inFront()).toBe(true)
  })

  it('knows of a window that was behind the tray before the page was there', async () => {
    looking(true)
    backend.answer('is_behind_tray', () => true)
    const stop = await watchPresence()
    expect(inFront()).toBe(false)
    stop()
  })

  it('tells what is looked at again on coming back, by the window and not the page', async () => {
    looking(true)
    const stop = await watchPresence()
    const back = vi.fn()
    const unsubscribe = focusManager.subscribe(back)

    await emit('tauri://blur')
    expect(focusManager.isFocused()).toBe(false)
    await emit('tauri://focus')
    expect(focusManager.isFocused()).toBe(true)
    expect(back).toHaveBeenLastCalledWith(true)

    unsubscribe()
    stop()
  })

  it('a warning in front is a warning toast', () => {
    looking(true)
    const added = vi.spyOn(toastManager, 'add')
    tell({ title: 'Over budget', body: 'this week', warn: true })
    expect(added).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'warning', title: 'Over budget', description: 'this week' }),
    )
  })
})
