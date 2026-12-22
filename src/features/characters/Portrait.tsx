import { thumbSrc } from '@/lib/api/assets'
import type { Character } from '@/lib/api/types'
import { initialOf } from '@/lib/canon'
import { cn } from '@/lib/utils'
import { avatarTone } from '@/features/canon/CardAvatar'

/**
 * A character's face, four by five: the newest portrait, or the first letter
 * of the name on the tone that name always has.
 */
export function Portrait({
  one,
  across,
  className,
}: {
  one: Character
  /** How wide it is drawn at most, in pixels: the size the file is read at. */
  across: number
  className?: string
}) {
  const { portrait, title } = one.card
  if (portrait !== null) {
    return (
      <img
        src={thumbSrc(portrait, across)}
        alt=""
        draggable={false}
        className={cn('aspect-4/5 object-cover object-top', className)}
      />
    )
  }
  return (
    <span
      aria-hidden
      className={cn(
        'grid aspect-4/5 place-items-center font-bold',
        avatarTone(title ?? ''),
        className,
      )}
    >
      {initialOf(title)}
    </span>
  )
}
