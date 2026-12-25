import { useLayoutEffect, useState, type RefObject } from 'react'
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

/** How much a pane has room for: all of its bar; the bar without its tail;
 *  or, with another text beside it on a small window, one mark for each group
 *  of it, and nothing in the text's margin. */
export type Room = 'wide' | 'narrow' | 'tight'
const NARROW = 880
const TIGHT = 560

/** The room of the pane `ref`. Wide where nothing is laid out to measure. */
export function useRoom(ref: RefObject<HTMLElement | null>): Room {
  const [room, setRoom] = useState<Room>('wide')
  useLayoutEffect(() => {
    const bar = ref.current
    if (bar === null || typeof ResizeObserver === 'undefined') return
    const measure = () => {
      const width = bar.clientWidth
      setRoom(width === 0 || width >= NARROW ? 'wide' : width >= TIGHT ? 'narrow' : 'tight')
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(bar)
    return () => observer.disconnect()
  }, [ref])
  return room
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
