import type { ChannelApart, PlaylistApart, PlaylistSettled } from '@/lib/api/types'
import type { Finding } from '@/lib/findings'
import type { Publisher } from '@/lib/publishers'

/*
 * Where a playlist differs from the channel's, taken apart into what a person
 * settles, and what settling it there costs (v0.253, ADR 0148).
 */

/** The differences of a playlist that are settled apart from each other. */
export type ApartPart = 'words' | 'here' | 'there' | 'order'
const APART_PARTS: readonly ApartPart[] = ['words', 'here', 'there', 'order']

/** One that only one side has: it is made on the other whole, or left. */
export const isWhole = (one: PlaylistApart): boolean =>
  one.playlist_id === undefined || one.page === undefined

/** The differences a playlist has, in the order they are drawn. */
export function partsOf(one: PlaylistApart): ApartPart[] {
  if (isWhole(one)) return []
  const has: Record<ApartPart, boolean> = {
    words: one.words !== undefined,
    here: one.here.length > 0,
    there: one.there.length > 0,
    order: one.moves > 0,
  }
  return APART_PARTS.filter((part) => has[part])
}

/** A playlist among the ones that differ, by the side that has it. */
export const apartKey = (one: PlaylistApart): string =>
  one.playlist_id ?? `page:${one.page?.id ?? ''}`

/** What a person settles of a playlist: the differences `ticked` says yes to.
 *  One only one side has is settled whole. */
export function settledOf(
  one: PlaylistApart,
  ticked: (part: ApartPart) => boolean,
): PlaylistSettled {
  const whole = isWhole(one)
  const parts = partsOf(one)
  const asked = (part: ApartPart) => whole || (parts.includes(part) && ticked(part))
  return {
    ...(one.playlist_id === undefined ? {} : { playlist_id: one.playlist_id }),
    ...(one.page === undefined ? {} : { page: one.page.id }),
    words: asked('words'),
    here: asked('here'),
    there: asked('there'),
    order: asked('order'),
  }
}

/** Whether anything of a playlist is left to settle. */
export const settlesAny = (asked: PlaylistSettled): boolean =>
  asked.words || asked.here || asked.there || asked.order

/** The two ways a difference is settled. */
export type Way = 'push' | 'take'

/**
 * Whether a playlist can be settled that way: the channel is not told of one
 * only it has, and nothing is taken from one it does not have.
 */
export const goes = (one: PlaylistApart, way: Way): boolean =>
  way === 'push' ? one.playlist_id !== undefined : one.page !== undefined

/** The ones settled when all of them are: a playlist the channel does not have
 *  is not made there while it would stand empty. */
export const goesWithAll = (one: PlaylistApart, way: Way): boolean =>
  goes(one, way) && !(way === 'push' && one.page === undefined && one.here.length === 0)

/** What settling does on the side it changes, one step each: what a button
 *  says beside itself before it is pressed. */
export type Effect =
  { kind: 'make' | 'adopt' | 'in' | 'out' | 'moves'; count: number } | { kind: 'words' | 'order' }

export function effectsOf(one: PlaylistApart, asked: PlaylistSettled, way: Way): Effect[] {
  if (one.page === undefined) return [{ kind: 'make', count: one.here.length }]
  if (one.playlist_id === undefined) return [{ kind: 'adopt', count: one.there.length }]
  const [comes, goesOut] =
    way === 'push' ? (['here', 'there'] as const) : (['there', 'here'] as const)
  return [
    ...(asked.words ? [{ kind: 'words' } as const] : []),
    ...(asked[comes] && one[comes].length > 0
      ? [{ kind: 'in', count: one[comes].length } as const]
      : []),
    ...(asked[goesOut] && one[goesOut].length > 0
      ? [{ kind: 'out', count: one[goesOut].length } as const]
      : []),
    ...(asked.order
      ? [
          way === 'push'
            ? ({ kind: 'moves', count: one.moves } as const)
            : ({ kind: 'order' } as const),
        ]
      : []),
  ]
}

/** What bringing the channel to a playlist as it stands here costs there, in
 *  the unit its plugin counts in; nought when the plugin names no prices. */
export function costOf(
  one: PlaylistApart,
  asked: PlaylistSettled,
  prices: ChannelApart['prices'],
): number {
  const each = (act: string) => prices[act] ?? 0
  if (one.playlist_id === undefined) return 0
  if (one.page === undefined) return each('make') + one.here.length * each('add')
  return (
    (asked.words ? each('change') : 0) +
    (asked.here ? one.here.length * each('add') : 0) +
    (asked.there ? one.there.length * each('remove') : 0) +
    (asked.order ? one.moves * each('move') : 0)
  )
}

/** The screen of a channel among the playlists: `/playlists/channel:<plugin>`. */
const CHANNEL = 'channel:'
export const channelId = (executable: string): string => `${CHANNEL}${executable}`
/** The plugin a place among the playlists names, or null for a playlist. */
export const channelOf = (id: string | undefined): string | null =>
  id?.startsWith(CHANNEL) === true ? id.slice(CHANNEL.length) : null

/**
 * That some playlists stand otherwise on a channel, as a finding for the first
 * screen: one a channel, answered on its own screen. The number is in its
 * complaint, so a line put away comes back when there are more, or fewer.
 */
export function channelFindings(
  channels: readonly ChannelApart[],
  publishers: readonly Publisher[],
): Finding[] {
  return channels.flatMap((channel) => {
    const publisher = publishers.find((one) => one.executable === channel.plugin)
    const count = channel.apart.length
    if (publisher === undefined || count === 0) return []
    return {
      kind: 'playlist-channel',
      workId: '',
      title: publisher.service,
      complaint: `playlist-channel:${channel.plugin}:${count}`,
      params: { count },
      to: { path: `/playlists/${channelId(channel.plugin)}` },
    }
  })
}
