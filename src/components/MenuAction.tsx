import { isValidElement, type ReactElement } from 'react'
import type { LucideIcon } from 'lucide-react'
import { MenuItem, type MenuItemProps } from '@/components/ui/menu'
import { toned, type MenuTone } from '@/lib/menuTone'

interface Props extends Omit<MenuItemProps, 'tone' | 'className'> {
  /** A glyph, or a picture of the thing itself - a work's cover, a tick. */
  icon: LucideIcon | ReactElement
  tone?: MenuTone
  className?: string
}

/**
 * An item of a menu, with its icon (v1.0). The only way kilna draws one: the
 * icon is required, so a menu cannot be written with an item that has none,
 * and `source.test.ts` holds every screen to this component.
 */
export function MenuAction({ icon, tone, className, children, ...props }: Props) {
  const Icon = isValidElement(icon) ? null : (icon as LucideIcon)
  return (
    <MenuItem {...toned(tone, className)} {...props}>
      {Icon === null ? (icon as ReactElement) : <Icon aria-hidden />}
      {children}
    </MenuItem>
  )
}
