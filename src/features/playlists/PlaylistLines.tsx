import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { ListVideo } from 'lucide-react'
import { byTopic } from '@/lib/playlists'
import { queries } from '@/lib/query/queries'
import { Button } from '@/components/ui/button'

/**
 * The space's playlists as the canon shows them (v0.251, ADR 0146): their
 * names under their topics, each a way to it. They are written on their own
 * screen; the section's own lines are the rules for all of them.
 */
export function PlaylistLines() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const playlists = useQuery(queries.playlists())
  const kept = (playlists.data ?? []).filter((one) => !one.aside)
  return (
    <div className="mb-1 flex flex-col gap-1.5 px-2 text-sm">
      {playlists.data !== undefined && kept.length === 0 && (
        <p className="text-xs text-faint">{t('playlists.none')}</p>
      )}
      {byTopic(kept).map((group) => (
        <div key={group.topic ?? ''} className="flex flex-col gap-0.5">
          {group.topic !== null && <span className="text-xs text-faint">{group.topic}</span>}
          <p className="flex flex-wrap gap-x-3 gap-y-0.5">
            {group.playlists.map((playlist) => (
              // In the colour of text: a passport lists twenty of them, and a
              // block of links would outshout the rules under it.
              <Button
                key={playlist.id}
                variant="link"
                className="font-normal text-text"
                onClick={() => void navigate(`/playlists/${playlist.id}`)}
              >
                {playlist.title}
              </Button>
            ))}
          </p>
        </div>
      ))}
      <Button
        size="xs"
        variant="ghost"
        className="self-start"
        onClick={() => void navigate('/playlists')}
      >
        <ListVideo aria-hidden />
        {t('playlists.all')}
      </Button>
    </div>
  )
}
