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

/** Narrower than this the bar has no room for all of it. */
const ROOM = 880

/** Whether the bar of `ref` is too narrow for its tail. Wide where nothing is
 *  laid out to measure. */
export function useNarrowBar(ref: RefObject<HTMLElement | null>): boolean {
  const [narrow, setNarrow] = useState(false)
  useLayoutEffect(() => {
    const bar = ref.current
    if (bar === null || typeof ResizeObserver === 'undefined') return
    const measure = () => setNarrow(bar.clientWidth > 0 && bar.clientWidth < ROOM)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(bar)
    return () => observer.disconnect()
  }, [ref])
  return narrow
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
