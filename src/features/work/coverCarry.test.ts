// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { PointerEvent as ReactPointerEvent } from 'react'
import { carryJustEnded, COVER_DROP, pressPicture } from '@/features/work/coverCarry'

/*
 * A picture carried onto the cover (v0.189): a press that moves is a carry,
 * one that does not is a click; let go on the cover of the same work, the
 * picture is worn; anywhere else, or on Escape, it is put down unused.
 */

let cover: HTMLElement
let elsewhere: HTMLElement
let under: HTMLElement

beforeEach(() => {
  cover = document.createElement('div')
  cover.setAttribute(COVER_DROP, 'w-1')
  elsewhere = document.createElement('div')
  document.body.append(cover, elsewhere)
  under = elsewhere
  // jsdom lays nothing out: what lies under the pointer is the test's word.
  document.elementFromPoint = () => under
})

afterEach(() => {
  document.body.replaceChildren()
})

function press(wear: () => void, { button = 0, pointerType = 'mouse' } = {}) {
  const event = {
    button,
    pointerType,
    clientX: 10,
    clientY: 10,
    preventDefault: vi.fn(),
  } as unknown as ReactPointerEvent
  pressPicture(event, { workId: 'w-1', name: 'still.png', path: 'D:/still.png', wear })
  return event
}

const pointer = (type: string, x: number, y = 10) =>
  window.dispatchEvent(new MouseEvent(type, { clientX: x, clientY: y }))

describe('a picture carried onto the cover', () => {
  it('is worn when it is let go on the cover of its work', async () => {
    const wear = vi.fn()
    press(wear)
    pointer('pointermove', 40)
    under = cover
    pointer('pointermove', 80)
    pointer('pointerup', 80)
    expect(wear).toHaveBeenCalledOnce()
    // The click the press ends in opens nothing; the next click opens.
    expect(carryJustEnded()).toBe(true)
    await new Promise((settle) => setTimeout(settle, 0))
    expect(carryJustEnded()).toBe(false)
  })

  it('is a click, not a carry, when the pointer hardly moves', () => {
    const wear = vi.fn()
    press(wear)
    under = cover
    pointer('pointermove', 13)
    pointer('pointerup', 13)
    expect(wear).not.toHaveBeenCalled()
    expect(carryJustEnded()).toBe(false)
  })

  it('is put down unused anywhere else, or on Escape', () => {
    const wear = vi.fn()
    press(wear)
    pointer('pointermove', 60)
    pointer('pointerup', 60)
    expect(wear).not.toHaveBeenCalled()

    press(wear)
    pointer('pointermove', 60)
    under = cover
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    pointer('pointerup', 60)
    expect(wear).not.toHaveBeenCalled()
  })

  it('is not the cover of another work', () => {
    const wear = vi.fn()
    cover.setAttribute(COVER_DROP, 'w-2')
    press(wear)
    under = cover
    pointer('pointermove', 60)
    pointer('pointerup', 60)
    expect(wear).not.toHaveBeenCalled()
  })

  it('starts only from the main button of a mouse or a pen', () => {
    const wear = vi.fn()
    expect(press(wear, { button: 2 }).preventDefault).not.toHaveBeenCalled()
    expect(press(wear, { pointerType: 'touch' }).preventDefault).not.toHaveBeenCalled()
    under = cover
    pointer('pointermove', 60)
    pointer('pointerup', 60)
    expect(wear).not.toHaveBeenCalled()
  })
})
