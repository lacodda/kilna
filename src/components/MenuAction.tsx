import { isValidElement, type ReactElement, type ReactNode } from 'react'
import { ChevronRight, type LucideIcon } from 'lucide-react'
import { MenuItem, MenuSubTrigger, type MenuItemProps } from '@/components/ui/menu'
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

/** An item that opens a menu of its own (inside `MenuSub`), with its icon and
 *  the mark that says so. */
export function MenuBranch({ icon: Icon, children }: { icon: LucideIcon; children: ReactNode }) {
  return (
    <MenuSubTrigger>
      <Icon aria-hidden />
      {children}
      <ChevronRight aria-hidden className="ml-auto text-faint" />
    </MenuSubTrigger>
  )
}
