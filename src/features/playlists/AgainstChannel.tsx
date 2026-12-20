import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import { ArrowLeftRight } from 'lucide-react'
import { channelId } from '@/lib/channelApart'
import { publishersOf } from '@/lib/publishers'
import { queries } from '@/lib/query/queries'
import { useProfile } from '@/lib/useProfile'
import { Button } from '@/components/ui/button'

/** On an open playlist: that it stands otherwise on the channel, as it was
 *  last read there, and the way to where that is settled (v0.253). */
export function AgainstChannel({ playlistId }: { playlistId: string }) {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { config } = useProfile()
  const channels = useQuery(queries.channelPlaylists())
  const apart = (channels.data ?? []).flatMap((channel) => {
    const one = channel.apart.find((other) => other.playlist_id === playlistId)
    return one === undefined ? [] : [{ channel, one }]
  })
  // Each plugin is started to say what it is: only for a name to say here.
  const plugins = useQuery({ ...queries.plugins(), enabled: apart.length > 0 })
  const publishers = publishersOf(config, plugins.data ?? [])
  return apart.map(({ channel, one }) => {
    const publisher = publishers.find((other) => other.executable === channel.plugin)
    if (publisher === undefined) return null
    const { service } = publisher
    return (
      <div
        key={channel.plugin}
        className="flex min-w-0 items-center gap-2 rounded-md border border-line bg-soft px-3 py-2 text-sm"
      >
        <ArrowLeftRight aria-hidden className="size-4 shrink-0 text-dim" />
        <span className="min-w-0 flex-1">
          {t(
            one.page === undefined ? 'playlists.channel.notThere' : 'playlists.channel.otherwise',
            {
              service,
            },
          )}
        </span>
        <Button
          size="xs"
          onClick={() =>
            void navigate(`/playlists/${channelId(channel.plugin)}`, { state: { at: playlistId } })
          }
        >
          {t('playlists.channel.compare')}
        </Button>
      </div>
    )
  })
}
