import { cn } from '@/lib/utils'

/**
 * What sets an item of a menu apart (v1.0). `main` is for the choice that
 * makes this one THE one - the cover, the finished file, the main version -
 * and `danger` for what takes something away. Everything else says nothing:
 * a menu where each item has a colour has none.
 */
export type MenuTone = 'main' | 'danger'

/** The design system's item props for a tone. It has a danger of its own; the
 *  main one is drawn here, in the ink of something said. */
export function toned(tone: MenuTone | undefined, className?: string) {
  return {
    tone: tone === 'danger' ? ('danger' as const) : ('default' as const),
    className: cn(
      tone === 'main' && 'text-info data-[highlighted]:bg-info-soft data-[highlighted]:text-info',
      className,
    ),
  }
}
