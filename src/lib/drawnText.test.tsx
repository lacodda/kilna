import { useRef } from 'react'
import { describe, expect, it } from 'vitest'
import { createEvent, fireEvent, render } from '@testing-library/react'
import { MarkedText } from '@/components/ui/marked-text'
import { selectedSlice, useDrawnText } from '@/lib/drawnText'

/*
 * v0.265, the owner's paste: what a selection in a version's text puts on the
 * clipboard is the version's own characters, whatever the drag strayed over.
 */

const TEXT = '[Intro: soft piano,\na slow breath]\n\n[Verse 1]\nThe long road home'

function Column({ text, head }: { text: string; head?: string }) {
  const box = useRef<HTMLDivElement>(null)
  useDrawnText(box, text)
  return (
    <aside>
      {head !== undefined && <div data-head>{head}</div>}
      <div ref={box} data-box>
        <MarkedText text={text} />
      </div>
    </aside>
  )
}

const row = (root: Element, line: number) => root.querySelector(`[data-line="${line}"]`)!

function rangeOf(start: [Node, number], end: [Node, number]): Range {
  const range = document.createRange()
  range.setStart(...start)
  range.setEnd(...end)
  return range
}

/** The clipboard a copy of `range` would fill, or null when the page's own copy stands. */
function copied(range: Range, target: Element): string | null {
  const selection = document.getSelection()!
  selection.removeAllRanges()
  selection.addRange(range)
  let data: string | null = null
  const event = createEvent.copy(target, {
    clipboardData: { setData: (_: string, value: string) => (data = value) },
  })
  fireEvent(target, event)
  return event.defaultPrevented ? data : null
}

describe('a copy out of a drawn text', () => {
  it('takes the characters between the two ends, line breaks and all', () => {
    const { container } = render(<Column text={TEXT} />)
    const box = container.querySelector('[data-box]')!
    const range = rangeOf([row(box, 0).firstChild!, 0], [row(box, 1).firstChild!, 14])
    expect(selectedSlice(box, TEXT, range)).toBe('[Intro: soft piano,\na slow breath]')
  })

  it('leaves out what a blank line and the last line are drawn with', () => {
    const { container } = render(<Column text={TEXT} />)
    const box = container.querySelector('[data-box]')!
    // From the end of the second line, over the blank one, to the very end.
    const range = document.createRange()
    range.selectNodeContents(box)
    range.setStart(row(box, 1).firstChild!, 14)
    expect(selectedSlice(box, TEXT, range)).toBe('\n\n[Verse 1]\nThe long road home')
  })

  it('holds a drag that began in the text to the text', () => {
    const { container } = render(<Column text={TEXT} head="another version · 5 lines added" />)
    const box = container.querySelector('[data-box]')!
    const head = container.querySelector('[data-head]')!
    // Upwards out of the block, into the head of the column.
    const range = rangeOf([head.firstChild!, 3], [row(box, 1).firstChild!, 14])
    document.getSelection()!.removeAllRanges()
    expect(selectedSlice(box, TEXT, range)).toBe('[Intro: soft piano,\na slow breath]')
  })

  it('puts that on the clipboard, in place of what the page would', () => {
    const { container } = render(<Column text={TEXT} head="another version" />)
    const box = container.querySelector('[data-box]')!
    const head = container.querySelector('[data-head]')!
    const selection = document.getSelection()!
    // Begun at the end of the block and dragged up into the head.
    selection.removeAllRanges()
    selection.setBaseAndExtent(row(box, 1).firstChild!, 14, head.firstChild!, 3)
    let data: string | null = null
    const event = createEvent.copy(head, {
      clipboardData: { setData: (_: string, value: string) => (data = value) },
    })
    fireEvent(head, event)
    expect(event.defaultPrevented).toBe(true)
    expect(data).toBe('[Intro: soft piano,\na slow breath]')
  })

  it('leaves a selection begun anywhere else to the page', () => {
    const { container } = render(<Column text={TEXT} head="another version" />)
    const head = container.querySelector('[data-head]')!
    expect(copied(rangeOf([head.firstChild!, 0], [head.firstChild!, 7]), head)).toBeNull()
  })

  it('leaves a field its own copy', () => {
    const { container } = render(
      <>
        <Column text={TEXT} />
        <textarea defaultValue="typed" />
      </>,
    )
    const box = container.querySelector('[data-box]')!
    const field = container.querySelector('textarea')!
    expect(
      copied(rangeOf([row(box, 0).firstChild!, 0], [row(box, 0).firstChild!, 6]), field),
    ).toBeNull()
  })
})
