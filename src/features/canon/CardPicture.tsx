import { useTranslation } from 'react-i18next'
import { fileSrc } from '@/lib/api/assets'
import type { Asset } from '@/lib/api/types'
import { RowMenu } from '@/components/RowMenu'
import { Tile, TileAction } from '@/components/ui/tile-button'
import { cn } from '@/lib/utils'

/** The roles a picture of a card can have; the backend holds the same six. */
const PICTURE_ROLES = ['portrait', 'reference', 'outfit', 'mood', 'still', 'mark', 'brand'] as const

/**
 * One picture of a card or of one of its facts, with its role and what can be
 * done to it: given another role, or taken off.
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
  const role = t(`canon.role.${picture.kind}`, { defaultValue: picture.kind })
  return (
    <Tile
      render={<figure />}
      className={cn(
        'shrink-0 overflow-hidden ring-in bg-soft',
        small ? 'size-12 rounded-md' : 'aspect-square rounded-lg',
        chosen && 'outline-2 outline-accent',
      )}
      title={small ? `${role} · ${picture.original_name ?? ''}` : undefined}
    >
      <img
        src={fileSrc(picture.path)}
        alt={picture.original_name ?? ''}
        className="size-full object-cover"
        draggable={false}
      />
      {!small && (
        <figcaption className="absolute inset-x-0 bottom-0 bg-bg/75 px-1 font-mono text-2xs text-text">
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
        actions={[
          ...(onChoose !== undefined && !chosen
            ? [{ key: 'choose', label: t('canon.kitUse'), onSelect: onChoose }]
            : []),
          ...PICTURE_ROLES.filter((one) => one !== picture.kind).map((one) => ({
            key: one,
            label: t('canon.makeRole', { role: t(`canon.role.${one}`) }),
            onSelect: () => onRole(one),
          })),
          { key: 'remove', label: t('canon.removePicture'), danger: true, onSelect: onRemove },
        ]}
      />
    </Tile>
  )
}
