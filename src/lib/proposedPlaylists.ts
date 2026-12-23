import type { TFunction } from 'i18next'
import type { PlaylistPatch, ProposedPlace, ProposedPlaylist } from '@/lib/api/types'
import { saySeason } from '@/lib/playlists'

/*
 * Playlists an agent proposed, taken apart into what a person keeps (v0.252,
 * ADR 0147): what is said of a playlist, each release put in it or taken out,
 * and the order by hand. The keys are the backend's (`playlist/proposal.rs`).
 */

/** The releases of one kind in an entry, each by the key it is kept by. */
export interface ProposedPlaces {
  kind: 'add' | 'remove'
  places: { item: string; place: ProposedPlace }[]
}

/** An entry with the keys of its parts. */
export interface EntryParts {
  /** What is said of the playlist, when something is. */
  words: string | null
  places: ProposedPlaces[]
  /** The order by hand, when one is proposed. */
  order: string | null
  /** All of them, in the order they are drawn. */
  items: string[]
}

export function partsOf(entry: ProposedPlaylist, index: number): EntryParts {
  const at = String(index)
  const words = entry.becomes === undefined ? null : `playlist:${at}`
  const places = (['add', 'remove'] as const)
    .map((kind) => ({
      kind,
      places: (entry[kind] ?? []).map((place, one) => ({
        item: `${kind}:${at}:${String(one)}`,
        place,
      })),
    }))
    .filter((part) => part.places.length > 0)
  const order = (entry.by_hand ?? []).length === 0 ? null : `order:${at}`
  return {
    words,
    places,
    order,
    items: [
      ...(words === null ? [] : [words]),
      ...places.flatMap((part) => part.places.map((one) => one.item)),
      ...(order === null ? [] : [order]),
    ],
  }
}

/** One thing said of a playlist: as it stood, when it did, and as it becomes.
 *  Null is nothing said. */
export interface SaidOfPlaylist {
  key: string
  label: string
  was: string | null
  becomes: string | null
}

/** What an entry says of its playlist, each thing under the name its field
 *  has on the playlist's own screen. The name of a new one is its heading. */
export function saidOf(entry: ProposedPlaylist, t: TFunction): SaidOfPlaylist[] {
  const { was = {}, becomes = {} } = entry
  const read: { key: keyof PlaylistPatch; label: string; say: (of: Said) => string | null }[] = [
    { key: 'title', label: t('playlists.name'), say: (of) => of.title ?? null },
    {
      key: 'kind',
      label: t('playlists.kind'),
      say: (of) => (of.kind === undefined ? null : t(`playlists.kinds.${of.kind}`)),
    },
    { key: 'topic', label: t('playlists.topic'), say: (of) => of.topic ?? null },
    { key: 'rule', label: t('playlists.rule'), say: (of) => of.rule ?? null },
    { key: 'description', label: t('playlists.description'), say: (of) => of.description ?? null },
    {
      key: 'hashtags',
      label: t('playlists.hashtags'),
      say: (of) => (of.hashtags ?? []).map((tag) => `#${tag}`).join(' ') || null,
    },
    {
      key: 'season',
      label: t('playlists.season'),
      say: (of) => (of.season == null ? null : saySeason(of.season, t)),
    },
    {
      key: 'ordering',
      label: t('playlists.ordering'),
      say: (of) => (of.ordering === undefined ? null : t(`playlists.orders.${of.ordering}`)),
    },
    { key: 'url', label: t('playlists.url'), say: (of) => of.url ?? null },
    {
      key: 'aside',
      label: t('playlists.standing'),
      say: (of) =>
        of.aside === undefined ? null : t(of.aside ? 'playlists.aside' : 'playlists.inUse'),
    },
    {
      key: 'one_of_topic',
      label: t('playlists.perTopic'),
      say: (of) =>
        of.one_of_topic === undefined
          ? null
          : t(of.one_of_topic ? 'playlists.oneOfTopic' : 'playlists.anyOfTopic'),
    },
  ]
  return read
    .filter(({ key }) => key in becomes && !(key === 'title' && entry.playlist_id === undefined))
    .map(({ key, label, say }) => ({ key, label, was: say(was), becomes: say(becomes) }))
}

type Said = Partial<PlaylistPatch>
