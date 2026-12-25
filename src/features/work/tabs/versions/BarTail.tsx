import { useLayoutEffect, useRef, useState, type RefObject } from 'react'
import { useTranslation } from 'react-i18next'
import { Ellipsis, type LucideIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Menu, MenuPopup, MenuTrigger } from '@/components/ui/menu'
import { MenuAction } from '@/components/MenuAction'

/** What can be done with the whole text, at the end of its bar. */
export interface BarItem {
  key: string
  icon: LucideIcon
  label: string
  /** Something it turned on and turns off. */
  active?: boolean
  disabled?: boolean
  onPress: () => void
}

/** How a bar is drawn: all of it; without its tail; or one mark for each
 *  group of it. The first that fits in one row is taken. */
export type Room = 'wide' | 'narrow' | 'tight'
const ROOMS: readonly Room[] = ['wide', 'narrow', 'tight']
/** What the name of a version keeps of the bar, in pixels: enough to tell one
 *  from another. */
const NAME = 140

/** The width a bar needs in one row, its name - the first in it - at its least. */
function needOf(bar: HTMLElement): number {
  const { columnGap, paddingLeft, paddingRight } = getComputedStyle(bar)
  const [, ...rest] = [...bar.children] as HTMLElement[]
  const gaps = rest.length * (parseFloat(columnGap) || 0)
  const pads = (parseFloat(paddingLeft) || 0) + (parseFloat(paddingRight) || 0)
  // The mark between two groups has margins of its own, two pixels a side.
  return rest.reduce((sum, one) => sum + one.offsetWidth, NAME + gaps + pads) + rest.length
}

/**
 * How much of `bar` there is room for, by measure (v1.38): how wide it is
 * depends on what a text has, five checks or none, and a width written down
 * was wrong for one or the other. `content` names what is in it; when that
 * changes, it is measured again from the widest.
 */
export function useBarRoom(bar: RefObject<HTMLElement | null>, content: string): Room {
  const [room, setRoom] = useState<Room>('wide')
  const known = useRef<{ content: string; needs: Partial<Record<Room, number>> }>({
    content,
    needs: {},
  })
  useLayoutEffect(() => {
    const box = bar.current
    if (box === null) return
    const fit = () => {
      if (known.current.content !== content) known.current = { content, needs: {} }
      const { needs } = known.current
      needs[room] = needOf(box)
      const width = box.clientWidth
      // Nothing is laid out to measure.
      if (width === 0) return
      setRoom(ROOMS.find((one) => (needs[one] ?? 0) <= width) ?? 'tight')
    }
    fit()
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(fit)
    observer.observe(box)
    return () => observer.disconnect()
  }, [bar, content, room])
  return room
}

/** A pane narrower than this has no room for notes beside its text. */
const MARGIN = 640

export function useNoMargin(pane: RefObject<HTMLElement | null>): boolean {
  const [none, setNone] = useState(false)
  useLayoutEffect(() => {
    const box = pane.current
    if (box === null || typeof ResizeObserver === 'undefined') return
    const measure = () => setNone(box.clientWidth > 0 && box.clientWidth < MARGIN)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    return () => observer.disconnect()
  }, [pane])
  return none
}

/**
 * The end of a version's bar: an icon each while there is room, and a menu
 * where there is not (v1.38). Beside a review the pane is half as wide, and the
 * bar used to wrap into a second and a third row, over the first lines of the
 * text.
 *
 * What is on stays in the bar at any width: a voice that is reading has to be
 * one press from silence.
 */
export function BarTail({ items, folded }: { items: readonly BarItem[]; folded: boolean }) {
  const { t } = useTranslation()
  const inBar = folded ? items.filter((item) => item.active === true) : items
  const inMenu = folded ? items.filter((item) => item.active !== true) : []
  return (
    <>
      {inBar.map(({ key, icon: Icon, label, active, disabled, onPress }) => (
        <Button
          key={key}
          variant={active === true ? 'soft' : 'icon'}
          size="icon-sm"
          aria-pressed={active}
          title={label}
          aria-label={label}
          disabled={disabled}
          onClick={onPress}
        >
          <Icon aria-hidden />
        </Button>
      ))}
      {inMenu.length > 0 && (
        <Menu>
          <MenuTrigger
            render={
              <Button
                variant="icon"
                size="icon-sm"
                title={t('versions.more')}
                aria-label={t('versions.more')}
              />
            }
          >
            <Ellipsis aria-hidden />
          </MenuTrigger>
          <MenuPopup align="end">
            {inMenu.map(({ key, icon, label, disabled, onPress }) => (
              <MenuAction key={key} icon={icon} disabled={disabled} onClick={onPress}>
                {label}
              </MenuAction>
            ))}
          </MenuPopup>
        </Menu>
      )}
    </>
  )
}
