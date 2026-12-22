import { Copy, ExternalLink, FolderOpen } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { copiesAsPicture, copyPicture } from '@/lib/copyPicture'
import { opensInSystem } from '@/lib/fileList'
import { openOutside, reveal } from '@/lib/openFile'
import type { Shown } from '@/lib/shown'
import type { RowAction } from '@/components/RowMenu'

/**
 * What the right button offers on a picture wherever it is drawn (v0.247):
 * the three things that change nothing - copied, shown where it lies, opened
 * in its program. A place adds its own after them.
 */
export function useFileMenu(): (entry: Shown) => RowAction[] {
  const { t } = useTranslation()
  return (entry) => [
    ...(copiesAsPicture(entry)
      ? [
          {
            key: 'copy',
            icon: Copy,
            label: t('picture.copy'),
            onSelect: () => void copyPicture(entry),
          },
        ]
      : []),
    {
      key: 'reveal',
      icon: FolderOpen,
      label: t('folder.reveal'),
      onSelect: () => reveal(entry.path),
    },
    ...(opensInSystem(entry)
      ? [
          {
            key: 'outside',
            icon: ExternalLink,
            label: t('viewer.openOutside'),
            onSelect: () => openOutside(entry.path),
          },
        ]
      : []),
  ]
}
