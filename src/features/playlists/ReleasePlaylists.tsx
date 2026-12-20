import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { Plus } from 'lucide-react'
import { holding } from '@/lib/playlists'
import { queries } from '@/lib/query/queries'
import { Button } from '@/components/ui/button'
import { Chip } from '@/components/ui/chip'
import { PlaylistMenu } from './PlaylistMenu'
import { usePlaylistGestures } from './usePlaylistGestures'

/**
 * The playlists a release goes in, where its other fields are written (v0.251,
 * ADR 0146): a chip for each, and the list of the space's to tick.
 *
 * The field is not text of the release, and a name mistyped into a box was a
 * playlist nobody had.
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
  const playlists = useQuery(queries.playlists())
  if (playlists.data === undefined) return null

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {/* First, so the list stays where it was opened as the chips come and go. */}
      <PlaylistMenu
        releaseIds={[releaseId]}
        trigger={<Button id={id} size="xs" aria-label={t('playlists.choose', { label })} />}
      >
        <Plus aria-hidden />
        {t('playlists.one')}
      </PlaylistMenu>
      <PlaylistChips releaseId={releaseId} />
    </div>
  )
}

/** The playlists a release stands in, each a way to it and a way out of it. */
export function PlaylistChips({ releaseId }: { releaseId: string }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const playlists = useQuery(queries.playlists())
  const { remove } = usePlaylistGestures()
  return holding(playlists.data ?? [], releaseId).map((playlist) => (
    <Chip
      key={playlist.id}
      removeLabel={t('playlists.takeOutOf', { title: playlist.title })}
      onRemove={() => remove.mutate({ playlist, releaseIds: [releaseId] })}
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
  ))
}
