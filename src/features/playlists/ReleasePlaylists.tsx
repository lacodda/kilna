import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { Check, ListVideo, Plus } from 'lucide-react'
import type { PlaylistView } from '@/lib/api/types'
import { byTopic, holding } from '@/lib/playlists'
import { queries } from '@/lib/query/queries'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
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

/**
 * The playlists a release goes in, where its other fields are written (v0.251,
 * ADR 0146): a chip for each, and the list of the space's to tick.
 *
 * Every tick is kept as it is made. The field is not text of the release, and
 * a name mistyped into a box was a playlist nobody had.
 */
export function ReleasePlaylists({
  releaseId,
  label,
  id,
}: {
  releaseId: string
  label: string
  /** On the button that opens the list, for the release's checklist to take
   *  a person to it. */
  id: string
}) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const playlists = useQuery(queries.playlists())
  const { add, remove } = usePlaylistGestures()
  const [making, setMaking] = useState(false)
  if (playlists.data === undefined) return null

  const kept = playlists.data.filter((one) => !one.aside)
  const standing = holding(playlists.data, releaseId)
  const isIn = (playlist: PlaylistView) => standing.some((one) => one.id === playlist.id)
  const toggle = (playlist: PlaylistView, put: boolean) => {
    if (put) add.mutate({ playlist, releaseIds: [releaseId] })
    else remove.mutate({ playlist, releaseId })
  }

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {/* First, so the list stays where it was opened as the chips come and go. */}
      <Menu>
        <MenuTrigger
          render={<Button id={id} size="xs" aria-label={t('playlists.choose', { label })} />}
        >
          <Plus aria-hidden />
          {t('playlists.one')}
        </MenuTrigger>
        <MenuPopup align="start">
          {byTopic(kept).map((group) => (
            <MenuGroup key={group.topic ?? ''}>
              {group.topic !== null && <MenuGroupLabel>{group.topic}</MenuGroupLabel>}
              {group.playlists.map((playlist) => (
                <MenuCheckboxItem
                  key={playlist.id}
                  checked={isIn(playlist)}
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
      {standing.map((playlist) => (
        <Chip
          key={playlist.id}
          removeLabel={t('playlists.takeOutOf', { title: playlist.title })}
          onRemove={() => toggle(playlist, false)}
        >
          <Button
            variant="link"
            className="h-auto text-xs text-text"
            title={t('playlists.open')}
            onClick={() => void navigate(`/playlists/${playlist.id}`)}
          >
            {playlist.title}
          </Button>
        </Chip>
      ))}
      <NewPlaylistDialog
        open={making}
        onOpenChange={setMaking}
        onMade={(playlist) => add.mutate({ playlist, releaseIds: [releaseId] })}
      />
    </div>
  )
}
