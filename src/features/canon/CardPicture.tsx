import { Image as ImageIcon, Star, Trash2 } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import type { Asset } from '@/lib/api/types'
import { shownAsset } from '@/lib/shown'
import { Picture } from '@/components/Pictures'
import { RowMenu, type RowAction } from '@/components/RowMenu'
import { Tile, TileAction } from '@/components/ui/tile-button'
import { cn } from '@/lib/utils'

/** The roles a picture of a card can have; the backend holds the same six. */
const PICTURE_ROLES = ['portrait', 'reference', 'outfit', 'mood', 'still', 'mark', 'brand'] as const

/**
 * One picture of a card or of one of its facts, with its role and what can be
 * done to it: given another role, or taken off. Pressed, it opens large among
 * the pictures it stands with - the `Pictures` around it (v0.247).
 */
export function CardPicture({
  picture,
  onRole,
  onRemove,
  small = false,
  chosen = false,
  onChoose,
}: {
  picture: Asset
  onRole: (role: string) => void
  onRemove: () => void
  /** Drawn beside a fact rather than in the card's gallery. */
  small?: boolean
  /** The one in use among a kit's pictures (v0.147). */
  chosen?: boolean
  /** Make it the one in use. */
  onChoose?: () => void
}) {
  const { t } = useTranslation()
  const entry = shownAsset(picture)
  const role = t(`canon.role.${picture.kind}`, { defaultValue: picture.kind })
  // The same from the corner and from the right button.
  const actions: RowAction[] = [
    ...(onChoose !== undefined && !chosen
      ? [
          {
            key: 'choose',
            icon: Star,
            tone: 'main' as const,
            label: t('canon.kitUse'),
            onSelect: onChoose,
          },
        ]
      : []),
    ...PICTURE_ROLES.filter((one) => one !== picture.kind).map((one) => ({
      key: one,
      icon: ImageIcon,
      label: t('canon.makeRole', { role: t(`canon.role.${one}`) }),
      onSelect: () => onRole(one),
    })),
    {
      key: 'remove',
      icon: Trash2,
      label: t('canon.removePicture'),
      tone: 'danger' as const,
      onSelect: onRemove,
    },
  ]
  return (
    <Tile render={<figure />} className={cn('shrink-0', small ? 'size-12' : 'aspect-square')}>
      <Picture
        across={small ? 48 : 192}
        of={entry}
        selected={chosen}
        actions={actions}
        title={`${role} · ${entry.name}`}
        className={cn('size-full', !small && 'rounded-lg')}
      />
      {!small && (
        // Inside the tile's border and its corners, and no target of its own:
        // a press on the words is a press on the picture.
        <figcaption className="pointer-events-none absolute inset-x-px bottom-px rounded-b-lg bg-bg/75 px-1 font-mono text-2xs text-text">
          {role}
        </figcaption>
      )}
      <RowMenu
        label={t('canon.pictureActions')}
        trigger={
          <TileAction
            label={t('canon.pictureActions')}
            // A fact's picture is 48px: the corner closer in.
            className={small ? 'top-0.5 end-0.5 size-5' : undefined}
          />
        }
        actions={actions}
      />
    </Tile>
  )
}
