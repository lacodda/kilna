import { createContext, use, useMemo, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { WorkFiles } from '@/lib/api/types'
import { mediaKindOf } from '@/lib/media'
import { queries } from '@/lib/query/queries'
import { AudioPlayer, type Track } from '@/components/AudioPlayer'

/*
 * The card's player (v0.93): the sounds of the work - the files attached to
 * it and the ones in its folder on disk - under one bar at the top of the
 * card, so that a song can be listened to while its text is read or its
 * score is given, on whichever tab that happens.
 *
 * Any work that has a sound gets the bar, whatever its craft: a podcast's
 * episode has a mix as surely as a song does, and a switch per profile would
 * be a setting standing in for a fact the files already state.
 */

/** A track, and when it was last written - what orders the list. */
interface Dated extends Track {
  at: string
}

/**
 * The sounds of a work, newest first: the take finished last is the one a
 * person opens the card to hear. Each says where it lies - the folder inside
 * the work's, or the space's own copies; a file whose record lost it is not
 * among them (v0.189), since there is nothing to play.
 */
export function soundsOf(
  files: WorkFiles | undefined,
  labels: { top: string; media: string },
): Track[] {
  const found: Dated[] = []
  for (const file of files?.files ?? []) {
    if (file.missing) continue
    // A copy kilna keeps is read by the name it arrived under: the name it
    // is stored as is the workspace's own, and may have no ending.
    const read = file.lies === 'media' ? (file.asset?.original_name ?? file.path) : file.path
    if (mediaKindOf(read) !== 'sound') continue
    const relative = file.relative ?? ''
    const cut = relative.lastIndexOf('/')
    found.push({
      path: file.path,
      name: file.name,
      where:
        file.lies === 'media'
          ? labels.media
          : file.lies === 'folder'
            ? cut === -1
              ? labels.top
              : relative.slice(0, cut)
            : '',
      at: file.modified ?? file.asset?.created_at ?? '',
    })
  }
  // RFC 3339 instants written by one clock compare as text; a file whose
  // system said no time goes last.
  found.sort((a, b) => b.at.localeCompare(a.at))
  return found.map(({ path, name, where }) => ({ path, name, where }))
}

interface PlayerState {
  /** The track chosen, by path; null for the newest. */
  selected: string | null
  /** Bumped to say "play it now". */
  request: number
  /** Choose a track and play it - from a file's tile, say. */
  play: (path: string) => void
  select: (path: string) => void
}

const PlayerContext = createContext<PlayerState | null>(null)

/** Holds what the card's player plays, so a tab can ask it to play a file. */
export function WorkPlayerProvider({ children }: { children: ReactNode }) {
  const [selected, setSelected] = useState<string | null>(null)
  const [request, setRequest] = useState(0)
  const value = useMemo<PlayerState>(
    () => ({
      selected,
      request,
      play: (path) => {
        setSelected(path)
        setRequest((count) => count + 1)
      },
      select: setSelected,
    }),
    [selected, request],
  )
  return <PlayerContext value={value}>{children}</PlayerContext>
}

/** The card's player, for a tab that wants to start it; null outside a card. */
export function usePlayer(): PlayerState | null {
  return use(PlayerContext)
}

/** The bar itself: drawn only when the work has something to play. */
export function WorkPlayer({ workId }: { workId: string }) {
  const { t } = useTranslation()
  const player = usePlayer()
  const files = useQuery(queries.files(workId))
  const tracks = useMemo(
    () => soundsOf(files.data, { top: '', media: t('player.attached') }),
    [files.data, t],
  )

  const newest = tracks[0]
  if (newest === undefined || player === null) return null
  // The track chosen while it is still among them; the newest otherwise - a
  // file chosen and then deleted on disk leaves the bar on what is there.
  const selected =
    player.selected !== null && tracks.some((track) => track.path === player.selected)
      ? player.selected
      : newest.path

  return (
    <AudioPlayer
      tracks={tracks}
      selected={selected}
      onSelect={player.select}
      request={player.request}
      className="mt-1.5"
    />
  )
}
