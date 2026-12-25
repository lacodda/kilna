import { useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { useTranslation } from 'react-i18next'
import { ListPlus, MessageSquare, Volume2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import type { LineBox } from '@/features/work/tabs/versions/lineBoxes'
import type { PickedLines } from '@/features/work/tabs/versions/pickedLines'

const GAP = 6

interface Props {
  picked: PickedLines
  boxes: readonly LineBox[]
  /** The column the text is drawn in, which this is placed in. */
  column: RefObject<HTMLElement | null>
  /** The box that column scrolls in. */
  scroller: RefObject<HTMLElement | null>
  /** Write a note at the lines. Absent where notes are not kept, and while the
   *  text is being written: its lines are not the version's yet. */
  onNote?: () => void
  onRegister: () => void
  /** Read the text aloud from the first of them. Absent where nothing can. */
  onRead?: () => void
  /** What else the craft does with selected lines. */
  children?: ReactNode
}

/**
 * What can be done with the lines selected in a text, beside them (v1.38): a
 * note in the margin, the canon, the register of repeats.
 *
 * They were named buttons of the version's bar, there with nothing selected and
 * answering "select the lines first". Under the last line of the selection, or
 * over the first where the window ends; it never takes the focus, so the
 * selection stands while it is pressed.
 */
export function LinesBar({
  picked,
  boxes,
  column,
  scroller,
  onNote,
  onRegister,
  onRead,
  children,
}: Props) {
  const { t } = useTranslation()
  const bar = useRef<HTMLDivElement>(null)
  const last = boxes[picked.to]
  const first = boxes[picked.from]
  const under = last === undefined ? 0 : last.top + last.height + GAP
  const [top, setTop] = useState(under)

  useLayoutEffect(() => {
    const box = bar.current
    const text = column.current
    const seen = scroller.current
    if (box === null || text === null || seen === null) return
    const height = box.offsetHeight
    const floor = seen.getBoundingClientRect().bottom - text.getBoundingClientRect().top
    const over = (first?.top ?? 0) - height - GAP
    setTop(under + height > floor && over > 0 ? over : under)
  }, [column, scroller, first, under])

  return (
    <div
      ref={bar}
      data-lines-bar=""
      role="toolbar"
      aria-label={t('versions.picked')}
      style={{ top }}
      className="unselectable absolute left-5.5 z-20 flex items-center gap-0.5 rounded-lg border border-line-2 bg-raise p-1 shadow-raise"
      onMouseDown={(event) => event.preventDefault()}
    >
      {onNote !== undefined && (
        <Button variant="soft" size="sm" title={t('margin.addHint')} onClick={onNote}>
          <MessageSquare aria-hidden />
          {t('margin.add')}
          <span aria-hidden className="font-mono text-faint">
            N
          </span>
        </Button>
      )}
      {children}
      <Button variant="icon" size="sm" title={t('register.toRegisterHint')} onClick={onRegister}>
        <ListPlus aria-hidden />
        {t('register.toRegister')}
      </Button>
      {onRead !== undefined && (
        <Button
          variant="icon"
          size="icon-sm"
          title={t('speech.fromHere')}
          aria-label={t('speech.fromHere')}
          onClick={onRead}
        >
          <Volume2 aria-hidden />
        </Button>
      )}
    </div>
  )
}
