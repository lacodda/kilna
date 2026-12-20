import { useState, type ReactElement, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { Check, ListVideo, Plus } from 'lucide-react'
import type { PlaylistView } from '@/lib/api/types'
import { byTopic, holdsAll } from '@/lib/playlists'
import { queries } from '@/lib/query/queries'
import {
  Menu,
  MenuCheckboxIndicator,
  MenuCheckboxItem,
  MenuGroup,
  MenuGroupLabel,
  MenuItem,
  MenuPopup,
  MenuSeparator,
  MenuTrigger,
} from '@/components/ui/menu'
import { NewPlaylistDialog } from './NewPlaylistDialog'
import { usePlaylistGestures } from './usePlaylistGestures'

interface Props {
  /** The releases it puts in playlists and takes out: one, or the ticked. */
  releaseIds: readonly string[]
  /** The button that opens it, with its name. */
  trigger: ReactElement
  children: ReactNode
}

/**
 * The space's playlists to tick for a release, or for several at once
 * (v0.252): under their topics, with how much each holds, and the way to a
 * new one. Ticked stands for all of them being in it.
 *
 * Every tick is kept as it is made, and the list stays open: a release goes
 * in two or three.
 */
export function PlaylistMenu({ releaseIds, trigger, children }: Props) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const playlists = useQuery(queries.playlists())
  const { add, remove } = usePlaylistGestures()
  const [making, setMaking] = useState(false)
  const kept = (playlists.data ?? []).filter((one) => !one.aside)

  const toggle = (playlist: Pick<PlaylistView, 'id' | 'title'>, put: boolean) => {
    const asked = { playlist, releaseIds: [...releaseIds] }
    if (put) add.mutate(asked)
    else remove.mutate(asked)
  }

  return (
    <>
      <Menu>
        <MenuTrigger render={trigger}>{children}</MenuTrigger>
        <MenuPopup align="start">
          {byTopic(kept).map((group) => (
            <MenuGroup key={group.topic ?? ''}>
              {group.topic !== null && <MenuGroupLabel>{group.topic}</MenuGroupLabel>}
              {group.playlists.map((playlist) => (
                <MenuCheckboxItem
                  key={playlist.id}
                  checked={holdsAll(playlist, releaseIds)}
                  onCheckedChange={(next) => toggle(playlist, next)}
                >
                  <span className="w-3.5 shrink-0">
                    <MenuCheckboxIndicator>
                      <Check aria-hidden className="size-3.5" />
                    </MenuCheckboxIndicator>
                  </span>
                  <span className="min-w-0 flex-1 truncate">{playlist.title}</span>
                  <span className="font-mono text-xs text-faint tabular-nums">
                    {playlist.items.length}
                  </span>
                </MenuCheckboxItem>
              ))}
            </MenuGroup>
          ))}
          {kept.length > 0 && <MenuSeparator />}
          <MenuItem onClick={() => setMaking(true)}>
            <Plus aria-hidden className="size-3.5" />
            {t('playlists.newEllipsis')}
          </MenuItem>
          <MenuItem onClick={() => void navigate('/playlists')}>
            <ListVideo aria-hidden className="size-3.5" />
            {t('playlists.all')}
          </MenuItem>
        </MenuPopup>
      </Menu>
      <NewPlaylistDialog
        open={making}
        onOpenChange={setMaking}
        onMade={(playlist) => toggle(playlist, true)}
      />
    </>
  )
}
