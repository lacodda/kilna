import { useMemo } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import type { Work, WorkCloud, WorkFiles } from '@/lib/api/types'
import { mediaKindOf } from '@/lib/media'
import { queries } from '@/lib/query/queries'
import { placeKey } from '@/lib/cloud'
import { playTrack, usePlaying, type About, type Track } from '@/lib/player'
import { AudioPlayer } from '@/components/AudioPlayer'

/*
 * The card's player (v0.93): the sounds of the work - the files attached to
 * it and the ones in its folder on disk - under one bar at the top of the
 * card, so that a song can be listened to while its text is read or its
 * score is given, on whichever tab that happens. What it starts sounds through
 * the window's player (v1.33), and goes on when the card is left.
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
 * among them (v0.189), since there is nothing to play. One only the cloud
 * holds is, after the ones that are here: it comes back before it plays.
 */
export function soundsOf(
  files: WorkFiles | undefined,
  labels: { top: string; media: string },
  cloud?: WorkCloud,
  /** The clips instead, for what is watched (v1.35). */
  kind: 'sound' | 'clip' = 'sound',
): Track[] {
  const clip = kind === 'clip' ? { clip: true } : {}
  const away = (cloud?.marks ?? []).filter(
    (mark) => mark.standing === 'onlyThere' && mediaKindOf(mark.relative) === kind,
  )
  const freed = new Set(away.map((mark) => placeKey(mark.path)))
  const found: Dated[] = []
  for (const file of files?.files ?? []) {
    if (file.missing || freed.has(placeKey(file.path))) continue
    // A copy kilna keeps is read by the name it arrived under: the name it
    // is stored as is the workspace's own, and may have no ending.
    const read = file.lies === 'media' ? (file.asset?.original_name ?? file.path) : file.path
    if (mediaKindOf(read) !== kind) continue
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
  return [
    ...found.map(({ path, name, where }) => ({ path, name, where, ...clip })),
    ...away.map(({ path, relative }) => {
      const cut = relative.lastIndexOf('/')
      return {
        path,
        name: relative.slice(cut + 1),
        where: cut === -1 ? labels.top : relative.slice(0, cut),
        away: true,
        ...clip,
      }
    }),
  ]
}

/** What the player says of a work's sound, and where its name leads. */
export const aboutWork = (work: Pick<Work, 'id' | 'title'>): About => ({
  workId: work.id,
  title: work.title,
  to: `/works/${work.id}`,
})

/** The same for a tab of a work known by its id. */
export function useAboutWork(workId: string, tab?: string): About {
  const work = useQuery(queries.work(workId))
  const about = aboutWork({ id: workId, title: work.data?.title ?? '' })
  return tab === undefined ? about : { ...about, to: `${about.to}/${tab}` }
}

/** The bar itself: drawn only when the work has something to play. */
export function WorkPlayer({ work }: { work: Pick<Work, 'id' | 'title'> }) {
  const { t } = useTranslation()
  const { track } = usePlaying()
  const files = useQuery(queries.files(work.id))
  const cloud = useQuery(queries.workCloud(work.id))
  const tracks = useMemo(
    () => soundsOf(files.data, { top: '', media: t('player.attached') }, cloud.data),
    [files.data, cloud.data, t],
  )

  const newest = tracks[0]
  if (newest === undefined) return null
  const about = aboutWork(work)
  // What the window plays while it is one of the work's; the newest otherwise.
  const selected = tracks.find((one) => one.path === track?.path) ?? newest

  return (
    <AudioPlayer
      tracks={tracks}
      about={about}
      selected={selected.path}
      onSelect={(path) => {
        const chosen = tracks.find((one) => one.path === path)
        if (chosen !== undefined) playTrack({ ...chosen, about })
      }}
      className="mt-1.5"
    />
  )
}
